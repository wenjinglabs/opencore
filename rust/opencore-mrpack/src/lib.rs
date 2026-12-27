//! Modrinth `.mrpack` manifest parsing, SHA-1 verification and download planning.

use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha1::{Digest as _, Sha1};
use sha2::Sha512;
use thiserror::Error;

use opencore_download::DownloadRequest;
use opencore_extract::validate_entry_path;
use opencore_mojang::is_supported_mc_version;

#[derive(Debug, Error)]
pub enum MrpackError {
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
    #[error("invalid mrpack: {0}")]
    Invalid(String),
    #[error("unsupported mrpack content: {0}")]
    Unsupported(String),
    #[error("unsupported Minecraft version: {0} (requires 1.20.1+)")]
    UnsupportedMinecraftVersion(String),
    #[error("unsafe file path in mrpack: {0}")]
    UnsafePath(String),
    #[error("disallowed mrpack download URL: {0}")]
    DisallowedDownloadUrl(String),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMrpackIndex {
    format_version: u32,
    game: String,
    version_id: String,
    name: String,
    #[serde(default)]
    files: Vec<RawMrpackFile>,
    #[serde(default)]
    dependencies: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMrpackFile {
    path: String,
    #[serde(default)]
    hashes: BTreeMap<String, String>,
    #[serde(default)]
    env: Option<RawMrpackEnv>,
    #[serde(default)]
    downloads: Vec<String>,
    #[serde(default)]
    file_size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawMrpackEnv {
    #[serde(default)]
    client: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MrpackLoader {
    Quilt { version: String },
    Fabric { version: String },
    Forge { version: String },
    NeoForge { version: String },
}

impl MrpackLoader {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Quilt { .. } => "quilt",
            Self::Fabric { .. } => "fabric",
            Self::Forge { .. } => "forge",
            Self::NeoForge { .. } => "neoforge",
        }
    }

    pub fn version(&self) -> &str {
        match self {
            Self::Quilt { version }
            | Self::Fabric { version }
            | Self::Forge { version }
            | Self::NeoForge { version } => version,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MrpackFile {
    pub path: PathBuf,
    pub sha1: String,
    pub sha512: Option<String>,
    pub downloads: Vec<String>,
    pub size: Option<u64>,
}

impl MrpackFile {
    pub fn download_request(&self, instance_dir: &Path) -> DownloadRequest {
        let mut request =
            DownloadRequest::new(instance_dir.join(&self.path), self.downloads.clone())
                .with_sha1(self.sha1.clone());
        if let Some(sha512) = &self.sha512 {
            request = request.with_sha512(sha512.clone());
        }
        if let Some(size) = self.size {
            request = request.with_expected_size(size);
        }
        request
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MrpackIndex {
    pub version_id: String,
    pub name: String,
    pub mc_version: String,
    pub loader: MrpackLoader,
    pub files: Vec<MrpackFile>,
    pub dependencies: BTreeMap<String, String>,
}

impl MrpackIndex {
    /// Parses and validates a `modrinth.index.json` document.
    pub fn parse(json: &str) -> Result<Self, MrpackError> {
        let raw: RawMrpackIndex = serde_json::from_str(json)?;
        if raw.format_version != 1 {
            return Err(MrpackError::Invalid(format!(
                "unsupported mrpack formatVersion: {}",
                raw.format_version
            )));
        }
        if raw.game != "minecraft" {
            return Err(MrpackError::Unsupported(format!(
                "unsupported mrpack game: {}",
                raw.game
            )));
        }
        let mc_version = raw
            .dependencies
            .get("minecraft")
            .cloned()
            .ok_or_else(|| MrpackError::Invalid("missing minecraft dependency".to_string()))?;
        if !is_supported_mc_version(&mc_version) {
            return Err(MrpackError::UnsupportedMinecraftVersion(mc_version));
        }
        let loader = if let Some(version) = raw.dependencies.get("fabric-loader") {
            MrpackLoader::Fabric {
                version: version.clone(),
            }
        } else if let Some(version) = raw.dependencies.get("neoforge") {
            MrpackLoader::NeoForge {
                version: version.clone(),
            }
        } else if let Some(version) = raw.dependencies.get("forge") {
            MrpackLoader::Forge {
                version: version.clone(),
            }
        } else if let Some(version) = raw.dependencies.get("quilt-loader") {
            MrpackLoader::Quilt {
                version: version.clone(),
            }
        } else {
            return Err(MrpackError::Unsupported(
                "missing supported mod loader dependency".to_string(),
            ));
        };

        let mut files = Vec::new();
        let mut seen = HashSet::new();
        for mut file in raw.files {
            if file.env.as_ref().and_then(|env| env.client.as_deref()) == Some("unsupported") {
                continue;
            }
            let path = validate_entry_path(&file.path)
                .map_err(|err| MrpackError::UnsafePath(format!("{err}")))?
                .ok_or_else(|| MrpackError::UnsafePath(file.path.clone()))?;
            if !seen.insert(path.clone()) {
                return Err(MrpackError::Invalid(format!(
                    "duplicate mrpack file path: {}",
                    file.path
                )));
            }
            if file.downloads.is_empty() {
                return Err(MrpackError::Invalid(format!(
                    "mrpack file has no download URLs: {}",
                    file.path
                )));
            }
            for url in &file.downloads {
                if !is_allowed_mrpack_download_url(url) {
                    return Err(MrpackError::DisallowedDownloadUrl(format!(
                        "{}: {url}",
                        file.path
                    )));
                }
            }
            let sha1 = file
                .hashes
                .remove("sha1")
                .filter(|value| !value.is_empty())
                .ok_or_else(|| {
                    MrpackError::Invalid(format!("missing sha1 hash for {}", file.path))
                })?;
            let sha512 = file
                .hashes
                .remove("sha512")
                .filter(|value| !value.is_empty());
            files.push(MrpackFile {
                path,
                sha1,
                sha512,
                downloads: file.downloads,
                size: file.file_size,
            });
        }

        Ok(Self {
            version_id: raw.version_id,
            name: raw.name,
            mc_version,
            loader,
            files,
            dependencies: raw.dependencies,
        })
    }

    /// Builds SHA-1-verified [`DownloadRequest`]s for the instance directory.
    pub fn download_requests(&self, instance_dir: &Path) -> Vec<DownloadRequest> {
        self.files
            .iter()
            .map(|file| file.download_request(instance_dir))
            .collect()
    }

    /// Plan a repair in manifest order. Consume the index so each missing
    /// file's mirrors and hashes can be moved directly to its download job.
    pub fn into_missing_requests(self, instance_dir: &Path) -> Vec<DownloadRequest> {
        self.files
            .into_iter()
            .filter_map(|file| {
                let destination = instance_dir.join(&file.path);
                if file_matches_local(&destination, &file) {
                    return None;
                }
                let mut request =
                    DownloadRequest::new(destination, file.downloads).with_sha1(file.sha1);
                request.expected_sha512 = file.sha512;
                request.expected_size = file.size;
                Some(request)
            })
            .collect()
    }

    /// Returns the relative paths whose local files are missing or fail size,
    /// SHA-1 or SHA-512 verification.
    pub fn verify_existing_files(&self, instance_dir: &Path) -> Result<Vec<PathBuf>, MrpackError> {
        let mut invalid = Vec::new();
        for file in &self.files {
            let path = instance_dir.join(&file.path);
            if !file_matches_local(&path, file) {
                invalid.push(file.path.clone());
            }
        }
        Ok(invalid)
    }
}

fn is_allowed_mrpack_download_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        // Local mock servers are used by tests and integration harnesses only.
        if cfg!(any(test, feature = "test-localhost-urls"))
            && (url.starts_with("http://127.0.0.1:") || url.starts_with("http://localhost:"))
        {
            return true;
        }
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority
        .rsplit('@')
        .next()
        .unwrap_or_default()
        .split(':')
        .next()
        .unwrap_or_default();
    matches!(
        host.to_ascii_lowercase().as_str(),
        "cdn.modrinth.com" | "cdn-raw.modrinth.com"
    )
}

fn file_matches_local(path: &Path, file: &MrpackFile) -> bool {
    let Ok(input) = File::open(path) else {
        return false;
    };
    if let Some(size) = file.size {
        if !input
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() == size)
        {
            return false;
        }
    }
    let mut sha1 = Sha1::new();
    let mut sha512 = file.sha512.as_ref().map(|_| Sha512::new());
    let read = read_blocks(input, |bytes| {
        sha1.update(bytes);
        if let Some(extra) = &mut sha512 {
            extra.update(bytes);
        }
        Ok(())
    });
    read.is_ok_and(|n| file.size.is_none_or(|size| size == n))
        && hex_lower(&sha1.finalize()).eq_ignore_ascii_case(&file.sha1)
        && sha512
            .zip(file.sha512.as_ref())
            .is_none_or(|(extra, expected)| {
                hex_lower(&extra.finalize()).eq_ignore_ascii_case(expected)
            })
}

fn read_blocks(
    mut input: impl Read,
    mut consume: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<u64> {
    let mut buffer = [0u8; 64 * 1024];
    let mut total = 0;
    loop {
        let read = match input.read(&mut buffer) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            other => other?,
        };
        if read == 0 {
            return Ok(total);
        }
        consume(&buffer[..read])?;
        total += read as u64;
    }
}

/// Copy a stream while computing the SHA-1 of the bytes written.
/// The caller owns the destination and decides whether to commit the copy.
pub fn copy_with_sha1(input: impl Read, mut output: impl io::Write) -> io::Result<(u64, String)> {
    let mut hasher = Sha1::new();
    let size = read_blocks(input, |bytes| {
        output.write_all(bytes)?;
        hasher.update(bytes);
        Ok(())
    })?;
    Ok((size, hex_lower(&hasher.finalize())))
}

/// Computes the lowercase hex SHA-1 of a file by streaming it.
pub fn sha1_file_hex(path: &Path) -> Result<String, MrpackError> {
    Ok(copy_with_sha1(File::open(path)?, io::sink())?.1)
}

/// Computes the lowercase hex SHA-512 of a file by streaming it.
pub fn sha512_file_hex(path: &Path) -> Result<String, MrpackError> {
    let mut hasher = Sha512::new();
    read_blocks(File::open(path)?, |bytes| {
        hasher.update(bytes);
        Ok(())
    })?;
    Ok(hex_lower(&hasher.finalize()))
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use opencore_extract::apply_mrpack_overrides;
    use opencore_extract::ExtractOptions;
    use std::fs;
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TestDir {
        root: PathBuf,
    }

    impl TestDir {
        fn new() -> Self {
            let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
            let root = std::env::temp_dir()
                .join(format!("opencore-mrpack-test-{}-{id}", std::process::id()));
            fs::create_dir_all(&root).unwrap();
            Self { root }
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn sha1_hex(data: &[u8]) -> String {
        let mut hasher = Sha1::new();
        hasher.update(data);
        hex_lower(&hasher.finalize())
    }

    const INDEX: &str = r#"{
      "formatVersion": 1,
      "game": "minecraft",
      "versionId": "1.0.0",
      "name": "Example Pack",
      "files": [
        {
          "path": "mods/example.jar",
          "hashes": {"sha1": "1111111111111111111111111111111111111111", "sha512": "aaaa"},
          "env": {"client": "required", "server": "optional"},
          "downloads": ["https://cdn.modrinth.com/data/example.jar"],
          "fileSize": 1234
        },
        {
          "path": "mods/server-only.jar",
          "hashes": {"sha1": "2222222222222222222222222222222222222222"},
          "env": {"client": "unsupported"},
          "downloads": ["https://cdn.modrinth.com/data/server-only.jar"]
        }
      ],
      "dependencies": {"minecraft": "1.20.1", "fabric-loader": "0.16.10"}
    }"#;

    #[test]
    fn parses_mrpack_index_and_builds_download_requests() {
        let index = MrpackIndex::parse(INDEX).unwrap();
        assert_eq!(index.version_id, "1.0.0");
        assert_eq!(index.name, "Example Pack");
        assert_eq!(index.mc_version, "1.20.1");
        assert_eq!(
            index.loader,
            MrpackLoader::Fabric {
                version: "0.16.10".to_string()
            }
        );
        // client-unsupported file is skipped for client installs.
        assert_eq!(index.files.len(), 1);
        assert_eq!(index.files[0].path, PathBuf::from("mods/example.jar"));
        assert_eq!(index.files[0].size, Some(1234));

        let instance = Path::new("/tmp/instance");
        let requests = index.download_requests(instance);
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].destination, instance.join("mods/example.jar"));
        assert_eq!(
            requests[0].expected_sha1.as_deref(),
            Some("1111111111111111111111111111111111111111")
        );
        assert_eq!(requests[0].expected_sha512.as_deref(), Some("aaaa"));
        assert_eq!(requests[0].expected_size, Some(1234));
        assert_eq!(
            requests[0].sources,
            vec!["https://cdn.modrinth.com/data/example.jar".to_string()]
        );
    }

    #[test]
    fn repair_moves_missing_files_and_preserves_order_and_both_hashes() {
        let dir = TestDir::new();
        let mut index = MrpackIndex::parse(INDEX).unwrap();
        let mut valid = index.files[0].clone();
        valid.path = PathBuf::from("ok.jar");
        valid.size = Some(4);
        valid.sha1 = sha1_hex(b"good");
        valid.sha512 = Some(hex_lower(&Sha512::digest(b"good")));
        fs::write(dir.root.join(&valid.path), b"good").unwrap();
        let mut bad = valid.clone();
        bad.path = PathBuf::from("bad.jar");
        bad.sha512 = Some("0".repeat(128));
        fs::write(dir.root.join(&bad.path), b"good").unwrap();
        index.files.push(valid);
        index.files.push(bad);
        let mirror = index.files[0].downloads[0].as_ptr();
        let expected = index.download_requests(&dir.root);
        let planned = index.into_missing_requests(&dir.root);
        assert_eq!(planned.len(), 2);
        assert_eq!(planned[0].sources[0].as_ptr(), mirror);
        for (actual, target) in planned.iter().zip([&expected[0], &expected[2]]) {
            assert_eq!(actual.destination, target.destination);
            assert_eq!(actual.sources, target.sources);
            assert_eq!(actual.expected_sha1, target.expected_sha1);
            assert_eq!(actual.expected_sha512, target.expected_sha512);
            assert_eq!(actual.expected_size, target.expected_size);
        }
    }

    #[test]
    fn verifies_existing_mrpack_files_by_sha1() {
        let dir = TestDir::new();
        let payload = b"mod bytes";
        let index_json = format!(
            r#"{{
              "formatVersion": 1, "game": "minecraft", "versionId": "1", "name": "P",
              "files": [{{"path": "mods/a.jar", "hashes": {{"sha1": "{}"}}, "downloads": ["https://cdn.modrinth.com/a.jar"], "fileSize": {}}}],
              "dependencies": {{"minecraft": "1.21.1", "neoforge": "21.1.66"}}
            }}"#,
            sha1_hex(payload),
            payload.len()
        );
        let index = MrpackIndex::parse(&index_json).unwrap();
        assert_eq!(
            index.loader,
            MrpackLoader::NeoForge {
                version: "21.1.66".to_string()
            }
        );
        let instance = dir.root.join("instance");
        fs::create_dir_all(instance.join("mods")).unwrap();
        fs::write(instance.join("mods/a.jar"), payload).unwrap();
        assert!(index.verify_existing_files(&instance).unwrap().is_empty());

        fs::write(instance.join("mods/a.jar"), b"corrupted").unwrap();
        assert_eq!(
            index.verify_existing_files(&instance).unwrap(),
            vec![PathBuf::from("mods/a.jar")]
        );
        assert_eq!(
            sha1_file_hex(&instance.join("mods/a.jar")).unwrap().len(),
            40
        );
    }

    #[test]
    fn verifies_existing_mrpack_files_by_sha512_and_size() {
        let dir = TestDir::new();
        let payload = b"mod bytes";
        let index_json = format!(
            r#"{{
              "formatVersion": 1, "game": "minecraft", "versionId": "1", "name": "P",
              "files": [{{"path": "mods/a.jar", "hashes": {{"sha1": "{}", "sha512": "{}"}}, "downloads": ["https://cdn.modrinth.com/a.jar"], "fileSize": {}}}],
              "dependencies": {{"minecraft": "1.21.1", "neoforge": "21.1.66"}}
            }}"#,
            sha1_hex(payload),
            "00".repeat(64),
            payload.len()
        );
        let index = MrpackIndex::parse(&index_json).unwrap();
        let instance = dir.root.join("instance");
        fs::create_dir_all(instance.join("mods")).unwrap();
        fs::write(instance.join("mods/a.jar"), payload).unwrap();
        assert_eq!(
            index.verify_existing_files(&instance).unwrap(),
            vec![PathBuf::from("mods/a.jar")]
        );
        assert_eq!(
            sha512_file_hex(&instance.join("mods/a.jar")).unwrap().len(),
            128
        );
    }

