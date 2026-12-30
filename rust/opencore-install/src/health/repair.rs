//! Receipts live outside the game and contain only immutable install inputs.
//! Neither the classpath nor a mod/override can supply a repair URL.
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering};

use opencore_download::{DownloadProgress, DownloadRequest, Downloader};
use opencore_mojang::PlannedFile;
use opencore_mrpack::{sha1_file_hex, MrpackIndex};
use serde::{Deserialize, Serialize};

use super::{read_json, Issue};
use crate::{reuse_game_file, InstanceInstallPlan};

#[derive(Serialize, Deserialize)]
struct Receipt {
    profile: String,
    files: Vec<PlannedFile>,
}

pub(super) fn safe_path(path: &str) -> bool {
    !path.contains(['\\', ':', ';'])
        && !path.chars().any(char::is_control)
        && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

fn managed(file: &PlannedFile) -> bool {
    let p = &file.path;
    let Some(hash) = file.sha1.as_deref() else {
        return false;
    };
    if !safe_path(p)
        || hash.len() != 40
        || !hash.bytes().all(|b| b.is_ascii_hexdigit())
        || !matches!(file.size, Some(1..=536_870_912))
    {
        return false;
    }
    if let Some(key) = p.strip_prefix(".minecraft/assets/objects/") {
        return key == format!("{}/{hash}", &hash[..2]);
    }
    (p.starts_with(".minecraft/assets/indexes/") && p.ends_with(".json"))
        || (p.ends_with(".jar")
            && (p.starts_with(".minecraft/versions/") || p.starts_with(".minecraft/libraries/")))
}

// Keep credentials, query parameters and arbitrary mirrors out of the receipt.
// The downloader used for these exact origins rejects all redirects.
fn trusted(url: &str) -> bool {
    !url.contains(['?', '#', '\\'])
        && !url.chars().any(char::is_control)
        && [
            "https://piston-data.mojang.com/",
            "https://piston-meta.mojang.com/",
            "https://libraries.minecraft.net/",
            "https://resources.download.minecraft.net/",
            "https://maven.fabricmc.net/",
            "https://maven.minecraftforge.net/",
            "https://maven.neoforged.net/releases/",
        ]
        .iter()
        .any(|base| url.starts_with(base))
}

// Do not use create_dir_all through a pre-existing symlink.
pub(super) fn parent(root: &Path, relative: &str, create: bool) -> io::Result<()> {
    let mut dir = root.to_path_buf();
    for entry in relative
        .rsplit_once('/')
        .into_iter()
        .flat_map(|(p, _)| p.split('/'))
    {
        dir.push(entry);
        match fs::symlink_metadata(&dir) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => return Err(io::ErrorKind::InvalidInput.into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound && create => fs::create_dir(&dir)?,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub(crate) fn regular(root: &Path, relative: &str) -> io::Result<fs::Metadata> {
    if !safe_path(relative) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    parent(root, relative, false)?;
    let meta = fs::symlink_metadata(root.join(relative))?;
    if !meta.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(meta)
}

// A private directory also isolates the downloader's .part and range state.
pub(super) struct Stage(pub(super) PathBuf);
impl Stage {
    pub(super) fn new(dir: &Path) -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        for _ in 0..32 {
            let name = format!(
                ".oc-repair-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let path = dir.join(name);
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn record(root: &Path, instance: &Path, plan: &InstanceInstallPlan) -> io::Result<()> {
    let key = format!("opencore/repair/{}.json", plan.id);
    parent(root, &key, true)?;
    let mut files = Vec::new();
    for file in &plan.files {
        if !managed(file) || file.url.is_empty() {
            continue;
        }
        let mut entry = file.clone();
        if !trusted(&entry.url) {
            entry.url.clear()
        }
        files.push(entry);
    }
    let receipt = Receipt {
        profile: sha1_file_hex(&instance.join("launch-profile.json")).map_err(io::Error::other)?,
        files,
    };
    write_receipt(&root.join(key), &receipt)
}

fn write_receipt(path: &Path, receipt: &Receipt) -> io::Result<()> {
    let stage = Stage::new(path.parent().unwrap())?;
    let tmp = stage.0.join("receipt");
    fs::write(&tmp, serde_json::to_vec(receipt)?)?;
    fs::rename(tmp, path)
}

// A pack can intentionally replace a vanilla library or index. Its choice
// takes precedence over the base install, even when the filenames coincide.
pub(crate) fn exclude_pack_files(
    root: &Path,
    archive: &Path,
    index: &MrpackIndex,
) -> io::Result<()> {
    let key = format!("opencore/repair/{}.json", index.version_id);
    if regular(root, &key).is_err() {
        return Ok(());
    }
    let zip = zip::ZipArchive::new(fs::File::open(archive)?).map_err(io::Error::other)?;
    let paths = zip
        .file_names()
        .filter_map(|name| {
            let name = name.ok()?;
            name.strip_prefix("overrides/")
                .or_else(|| name.strip_prefix("client-overrides/"))
                .map(str::to_owned)
        })
        .chain(
            index
                .files
                .iter()
                .map(|f| f.path.to_string_lossy().replace('\\', "/")),
        )
        .filter(|name| {
            name.starts_with("libraries/")
                || name.starts_with("versions/")
                || name.starts_with("assets/")
        })
        .map(|name| format!(".minecraft/{name}"))
        .collect::<HashSet<_>>();
    if paths.is_empty() {
        return Ok(());
    }
    let path = root.join(key);
    let Some(mut receipt) = read_json::<Receipt>(&path, 16 << 20) else {
        return Ok(());
    };
    let before = receipt.files.len();
    receipt.files.retain(|file| !paths.contains(&file.path));
    if receipt.files.len() != before {
        write_receipt(&path, &receipt)?;
    }
    Ok(())
}

fn matches(path: &Path, file: &PlannedFile) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && Some(m.len()) == file.size)
        && sha1_file_hex(path)
            .is_ok_and(|hash| hash.eq_ignore_ascii_case(file.sha1.as_deref().unwrap_or_default()))
}

async fn restore(
    dir: &Path,
    file: &PlannedFile,
    copies: &[PathBuf],
    network: &mut Option<Downloader>,
    approved_source: Option<&str>,
) -> io::Result<()> {
    let dest = dir.join(&file.path);
    parent(dir, &file.path, true)?;
    let stage = Stage::new(dest.parent().unwrap())?;
    let tmp = stage.0.join("item");
    if !reuse_game_file(file, copies, &tmp) {
        let Some((client, source)) = network.as_ref().zip(approved_source) else {
            return Err(io::ErrorKind::NotFound.into());
        };
        let size = file.size.unwrap();
        let request = DownloadRequest::new(&tmp, [source.to_owned()])
            .with_expected_size(size)
            .with_sha1(file.sha1.as_ref().unwrap());
        if client
            .download_limited(request, size, &DownloadProgress::default())
            .await
            .is_err()
        {
            // Avoid retrying thousands of assets on a disconnected device.
            *network = None;
            return Err(io::ErrorKind::NotConnected.into());
        }
    }
    if !matches(&tmp, file) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    opencore_download::set_readonly_0444(&tmp)?;
    parent(dir, &file.path, false)?;
    match fs::symlink_metadata(&dest) {
        Ok(m) if !m.is_file() => return Err(io::ErrorKind::InvalidInput.into()),
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    // Keep the old file until the entire replacement has passed verification.
    #[cfg(windows)]
    let original = fs::metadata(&dest)
        .ok()
        .map(|m| m.permissions())
        .filter(|p| p.readonly());
    #[cfg(windows)]
    #[allow(clippy::permissions_set_readonly_false)]
    // Windows read-only attribute, never a Unix mode.
    if let Some(p) = original.clone() {
        let mut writable = p;
        writable.set_readonly(false);
        fs::set_permissions(&dest, writable)?;
    }
    let result = fs::rename(&tmp, &dest);
    #[cfg(windows)]
    if result.is_err() {
        if let Some(p) = original {
            let _ = fs::set_permissions(dest, p);
        }
    }
    result
}

// Every Play request verifies the receipt, even when the mod graph and
// runtime-pack caches are warm. Parallelize only this read-only stage. Keep
// the work and stacks bounded; a small/one-CPU device stays on the serial path.
const CHECK_BATCH: usize = 256;
const MIN_PARALLEL_FILES: usize = 64;
const MAX_CHECK_WORKERS: usize = 4;
const CHECK_STACK_BYTES: usize = 512 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum FileCheck {
    Valid = 0,
    Corrupt = 1,
    Missing = 2,
    Unsafe = 3,
}

impl FileCheck {
    fn code(self) -> Option<&'static str> {
        match self {
            Self::Valid => None,
            Self::Corrupt => Some("FILE_CORRUPT"),
            Self::Missing => Some("FILE_MISSING"),
            Self::Unsafe => Some("UNSAFE_FILE"),
        }
    }

    fn from_raw(value: u8) -> Self {
        match value {
            0 => Self::Valid,
            1 => Self::Corrupt,
            2 => Self::Missing,
            _ => Self::Unsafe,
        }
    }
}

fn receipt_directory<'a>(dir: &'a Path, pool: Option<&'a Path>, path: &str) -> &'a Path {
    if path.starts_with(".minecraft/assets/objects/") {
        pool.unwrap_or(dir)
    } else {
        dir
    }
}

fn check_file(dir: &Path, file: &PlannedFile) -> FileCheck {
    match regular(dir, &file.path) {
        Ok(m) if Some(m.len()) == file.size && matches(&dir.join(&file.path), file) => {
            FileCheck::Valid
        }
        Ok(_) => FileCheck::Corrupt,
        Err(e) if e.kind() == io::ErrorKind::NotFound => FileCheck::Missing,
        Err(_) => FileCheck::Unsafe,
    }
}

// Returns checks indexed by receipt order. No worker repairs, downloads,
// changes permissions, or mutates the receipt. A shared cursor balances
// mixed small assets and large JARs without buffering any file contents.
fn check_batch(
    dir: &Path,
    pool: Option<&Path>,
    files: &[PlannedFile],
    workers: usize,
) -> Option<Vec<AtomicU8>> {
    if workers <= 1 || files.len() < MIN_PARALLEL_FILES {
        return None;
    }
    // Legacy receipts can contain duplicate outputs. Within a batch they
    // must stay serial so a second check observes the first repair.
    let mut paths = HashSet::with_capacity(files.len());
    if !files.iter().all(|file| paths.insert(file.path.as_str())) {
        return None;
    }
    let results: Vec<_> = (0..files.len())
        .map(|_| AtomicU8::new(FileCheck::Unsafe as u8))
        .collect();
    let next = AtomicUsize::new(0);
    let check = || loop {
        let index = next.fetch_add(1, Ordering::Relaxed);
        let Some(file) = files.get(index) else {
            break;
        };
        let dir = receipt_directory(dir, pool, &file.path);
        results[index].store(check_file(dir, file) as u8, Ordering::Relaxed);
    };
    std::thread::scope(|scope| {
        // The caller also handles checks. If thread creation fails, the
        // shared cursor is still drained without skipping or repeating work.
        for _ in 1..workers {
            let _ = std::thread::Builder::new()
                .stack_size(CHECK_STACK_BYTES)
                .spawn_scoped(scope, &check);
        }
        check();
        // scope joins the other workers before the results are consumed.
    });
    Some(results)
}

pub(super) async fn verify(
    root: &Path,
    id: &str,
    dir: &Path,
    pool: Option<&Path>,
    client: Option<&Downloader>,
    issues: &mut Vec<Issue>,
) -> HashSet<String> {
    let mut checked = HashSet::new();
    let key = format!("opencore/repair/{id}.json");
    if let Err(e) = regular(root, &key) {
        if e.kind() != io::ErrorKind::NotFound {
            issues.push(Issue::warning(
                "RECEIPT_INVALID",
                "Repair record inaccessible. Reinstall to refresh it.",
            ));
        }
        return checked;
    }
    let Some(mut receipt) = read_json::<Receipt>(&root.join(key), 16 << 20)
        .filter(|r| sha1_file_hex(&dir.join("launch-profile.json")).is_ok_and(|h| h == r.profile))
        .filter(|r| r.files.iter().all(managed))
    else {
        issues.push(Issue::warning(
            "RECEIPT_INVALID",
            "Repair record is stale or invalid. Reinstall to refresh it.",
        ));
        return checked;
    };
    let mut sources = None;
    let mut counts = [0; 3];
    let workers = if receipt.files.len() >= MIN_PARALLEL_FILES {
        std::thread::available_parallelism().map_or(1, |n| n.get().min(MAX_CHECK_WORKERS))
    } else {
        1
    };
    for batch in receipt.files.chunks_mut(CHECK_BATCH) {
        let mut checks = check_batch(dir, pool, batch, workers);
        for (index, file) in batch.iter_mut().enumerate() {
            let path = &file.path;
            let dir = receipt_directory(dir, pool, path);
            let check = checks.as_ref().map_or_else(
                || check_file(dir, file),
                |results| FileCheck::from_raw(results[index].load(Ordering::Relaxed)),
            );
            let Some(code) = check.code() else {
                checked.insert(std::mem::take(&mut file.path));
                continue;
            };
            let mut repaired = false;
            if let Some(download) = client.filter(|_| code != "UNSAFE_FILE") {
                let (copies, network) = sources.get_or_insert_with(|| {
                    (
                        crate::sibling_instances(root, id),
                        download.for_resources().ok(),
                    )
                });
                let source = trusted(&file.url).then_some(file.url.as_str());
                repaired = restore(dir, file, copies, network, source).await.is_ok();
                // On a damaged batch, resume serial checks after the first
                // repair attempt. Distinct spellings can alias on a filesystem
                // (e.g. casefold); later statuses must observe the repair.
                checks = None;
            }
            let issue = if repaired {
                Issue::fixed("FILE_REPAIRED", path)
            } else if path.starts_with(".minecraft/assets/objects/") {
                Issue::warning(code, &format!("Restore optional asset {path}"))
            } else {
                Issue::error(code, &format!("Verify or reinstall {path}"))
            };
            let group = match issue.level {
                "ERROR" => 0,
                "WARNING" => 1,
                _ => 2,
            };
            counts[group] += 1;
            if counts[group] <= 16 {
                issues.push(issue);
            }
            checked.insert(std::mem::take(&mut file.path));
        }
    }
    for (level, count) in ["ERROR", "WARNING", "REPAIRED"].into_iter().zip(counts) {
        if count > 16 {
            issues.push(Issue::new(
                level,
                "FILE_SUMMARY",
                &format!("{count} files in total. Showing the first 16."),
            ));
        }
    }
    checked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parallel_receipt_checks_match_serial_checks_in_order() {
        let stage = Stage::new(&std::env::temp_dir()).unwrap();
        let dir = stage.0.join("instance");
        let pool = stage.0.join("pool");
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(&pool).unwrap();
        let mut files = Vec::new();
        for index in 0..MIN_PARALLEL_FILES {
            let data = format!("file-{index:03}");
            let reference = stage.0.join("reference");
            fs::write(&reference, data.as_bytes()).unwrap();
            let hash = sha1_file_hex(&reference).unwrap();
            let path = if index % 2 == 0 {
                format!(".minecraft/assets/objects/{}/{hash}", &hash[..2])
            } else {
                format!(".minecraft/libraries/fixture-{index}.jar")
            };
            let home = receipt_directory(&dir, Some(&pool), &path);
            parent(home, &path, true).unwrap();
            let target = home.join(&path);
            match index {
                1 => {}                                        // missing
                2 => fs::write(&target, b"file-999").unwrap(), // same size, wrong SHA-1
                3 => fs::create_dir(&target).unwrap(),         // unsafe destination
                _ => fs::write(&target, data.as_bytes()).unwrap(),
            }
            files.push(PlannedFile {
                path,
                url: String::new(),
                sha1: Some(hash),
                size: Some(data.len() as u64),
            });
        }

        let serial: Vec<_> = files
            .iter()
            .map(|file| check_file(receipt_directory(&dir, Some(&pool), &file.path), file))
            .collect();
        assert_eq!(
            serial[..4],
            [
                FileCheck::Valid,
                FileCheck::Missing,
                FileCheck::Corrupt,
                FileCheck::Unsafe
            ]
        );
        // Force the parallel implementation, including on a single-CPU test host.
        let parallel: Vec<_> = check_batch(&dir, Some(&pool), &files, MAX_CHECK_WORKERS)
            .unwrap()
            .into_iter()
            .map(|result| FileCheck::from_raw(result.into_inner()))
            .collect();
        assert_eq!(parallel, serial);
        assert!(check_batch(&dir, Some(&pool), &files, 1).is_none());
        assert!(check_batch(&dir, Some(&pool), &files[1..], MAX_CHECK_WORKERS).is_none());
        files[1] = files[0].clone();
        assert!(check_batch(&dir, Some(&pool), &files, MAX_CHECK_WORKERS).is_none());
    }

    #[test]
    fn only_approved_anonymous_https_origins_are_downloadable() {
        assert!(trusted("https://libraries.minecraft.net/net/example.jar"));
        for url in [
            "http://libraries.minecraft.net/net/example.jar",
            "https://libraries.minecraft.net.fake.invalid/net/example.jar",
            "https://libraries.minecraft.net@fake.invalid/net/example.jar",
            "https://libraries.minecraft.net/net/example.jar?token=x",
            "https://example.invalid/mirror",
            "file:///game/file",
        ] {
            assert!(!trusted(url));
        }
    }

    #[tokio::test]
    async fn staged_download_only_replaces_an_old_file_after_verification() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let stage = Stage::new(&std::env::temp_dir()).unwrap();
        let dir = &stage.0;
        let path = ".minecraft/libraries/sample.jar";
        let actual = dir.join(path);
        parent(dir, path, true).unwrap();
        fs::write(&actual, b"original").unwrap();
        let reference = dir.join("expected");
        fs::write(&reference, b"verified").unwrap();
        let file = PlannedFile {
            path: path.to_owned(),
            size: Some(8),
            url: String::new(),
            sha1: Some(sha1_file_hex(&reference).unwrap()),
        };
        for payload in ["tampered", "verified"] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/example", listener.local_addr().unwrap());
            assert!(!trusted(&url));
            let server = tokio::spawn(async move {
                let (mut conn, _) = listener.accept().await.unwrap();
                let mut req = [0u8; 2048];
                let _ = conn.read(&mut req).await.unwrap();
                conn.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\n{payload}").as_bytes()).await.unwrap();
            });
            let mut client = Some(
                Downloader::with_default_config()
                    .unwrap()
                    .for_resources()
                    .unwrap(),
            );
            let result = restore(dir, &file, &[], &mut client, Some(&url)).await;
            server.await.unwrap();
            let ok = payload == "verified";
            assert_eq!(result.is_ok(), ok, "{result:?}");
            assert_eq!(
                fs::read(&actual).unwrap(),
                if ok { b"verified" } else { b"original" }
            );
            assert_eq!(fs::read_dir(actual.parent().unwrap()).unwrap().count(), 1);
        }
        opencore_download::remove_file_force(&actual).await.unwrap();
    }
}