    #[test]
    fn verifies_both_digests_on_multiblock_files_and_rejects_any_change() {
        let dir = TestDir::new();
        let bytes: Vec<_> = (0..162_737).map(|i| (i % 251) as u8).collect();
        let path = dir.root.join("shared.jar");
        std::fs::write(&path, &bytes).unwrap();
        let mut file = MrpackFile {
            path: "shared.jar".into(),
            sha1: sha1_hex(&bytes).to_uppercase(),
            sha512: Some(hex_lower(&Sha512::digest(&bytes)).to_uppercase()),
            downloads: vec![],
            size: Some(bytes.len() as u64),
        };
        assert!(file_matches_local(&path, &file));
        file.size = Some(1);
        assert!(!file_matches_local(&path, &file));
        file.size = None;
        assert!(file_matches_local(&path, &file));
        file.sha1 = "0".repeat(40);
        assert!(!file_matches_local(&path, &file));
    }

    #[test]
    fn copy_hash_only_succeeds_for_a_complete_write() {
        let input = vec![23; 150_000];
        let mut small_sink = [0; 100];
        assert!(copy_with_sha1(input.as_slice(), &mut small_sink[..]).is_err());
        let mut sink = Vec::new();
        let result = copy_with_sha1(input.as_slice(), &mut sink).unwrap();
        assert_eq!(sink, input);
        assert_eq!(result, (input.len() as u64, sha1_hex(&input)));
    }

    #[test]
    fn parses_quilt_dependency() {
        let pack = MrpackIndex::parse(&INDEX.replace("fabric-loader", "quilt-loader")).unwrap();
        assert_eq!(pack.loader.kind(), "quilt");
        assert_eq!(pack.loader.version(), "0.16.10");
    }

    #[test]
    fn rejects_invalid_mrpack_documents() {
        let cases = [
            INDEX.replace("\"formatVersion\": 1", "\"formatVersion\": 2"),
            INDEX.replace("\"minecraft\": \"1.20.1\"", "\"minecraft\": \"1.19.4\""),
            INDEX.replace("\"fabric-loader\": \"0.16.10\"", "\"unknown-loader\": \"0.26.0\""),
            INDEX.replace("mods/example.jar", "../evil.jar"),
            INDEX.replace(
                "\"hashes\": {\"sha1\": \"1111111111111111111111111111111111111111\", \"sha512\": \"aaaa\"}",
                "\"hashes\": {\"sha512\": \"aaaa\"}",
            ),
            INDEX.replace(
                "\"downloads\": [\"https://cdn.modrinth.com/data/example.jar\"]",
                "\"downloads\": []",
            ),
            INDEX.replace(
                "\"downloads\": [\"https://cdn.modrinth.com/data/example.jar\"]",
                "\"downloads\": [\"https://cdn.modrinth.com.evil.example/example.jar\"]",
            ),
            INDEX.replace(
                "\"downloads\": [\"https://cdn.modrinth.com/data/example.jar\"]",
                "\"downloads\": [\"http://cdn.modrinth.com/data/example.jar\"]",
            ),
        ];
        for (index, json) in cases.into_iter().enumerate() {
            assert!(
                MrpackIndex::parse(&json).is_err(),
                "case {index} should be rejected"
            );
        }
        assert!(matches!(
            MrpackIndex::parse(&INDEX.replace("mods/example.jar", "../evil.jar")),
            Err(MrpackError::UnsafePath(_))
        ));
        assert!(matches!(
            MrpackIndex::parse(
                &INDEX.replace("\"minecraft\": \"1.20.1\"", "\"minecraft\": \"1.18.2\"")
            ),
            Err(MrpackError::UnsupportedMinecraftVersion(_))
        ));
        assert!(matches!(
            MrpackIndex::parse(&INDEX.replace(
                "\"downloads\": [\"https://cdn.modrinth.com/data/example.jar\"]",
                "\"downloads\": [\"https://cdn.modrinth.com.evil.example/example.jar\"]"
            )),
            Err(MrpackError::DisallowedDownloadUrl(_))
        ));
        assert!(MrpackIndex::parse(&INDEX.replace(
            "\"downloads\": [\"https://cdn.modrinth.com/data/example.jar\"]",
            "\"downloads\": [\"https://cdn-raw.modrinth.com/data/example.jar\"]"
        ))
        .is_ok());
    }

    #[test]
    fn applies_mrpack_overrides_safely() {
        let dir = TestDir::new();
        let archive = dir.root.join("pack.mrpack");
        let file = File::create(&archive).unwrap();
        let mut writer = ZipWriter::new(file);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        for (name, data) in [
            ("modrinth.index.json", b"{}".as_slice()),
            ("overrides/config/test.cfg", b"enabled=true".as_slice()),
            ("client-overrides/options.txt", b"lang:zh_cn".as_slice()),
            (
                "server-overrides/server.properties",
                b"online-mode=false".as_slice(),
            ),
        ] {
            writer.start_file(name, options).unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap();

        let instance = dir.root.join("instance");
        let report =
            apply_mrpack_overrides(&archive, &instance, &ExtractOptions::default()).unwrap();
        assert_eq!(report.files, 2);
        assert_eq!(
            fs::read(instance.join("config/test.cfg")).unwrap(),
            b"enabled=true"
        );
        assert_eq!(
            fs::read(instance.join("options.txt")).unwrap(),
            b"lang:zh_cn"
        );
        assert!(!instance.join("modrinth.index.json").exists());
        assert!(!instance.join("server.properties").exists());
    }

    #[test]
    fn mrpack_override_traversal_is_rejected() {
        let dir = TestDir::new();
        let archive = dir.root.join("evil.mrpack");
        let file = File::create(&archive).unwrap();
        let mut writer = ZipWriter::new(file);
        writer
            .start_file(
                "overrides/../../evil.txt",
                SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
            )
            .unwrap();
        writer.write_all(b"evil").unwrap();
        writer.finish().unwrap();

        let instance = dir.root.join("instance");
        let err =
            apply_mrpack_overrides(&archive, &instance, &ExtractOptions::default()).unwrap_err();
        assert!(matches!(
            err,
            opencore_extract::ExtractError::UnsafeEntry(_)
        ));
        assert!(!instance.exists());
        assert!(!dir.root.join("evil.txt").exists());
    }
}
