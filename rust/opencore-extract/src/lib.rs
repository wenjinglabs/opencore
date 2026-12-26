//! Native archive extraction (`.tar.xz`, `.zip`, `.mrpack`) with path-traversal
//! and symlink safety checks, parallel extraction and progress events.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use lzma_rust2::{XzReader, XzReaderMt};
use thiserror::Error;
use zip::ZipArchive;

/// Callback invoked on extraction progress; must be safe to call from worker threads.
pub type ProgressFn = dyn Fn(ExtractEvent) + Send + Sync;

/// Options for archive extraction.
#[derive(Clone, Default)]
pub struct ExtractOptions {
    /// Worker threads. Zero uses host parallelism. One streams XZ blocks
    /// directly into TAR instead of buffering a whole decompressed block.
    pub threads: usize,
    /// Optional progress sink receiving [`ExtractEvent`]s.
    pub progress: Option<Arc<ProgressFn>>,
    /// Allow validated intra-root relative symlinks in `.tar.xz` archives
    /// (e.g. OpenJDK `legal/*/LICENSE -> ../java.base/LICENSE`). Default `false`.
    pub allow_safe_symlinks: bool,
}

impl ExtractOptions {
    pub fn with_threads(mut self, threads: usize) -> Self {
        self.threads = threads;
        self
    }

    pub fn with_safe_symlinks(mut self, allow: bool) -> Self {
        self.allow_safe_symlinks = allow;
        self
    }

    pub fn with_progress<F>(mut self, sink: F) -> Self
    where
        F: Fn(ExtractEvent) + Send + Sync + 'static,
    {
        self.progress = Some(Arc::new(sink));
        self
    }

    fn requested_workers(&self) -> usize {
        if self.threads == 0 {
            thread::available_parallelism()
                .map(|value| value.get())
                .unwrap_or(1)
        } else {
            self.threads
        }
        .max(1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtractEvent {
    Started {
        total_entries: Option<usize>,
        total_bytes: Option<u64>,
    },
    Entry {
        path: String,
        bytes: u64,
        entries_done: usize,
        bytes_done: u64,
    },
    Finished(ExtractReport),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractReport {
    pub files: usize,
    pub directories: usize,
    pub bytes: u64,
    pub workers: usize,
}

#[derive(Debug, Error)]
pub enum ExtractError {
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
    #[error("archive error: {0}")]
    Archive(String),
    #[error("unsafe archive entry: {0}")]
    UnsafeEntry(String),
}

/// Extracts a `.tar.xz` archive (e.g. a JRE runtime pack) into `destination`.
///
/// Entries with absolute paths, `..` components, backslashes, symlinks,
/// hardlinks or special device types are rejected.
pub fn extract_tar_xz(
    archive: &Path,
    destination: &Path,
    options: &ExtractOptions,
) -> Result<ExtractReport, ExtractError> {
    fs::create_dir_all(destination)?;
    let workers = options.requested_workers().min(256);
    let file = File::open(archive)?;
    // Even a single XzReaderMt worker retains the entire decoded XZ block.
    let xz: Box<dyn Read> = if workers == 1 {
        Box::new(XzReader::new(file, true))
    } else {
        Box::new(
            XzReaderMt::new(file, true, workers as u32)
                .map_err(|err| ExtractError::Archive(format!("failed to open xz stream: {err}")))?,
        )
    };
    let mut tar = tar::Archive::new(xz);

    let tracker = ProgressTracker::new(options.progress.clone());
    tracker.emit(ExtractEvent::Started {
        total_entries: None,
        total_bytes: None,
    });

    let mut files = 0usize;
    let mut directories = 0usize;
    let mut bytes = 0u64;

    let entries = tar
        .entries()
        .map_err(|err| ExtractError::Archive(err.to_string()))?;
    for entry in entries {
        let mut entry = entry.map_err(|err| ExtractError::Archive(err.to_string()))?;
        let raw_path = {
            let path_bytes = entry.path_bytes();
            std::str::from_utf8(&path_bytes)
                .map_err(|_| ExtractError::UnsafeEntry("non-UTF-8 tar entry path".to_string()))?
                .to_string()
        };
        let entry_type = entry.header().entry_type();

        if entry_type.is_hard_link() {
            return Err(ExtractError::UnsafeEntry(format!(
                "symlink/hardlink entry not allowed: {raw_path}"
            )));
        }
        if entry_type.is_symlink() {
            if !options.allow_safe_symlinks {
                return Err(ExtractError::UnsafeEntry(format!(
                    "symlink/hardlink entry not allowed: {raw_path}"
                )));
            }
            let relative = require_entry_path(&raw_path)?;
            let link_raw = entry
                .link_name()
                .map_err(|err| ExtractError::Archive(err.to_string()))?
                .and_then(|value| value.to_str().map(str::to_string))
                .ok_or_else(|| {
                    ExtractError::UnsafeEntry(format!("invalid symlink target for {raw_path}"))
                })?;
            validate_intra_root_symlink(&relative, &link_raw)?;
            let parent = relative.parent().unwrap_or_else(|| Path::new(""));
            ensure_dir_chain(destination, parent)?;
            create_safe_symlink(destination, &relative, &link_raw)?;
            continue;
        }
        if entry_type.is_dir() {
            if let Some(relative) = validate_entry_path(&raw_path)? {
                ensure_dir_chain(destination, &relative)?;
                directories += 1;
            }
            continue;
        }
        if !entry_type.is_file() {
            return Err(ExtractError::UnsafeEntry(format!(
                "unsupported tar entry type {entry_type:?}: {raw_path}"
            )));
        }

        let relative = require_entry_path(&raw_path)?;
        let parent = relative.parent().unwrap_or_else(|| Path::new(""));
        ensure_dir_chain(destination, parent)?;
        let mode = entry.header().mode().ok();
        let mut writer = BufWriter::new(open_entry_file(destination, &relative)?);
        let written = io::copy(&mut entry, &mut writer)?;
        writer.flush()?;
        drop(writer);
        apply_unix_mode(&destination.join(&relative), mode)?;
        files += 1;
        bytes += written;
        tracker.emit_entry(&raw_path, written);
    }

    if workers == 1 {
        // TAR stops at the first zero header. Check the last XZ block and
        // footer before reporting success or publishing the runtime.
        io::copy(&mut tar.into_inner(), &mut io::sink())?;
    }
    let report = ExtractReport {
        files,
        directories,
        bytes,
        workers,
    };
    tracker.emit(ExtractEvent::Finished(report.clone()));
    Ok(report)
}

/// Extracts a `.zip` archive into `destination` using parallel workers.
///
/// Validates every entry (paths, symlinks, duplicates) before writing anything.
pub fn extract_zip(
    archive: &Path,
    destination: &Path,
    options: &ExtractOptions,
) -> Result<ExtractReport, ExtractError> {
    let mut zip = ZipArchive::new(File::open(archive)?)
        .map_err(|err| ExtractError::Archive(err.to_string()))?;
    let mut metas = Vec::with_capacity(zip.len());
    let mut seen = HashSet::new();
    let mut total_bytes = 0u64;
    let mut directory_count = 0usize;

    for index in 0..zip.len() {
        let file = zip
            .by_index(index)
            .map_err(|err| ExtractError::Archive(err.to_string()))?;
        let raw_name = file
            .name()
            .map_err(|err| ExtractError::Archive(err.to_string()))?
            .into_owned();
        let mut is_dir = file.is_dir() || raw_name.ends_with('/');
        if let Some(mode) = file.unix_mode() {
            let kind = mode & 0o170000;
            if kind == 0o120000 {
                return Err(ExtractError::UnsafeEntry(format!(
                    "symlink entry not allowed: {raw_name}"
                )));
            }
            if kind != 0 && kind != 0o100000 && kind != 0o040000 {
                return Err(ExtractError::UnsafeEntry(format!(
                    "unsupported entry type in archive: {raw_name}"
                )));
            }
            if kind == 0o040000 {
                is_dir = true;
            }
        }
        if is_dir {
            if let Some(path) = validate_entry_path(&raw_name)? {
                if !seen.insert(path.clone()) {
                    return Err(ExtractError::UnsafeEntry(format!(
                        "duplicate archive entry: {raw_name}"
                    )));
                }
                metas.push(ZipEntryMeta {
                    index,
                    path,
                    name: raw_name,
                    is_dir: true,
                    size: 0,
                });
                directory_count += 1;
            }
            continue;
        }
        let path = require_entry_path(&raw_name)?;
        if !seen.insert(path.clone()) {
            return Err(ExtractError::UnsafeEntry(format!(
                "duplicate archive entry: {raw_name}"
            )));
        }
        let size = file.size();
        total_bytes = total_bytes.saturating_add(size);
        metas.push(ZipEntryMeta {
            index,
            path,
            name: raw_name,
            is_dir: false,
            size,
        });
    }

    fs::create_dir_all(destination)?;
    for meta in &metas {
        if meta.is_dir {
            ensure_dir_chain(destination, &meta.path)?;
        } else {
            let parent = meta.path.parent().unwrap_or_else(|| Path::new(""));
            ensure_dir_chain(destination, parent)?;
        }
    }

    let file_entries: Vec<&ZipEntryMeta> = metas.iter().filter(|meta| !meta.is_dir).collect();
    let workers = if file_entries.is_empty() {
        0
    } else {
        options.requested_workers().min(file_entries.len())
    };
    let tracker = ProgressTracker::new(options.progress.clone());
    tracker.emit(ExtractEvent::Started {
        total_entries: Some(file_entries.len()),
        total_bytes: Some(total_bytes),
    });

    let next = AtomicUsize::new(0);
    let first_error: Mutex<Option<ExtractError>> = Mutex::new(None);
    if workers <= 1 {
        run_zip_worker(
            archive,
            destination,
            &file_entries,
            &next,
            &tracker,
            &first_error,
        );
    } else {
        thread::scope(|scope| {
            for _ in 0..workers {
                scope.spawn(|| {
                    run_zip_worker(
                        archive,
                        destination,
                        &file_entries,
                        &next,
                        &tracker,
                        &first_error,
                    );
                });
            }
        });
    }
    if let Some(err) = first_error.into_inner().unwrap_or(None) {
        return Err(err);
    }

    let report = ExtractReport {
        files: file_entries.len(),
        directories: directory_count,
        bytes: tracker.bytes_done(),
        workers,
    };
    tracker.emit(ExtractEvent::Finished(report.clone()));
    Ok(report)
}

/// Extracts a Modrinth modpack (`.mrpack`), which is a ZIP container.
pub fn extract_mrpack(
    archive: &Path,
    destination: &Path,
    options: &ExtractOptions,
) -> Result<ExtractReport, ExtractError> {
    extract_zip(archive, destination, options)
}

/// Extracts an archive, choosing the format by file extension
/// (`.tar.xz`, `.txz`, `.zip`, `.mrpack`).
pub fn extract_archive(
    archive: &Path,
    destination: &Path,
    options: &ExtractOptions,
) -> Result<ExtractReport, ExtractError> {
    let name = archive
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if name.ends_with(".tar.xz") || name.ends_with(".txz") {
        extract_tar_xz(archive, destination, options)
    } else if name.ends_with(".zip") || name.ends_with(".mrpack") {
        extract_zip(archive, destination, options)
    } else {
        Err(ExtractError::Archive(format!(
            "unsupported archive format: {name}"
        )))
    }
}

/// Extracts only `overrides/` and `client-overrides/` from a Modrinth
/// `.mrpack` into `destination`, stripping the override prefix.
///
/// Every entry in the archive is still validated for traversal and symlinks;
/// other entries (such as `modrinth.index.json`) are ignored.
pub fn apply_mrpack_overrides(
    archive: &Path,
    destination: &Path,
    options: &ExtractOptions,
) -> Result<ExtractReport, ExtractError> {
    let mut zip = ZipArchive::new(File::open(archive)?)
        .map_err(|err| ExtractError::Archive(err.to_string()))?;
    struct OverrideEntry {
        index: usize,
        path: PathBuf,
        name: String,
        is_dir: bool,
        mode: Option<u32>,
    }
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    let mut total_bytes = 0u64;

    for index in 0..zip.len() {
        let file = zip
            .by_index(index)
            .map_err(|err| ExtractError::Archive(err.to_string()))?;
        let raw_name = file
            .name()
            .map_err(|err| ExtractError::Archive(err.to_string()))?
            .into_owned();
        if validate_entry_path(&raw_name)?.is_none() {
            continue;
        }
        let mut is_dir = file.is_dir() || raw_name.ends_with('/');
        let mode = file.unix_mode();
        if let Some(mode) = mode {
            let kind = mode & 0o170000;
            if kind == 0o120000 {
                return Err(ExtractError::UnsafeEntry(format!(
                    "symlink entry not allowed: {raw_name}"
                )));
            }
            if kind != 0 && kind != 0o100000 && kind != 0o040000 {
                return Err(ExtractError::UnsafeEntry(format!(
                    "unsupported entry type in archive: {raw_name}"
                )));
            }
            if kind == 0o040000 {
                is_dir = true;
            }
        }
        let stripped = raw_name
            .strip_prefix("overrides/")
            .or_else(|| raw_name.strip_prefix("client-overrides/"));
        let Some(stripped) = stripped else {
            continue;
        };
        let (path, name) = if is_dir {
            match validate_entry_path(stripped)? {
                Some(path) => (path, stripped.to_string()),
                None => continue,
            }
        } else {
            (require_entry_path(stripped)?, stripped.to_string())
        };
        if !seen.insert(path.clone()) {
            return Err(ExtractError::UnsafeEntry(format!(
                "duplicate override entry: {name}"
            )));
        }
        if !is_dir {
            total_bytes = total_bytes.saturating_add(file.size());
        }
        entries.push(OverrideEntry {
            index,
            path,
            name,
            is_dir,
            mode,
        });
    }

    fs::create_dir_all(destination)?;
    for entry in &entries {
        if entry.is_dir {
            ensure_dir_chain(destination, &entry.path)?;
        } else {
            let parent = entry.path.parent().unwrap_or_else(|| Path::new(""));
            ensure_dir_chain(destination, parent)?;
        }
    }

    let file_count = entries.iter().filter(|entry| !entry.is_dir).count();
    let directory_count = entries.iter().filter(|entry| entry.is_dir).count();
    let tracker = ProgressTracker::new(options.progress.clone());
    tracker.emit(ExtractEvent::Started {
        total_entries: Some(file_count),
        total_bytes: Some(total_bytes),
    });

    let mut bytes = 0u64;
    for entry in &entries {
        if entry.is_dir {
            continue;
        }
        let mut source = zip
            .by_index(entry.index)
            .map_err(|err| ExtractError::Archive(err.to_string()))?;
        let mut writer = BufWriter::new(open_entry_file(destination, &entry.path)?);
        let expected = source.size();
        let written = copy_override(&mut source, &mut writer, expected)?;
        writer.flush()?;
        drop(writer);
        apply_unix_mode(
            &destination.join(&entry.path),
            entry.mode.map(|m| m & 0o777),
        )?;
        bytes += written;
        tracker.emit_entry(&entry.name, written);
    }

    let report = ExtractReport {
        files: file_count,
        directories: directory_count,
        bytes,
        workers: if file_count > 0 { 1 } else { 0 },
    };
    tracker.emit(ExtractEvent::Finished(report.clone()));
    Ok(report)
}

struct ZipEntryMeta {
    index: usize,
    path: PathBuf,
    name: String,
    is_dir: bool,
    #[allow(dead_code)]
    size: u64,
}

fn copy_override(
    source: &mut impl Read,
    writer: &mut impl Write,
    expected: u64,
) -> Result<u64, ExtractError> {
    let written = io::copy(&mut source.take(expected), writer)?;
    // Check for an overrun and force the ZIP reader to verify the final CRC.
    if written != expected || source.read(&mut [0])? != 0 {
        return Err(ExtractError::Archive("invalid override length".into()));
    }
    Ok(written)
}

fn run_zip_worker(
    archive: &Path,
    destination: &Path,
    file_entries: &[&ZipEntryMeta],
    next: &AtomicUsize,
    tracker: &ProgressTracker,
    first_error: &Mutex<Option<ExtractError>>,
) {
    let mut zip = match File::open(archive)
        .map_err(ExtractError::Io)
        .and_then(|file| {
            ZipArchive::new(file).map_err(|err| ExtractError::Archive(err.to_string()))
        }) {
        Ok(zip) => zip,
        Err(err) => {
            record_error(first_error, err);
            return;
        }
    };

    loop {
        if first_error
            .lock()
            .map(|slot| slot.is_some())
            .unwrap_or(true)
        {
            return;
        }
        let next_index = next.fetch_add(1, Ordering::SeqCst);
        let Some(meta) = file_entries.get(next_index) else {
            return;
        };
        let result = (|| -> Result<(), ExtractError> {
            let mut source = zip
                .by_index(meta.index)
                .map_err(|err| ExtractError::Archive(err.to_string()))?;
            let mut writer = BufWriter::new(open_entry_file(destination, &meta.path)?);
            let written = io::copy(&mut source, &mut writer)?;
            writer.flush()?;
            tracker.emit_entry(&meta.name, written);
            Ok(())
        })();
        if let Err(err) = result {
            record_error(first_error, err);
            return;
        }
    }
}

fn record_error(slot: &Mutex<Option<ExtractError>>, err: ExtractError) {
    if let Ok(mut guard) = slot.lock() {
        if guard.is_none() {
            *guard = Some(err);
        }
    }
}

pub(crate) struct ProgressTracker {
    sink: Option<Arc<ProgressFn>>,
    entries_done: AtomicUsize,
    bytes_done: AtomicU64,
}

impl ProgressTracker {
    pub(crate) fn new(sink: Option<Arc<ProgressFn>>) -> Self {
        Self {
            sink,
            entries_done: AtomicUsize::new(0),
            bytes_done: AtomicU64::new(0),
        }
    }

    pub(crate) fn emit(&self, event: ExtractEvent) {
        if let Some(sink) = &self.sink {
            sink(event);
        }
    }

    pub(crate) fn emit_entry(&self, path: &str, bytes: u64) {
        let entries_done = self.entries_done.fetch_add(1, Ordering::SeqCst) + 1;
        let bytes_done = self.bytes_done.fetch_add(bytes, Ordering::SeqCst) + bytes;
        self.emit(ExtractEvent::Entry {
            path: path.to_string(),
            bytes,
            entries_done,
            bytes_done,
        });
    }

    pub(crate) fn bytes_done(&self) -> u64 {
        self.bytes_done.load(Ordering::SeqCst)
    }
}

/// Validates an archive entry path and returns its relative safe path.
/// Returns `Ok(None)` for root directory entries such as `.` or `./`.
pub fn validate_entry_path(raw: &str) -> Result<Option<PathBuf>, ExtractError> {
    if raw.is_empty() || raw.contains('\0') || raw.starts_with('/') || raw.contains('\\') {
        return Err(ExtractError::UnsafeEntry(format!(
            "invalid archive path: {raw:?}"
        )));
    }
    let mut path = PathBuf::new();
    for component in raw.split('/') {
        if component.is_empty() || component == "." {
            continue;
        }
        // Reject parent traversal and Windows drive / NTFS stream syntax.
        if component == ".." || component.contains(':') {
            return Err(ExtractError::UnsafeEntry(format!(
                "unsafe archive path: {raw}"
            )));
        }
        path.push(component);
    }
    if path.as_os_str().is_empty() {
        Ok(None)
    } else {
        Ok(Some(path))
    }
}

pub(crate) fn require_entry_path(raw: &str) -> Result<PathBuf, ExtractError> {
    validate_entry_path(raw)?
        .ok_or_else(|| ExtractError::UnsafeEntry(format!("empty archive path: {raw:?}")))
}

fn validate_intra_root_symlink(entry_relative: &Path, target: &str) -> Result<(), ExtractError> {
    if target.is_empty()
        || target.contains('\0')
        || target.starts_with('/')
        || target.contains('\\')
        || target.contains(':')
    {
        return Err(ExtractError::UnsafeEntry(format!(
            "unsafe symlink target {target:?} for {}",
            entry_relative.display()
        )));
    }
    let mut depth: isize = entry_relative
        .parent()
        .map(|parent| parent.components().count() as isize)
        .unwrap_or(0);
    for component in target.split('/') {
        if component.is_empty() || component == "." {
            continue;
        }
        if component == ".." {
            depth -= 1;
            if depth < 0 {
                return Err(ExtractError::UnsafeEntry(format!(
                    "symlink target escapes archive root: {} -> {target}",
                    entry_relative.display()
                )));
            }
        } else {
            depth += 1;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn create_safe_symlink(
    destination: &Path,
    relative: &Path,
    target: &str,
) -> Result<(), ExtractError> {
    let link_path = destination.join(relative);
    if fs::symlink_metadata(&link_path).is_ok() {
        let _ = fs::remove_file(&link_path);
    }
    std::os::unix::fs::symlink(target, &link_path)?;
    Ok(())
}

#[cfg(not(unix))]
fn create_safe_symlink(
    _destination: &Path,
    _relative: &Path,
    _target: &str,
) -> Result<(), ExtractError> {
    // Non-Unix hosts (e.g. Windows without developer-mode symlink privilege)
    // validate the target stays within root and skip creating legal/doc symlinks.
    Ok(())
}

/// Creates `relative_dir` under `root` one component at a time, refusing to
/// traverse any existing symlink inside the destination tree.
pub(crate) fn ensure_dir_chain(root: &Path, relative_dir: &Path) -> Result<(), ExtractError> {
    let mut current = root.to_path_buf();
    for component in relative_dir.components() {
        current.push(component.as_os_str());
        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Err(ExtractError::UnsafeEntry(format!(
                        "destination path contains symlink: {}",
                        current.display()
                    )));
                }
                if !meta.is_dir() {
                    return Err(ExtractError::Io(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        format!(
                            "destination parent is not a directory: {}",
                            current.display()
                        ),
                    )));
                }
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => fs::create_dir(&current)?,
            Err(err) => return Err(err.into()),
        }
    }
    Ok(())
}

pub(crate) fn open_entry_file(root: &Path, relative: &Path) -> Result<File, ExtractError> {
    let target = root.join(relative);
    match fs::symlink_metadata(&target) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(ExtractError::UnsafeEntry(format!(
                    "destination path is a symlink: {}",
                    target.display()
                )));
            }
            if meta.is_dir() {
                return Err(ExtractError::Io(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!("destination path is a directory: {}", target.display()),
                )));
            }
            if meta.permissions().readonly() {
                make_writable(&target)?;
            }
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => return Err(err.into()),
    }
    Ok(File::create(&target)?)
}

#[cfg(unix)]
fn make_writable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o644))
}

#[cfg(not(unix))]
#[allow(clippy::permissions_set_readonly_false)] // Windows: clear the read-only attribute only
fn make_writable(path: &Path) -> io::Result<()> {
    let mut permissions = fs::metadata(path)?.permissions();
    permissions.set_readonly(false);
    fs::set_permissions(path, permissions)
}

#[cfg(unix)]
pub(crate) fn apply_unix_mode(path: &Path, mode: Option<u32>) -> Result<(), ExtractError> {
    use std::os::unix::fs::PermissionsExt;
    if let Some(mode) = mode {
        fs::set_permissions(path, fs::Permissions::from_mode(mode & 0o777))?;
    }
    Ok(())
}

#[cfg(not(unix))]
pub(crate) fn apply_unix_mode(_path: &Path, _mode: Option<u32>) -> Result<(), ExtractError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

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
                .join(format!("opencore-extract-test-{}-{id}", std::process::id()));
            fs::create_dir_all(&root).unwrap();
            Self { root }
        }

        fn path(&self, name: &str) -> PathBuf {
            self.root.join(name)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            make_tree_writable(&self.root);
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn make_tree_writable(path: &Path) {
        let Ok(meta) = fs::symlink_metadata(path) else {
            return;
        };
        if meta.file_type().is_symlink() {
            return;
        }
        if meta.is_dir() {
            if let Ok(entries) = fs::read_dir(path) {
                for entry in entries.flatten() {
                    make_tree_writable(&entry.path());
                }
            }
        } else if meta.permissions().readonly() {
            let _ = make_writable(path);
        }
    }

    struct ZipFixture<'a> {
        name: &'a str,
        data: &'a [u8],
        dir: bool,
        symlink: bool,
    }

    impl<'a> ZipFixture<'a> {
        fn file(name: &'a str, data: &'a [u8]) -> Self {
            Self {
                name,
                data,
                dir: false,
                symlink: false,
            }
        }

        fn dir(name: &'a str) -> Self {
            Self {
                name,
                data: &[],
                dir: true,
                symlink: false,
            }
        }

        fn symlink(name: &'a str, target: &'a str) -> Self {
            Self {
                name,
                data: target.as_bytes(),
                dir: false,
                symlink: true,
            }
        }
    }

    fn write_zip(path: &Path, fixtures: &[ZipFixture<'_>]) {
        let file = File::create(path).unwrap();
        let mut writer = ZipWriter::new(file);
        for fixture in fixtures {
            if fixture.symlink {
                let target = std::str::from_utf8(fixture.data).unwrap();
                writer
                    .add_symlink(fixture.name, target, SimpleFileOptions::default())
                    .unwrap();
                continue;
            }
            let options =
                SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            if fixture.dir {
                writer.add_directory(fixture.name, options).unwrap();
            } else {
                writer.start_file(fixture.name, options).unwrap();
                writer.write_all(fixture.data).unwrap();
            }
        }
        writer.finish().unwrap();
    }

    struct RawTarEntry<'a> {
        name: &'a str,
        typeflag: u8,
        mode: u32,
        linkname: &'a str,
        data: &'a [u8],
    }

    impl<'a> RawTarEntry<'a> {
        fn file(name: &'a str, mode: u32, data: &'a [u8]) -> Self {
            Self {
                name,
                typeflag: b'0',
                mode,
                linkname: "",
                data,
            }
        }

        fn dir(name: &'a str, mode: u32) -> Self {
            Self {
                name,
                typeflag: b'5',
                mode,
                linkname: "",
                data: &[],
            }
        }

        fn link(name: &'a str, typeflag: u8, target: &'a str) -> Self {
            Self {
                name,
                typeflag,
                mode: 0o777,
                linkname: target,
                data: &[],
            }
        }
    }

    fn write_octal(field: &mut [u8], value: u64) {
        let digits = field.len() - 1;
        let text = format!("{value:0digits$o}");
        field[..digits].copy_from_slice(text.as_bytes());
        field[digits] = 0;
    }

    fn raw_tar(entries: &[RawTarEntry<'_>]) -> Vec<u8> {
        let mut out = Vec::new();
        for entry in entries {
            let mut header = [0u8; 512];
            let name = entry.name.as_bytes();
            assert!(name.len() < 100, "tar test name too long");
            header[..name.len()].copy_from_slice(name);
            write_octal(&mut header[100..108], u64::from(entry.mode));
            write_octal(&mut header[108..116], 0);
            write_octal(&mut header[116..124], 0);
            write_octal(&mut header[124..136], entry.data.len() as u64);
            write_octal(&mut header[136..148], 0);
            header[148..156].fill(b' ');
            header[156] = entry.typeflag;
            let link = entry.linkname.as_bytes();
            if !link.is_empty() {
                header[157..157 + link.len()].copy_from_slice(link);
            }
            header[257..263].copy_from_slice(b"ustar\0");
            header[263..265].copy_from_slice(b"00");
            let checksum: u64 = header.iter().map(|byte| u64::from(*byte)).sum();
            let checksum_text = format!("{checksum:06o}\0 ");
            header[148..156].copy_from_slice(checksum_text.as_bytes());
            out.extend_from_slice(&header);
            out.extend_from_slice(entry.data);
            let remainder = entry.data.len() % 512;
            if remainder != 0 {
                out.extend(std::iter::repeat_n(0u8, 512 - remainder));
            }
        }
        out.extend(std::iter::repeat_n(0u8, 1024));
        out
    }

    fn write_tar_xz(path: &Path, entries: &[RawTarEntry<'_>]) {
        let tar_bytes = raw_tar(entries);
        let file = File::create(path).unwrap();
        let mut writer = lzma_rust2::XzWriter::new(file, lzma_rust2::XzOptions::default()).unwrap();
        writer.write_all(&tar_bytes).unwrap();
        writer.finish().unwrap();
    }

    #[test]
    fn overrides_must_match_declared_length() {
        for (expected, valid) in [(0, false), (2, false), (3, true), (4, false)] {
            let mut output = Vec::new();
            let result = copy_override(&mut &b"abc"[..], &mut output, expected);
            assert_eq!(result.is_ok(), valid);
            assert_eq!(output, b"abc"[..(expected as usize).min(3)]);
        }
        assert_eq!(copy_override(&mut &b""[..], &mut Vec::new(), 0).unwrap(), 0);
    }

    #[test]
    fn extracts_zip_in_parallel_with_progress() {
        let dir = TestDir::new();
        let archive = dir.path("pack.zip");
        let payloads: Vec<Vec<u8>> = (0..12)
            .map(|index| format!("file-{index}-{}", "x".repeat(128)).into_bytes())
            .collect();
        let mut total_bytes = 0u64;
        let mut fixtures = vec![ZipFixture::dir("nested/")];
        for (index, payload) in payloads.iter().enumerate() {
            total_bytes += payload.len() as u64;
            let name = format!("nested/file-{index}.txt");
            fixtures.push(ZipFixture::file(Box::leak(name.into_boxed_str()), payload));
        }
        write_zip(&archive, &fixtures);

        let events: Arc<Mutex<Vec<ExtractEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let sink_events = Arc::clone(&events);
        let options = ExtractOptions::default()
            .with_threads(4)
            .with_progress(move |event| sink_events.lock().unwrap().push(event));
        let destination = dir.path("out");

        let report = extract_zip(&archive, &destination, &options).unwrap();
        assert_eq!(report.files, 12);
        assert_eq!(report.directories, 1);
        assert_eq!(report.bytes, total_bytes);
        assert_eq!(report.workers, 4);
        for (index, payload) in payloads.iter().enumerate() {
            let content = fs::read(destination.join(format!("nested/file-{index}.txt"))).unwrap();
            assert_eq!(&content, payload);
        }

        let recorded = events.lock().unwrap();
        match recorded.first() {
            Some(ExtractEvent::Started {
                total_entries: Some(12),
                total_bytes: Some(bytes),
            }) => assert_eq!(*bytes, total_bytes),
            other => panic!("unexpected first event: {other:?}"),
        }
        match recorded.last() {
            Some(ExtractEvent::Finished(finished)) => assert_eq!(finished, &report),
            other => panic!("unexpected last event: {other:?}"),
        }
        let entries: Vec<&ExtractEvent> = recorded
            .iter()
            .filter(|event| matches!(event, ExtractEvent::Entry { .. }))
            .collect();
        assert_eq!(entries.len(), 12);
        let max_entries = entries
            .iter()
            .filter_map(|event| match event {
                ExtractEvent::Entry { entries_done, .. } => Some(*entries_done),
                _ => None,
            })
            .max();
        let max_bytes = entries
            .iter()
            .filter_map(|event| match event {
                ExtractEvent::Entry { bytes_done, .. } => Some(*bytes_done),
                _ => None,
            })
            .max();
        assert_eq!(max_entries, Some(12));
        assert_eq!(max_bytes, Some(total_bytes));
    }

    #[test]
    fn zip_rejects_parent_traversal_before_writing() {
        let dir = TestDir::new();
        let archive = dir.path("slip.zip");
        write_zip(
            &archive,
            &[
                ZipFixture::file("safe.txt", b"safe"),
                ZipFixture::file("../evil.txt", b"evil"),
            ],
        );
        let destination = dir.path("out");
        let err = extract_zip(&archive, &destination, &ExtractOptions::default()).unwrap_err();
        assert!(matches!(err, ExtractError::UnsafeEntry(_)), "{err:?}");
        assert!(!dir.path("evil.txt").exists());
        assert!(!destination.exists());
    }

    #[test]
    fn zip_rejects_absolute_and_backslash_paths() {
        for (name, archive_name) in [
            ("abs.zip", "/tmp/evil.txt"),
            ("backslash.zip", "dir\\evil.txt"),
        ] {
            let dir = TestDir::new();
            let archive = dir.path(name);
            write_zip(&archive, &[ZipFixture::file(archive_name, b"evil")]);
            let destination = dir.path("out");
            let err = extract_zip(&archive, &destination, &ExtractOptions::default()).unwrap_err();
            assert!(matches!(err, ExtractError::UnsafeEntry(_)), "{err:?}");
            assert!(!destination.exists());
        }
    }

    #[test]
    fn zip_rejects_symlink_entries() {
        let dir = TestDir::new();
        let archive = dir.path("link.zip");
        write_zip(&archive, &[ZipFixture::symlink("link", "/etc/passwd")]);
        let destination = dir.path("out");
        let err = extract_zip(&archive, &destination, &ExtractOptions::default()).unwrap_err();
        assert!(matches!(err, ExtractError::UnsafeEntry(_)), "{err:?}");
        assert!(!destination.exists());
    }

    #[cfg(unix)]
    #[test]
    fn zip_rejects_pre_existing_destination_symlink() {
        use std::os::unix::fs::symlink;

        let dir = TestDir::new();
        let archive = dir.path("pack.zip");
        write_zip(&archive, &[ZipFixture::file("link/evil.txt", b"evil")]);
        let destination = dir.path("out");
        let outside = dir.path("outside");
        fs::create_dir_all(&destination).unwrap();
        fs::create_dir_all(&outside).unwrap();
        symlink(&outside, destination.join("link")).unwrap();

        let err = extract_zip(&archive, &destination, &ExtractOptions::default()).unwrap_err();
        assert!(matches!(err, ExtractError::UnsafeEntry(_)), "{err:?}");
        assert!(!outside.join("evil.txt").exists());
    }

    #[test]
    fn stream_rejects_truncated_and_damaged_footers() {
        let dir = TestDir::new();
        let archive = dir.path("test.tar.xz");
        write_tar_xz(
            &archive,
            &[RawTarEntry::file("bin/test", 0o644, b"content")],
        );
        let good = fs::read(&archive).unwrap();
        for offset in [1usize, 8, 12] {
            let index = good.len() - offset;
            let mut damaged = good.clone();
            damaged[index] ^= 1;
            for input in [&good[..index], &damaged[..]] {
                fs::write(&archive, input).unwrap();
                let destination = dir.path(&format!("bad-{offset}-{}", input.len()));
                assert!(extract_tar_xz(
                    &archive,
                    &destination,
                    &ExtractOptions::default().with_threads(1)
                )
                .is_err());
            }
        }
    }

    #[test]
    fn stream_matches_parallel_output_and_rejects_unsafe_paths() {
        let dir = TestDir::new();
        let archive = dir.path("runtime.tar.xz");
        let payload = vec![42_u8; 512 * 1024 + 17];
        write_tar_xz(
            &archive,
            &[
                RawTarEntry::file("lib/large", 0o644, &payload),
                RawTarEntry::file("bin/java", 0o755, b"java"),
            ],
        );
        for workers in [1, 3] {
            let output = dir.path(&format!("out-{workers}"));
            let options = ExtractOptions::default().with_threads(workers);
            let report = extract_tar_xz(&archive, &output, &options).unwrap();
            assert_eq!(report.workers, workers);
            assert_eq!(report.files, 2);
            assert_eq!(report.bytes, payload.len() as u64 + 4);
            assert_eq!(fs::read(output.join("lib/large")).unwrap(), payload);
            assert_eq!(fs::read(output.join("bin/java")).unwrap(), b"java");
        }
        write_tar_xz(&archive, &[RawTarEntry::file("../escape", 0o644, b"x")]);
        assert!(matches!(
            extract_tar_xz(
                &archive,
                &dir.path("unsafe"),
                &ExtractOptions::default().with_threads(1)
            ),
            Err(ExtractError::UnsafeEntry(_))
        ));
        assert!(!dir.path("escape").exists());
    }

    #[test]
    fn extracts_tar_xz_and_preserves_files() {
        let dir = TestDir::new();
        let archive = dir.path("jre.tar.xz");
        let script = b"#!/bin/sh\necho opencore\n";
        write_tar_xz(
            &archive,
            &[
                RawTarEntry::dir("./", 0o755),
                RawTarEntry::dir("./bin/", 0o755),
                RawTarEntry::file("./bin/java", 0o755, script),
                RawTarEntry::file("lib/libjvm.so", 0o644, b"shared-object"),
            ],
        );

        let events: Arc<Mutex<Vec<ExtractEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let sink_events = Arc::clone(&events);
        let options = ExtractOptions::default()
            .with_threads(2)
            .with_progress(move |event| sink_events.lock().unwrap().push(event));
        let destination = dir.path("jre");

        let report = extract_tar_xz(&archive, &destination, &options).unwrap();
        assert_eq!(report.files, 2);
        assert_eq!(report.directories, 1);
        assert_eq!(report.bytes, (script.len() + b"shared-object".len()) as u64);
        assert_eq!(fs::read(destination.join("bin/java")).unwrap(), script);
        assert_eq!(
            fs::read(destination.join("lib/libjvm.so")).unwrap(),
            b"shared-object"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(destination.join("bin/java"))
                .unwrap()
                .permissions()
                .mode();
            assert_ne!(mode & 0o111, 0, "executable bit should be preserved");
        }

        let recorded = events.lock().unwrap();
        assert!(matches!(
            recorded.first(),
            Some(ExtractEvent::Started {
                total_entries: None,
                total_bytes: None
            })
        ));
        match recorded.last() {
            Some(ExtractEvent::Finished(finished)) => assert_eq!(finished, &report),
            other => panic!("unexpected last event: {other:?}"),
        }
        assert_eq!(
            recorded
                .iter()
                .filter(|event| matches!(event, ExtractEvent::Entry { .. }))
                .count(),
            2
        );
    }

    #[test]
    fn tar_xz_rejects_traversal_and_absolute_paths() {
        for (label, name) in [
            ("traversal", "../evil.txt"),
            ("absolute", "/tmp/evil.txt"),
            ("backslash", "dir\\evil.txt"),
        ] {
            let dir = TestDir::new();
            let archive = dir.path(&format!("{label}.tar.xz"));
            write_tar_xz(&archive, &[RawTarEntry::file(name, 0o644, b"evil")]);
            let destination = dir.path("out");
            let err =
                extract_tar_xz(&archive, &destination, &ExtractOptions::default()).unwrap_err();
            assert!(matches!(err, ExtractError::UnsafeEntry(_)), "{err:?}");
            assert!(!dir.path("evil.txt").exists());
        }
    }

    #[test]
    fn tar_xz_rejects_symlinks_hardlinks_and_special_files() {
        for (label, entry) in [
            ("symlink", RawTarEntry::link("link", b'2', "/etc/passwd")),
            ("hardlink", RawTarEntry::link("link", b'1', "bin/java")),
            (
                "fifo",
                RawTarEntry {
                    name: "pipe",
                    typeflag: b'6',
                    mode: 0o644,
                    linkname: "",
                    data: &[],
                },
            ),
        ] {
            let dir = TestDir::new();
            let archive = dir.path(&format!("{label}.tar.xz"));
            write_tar_xz(&archive, &[entry]);
            let destination = dir.path("out");
            let err =
                extract_tar_xz(&archive, &destination, &ExtractOptions::default()).unwrap_err();
            assert!(matches!(err, ExtractError::UnsafeEntry(_)), "{err:?}");
            assert!(!destination.join("link").exists());
            assert!(!destination.join("pipe").exists());
        }
    }

    #[test]
    fn mrpack_alias_and_extension_dispatch_work() {
        let dir = TestDir::new();
        let archive = dir.path("modpack.mrpack");
        write_zip(
            &archive,
            &[
                ZipFixture::file("modrinth.index.json", b"{}"),
                ZipFixture::file("overrides/config/test.cfg", b"enabled=true"),
            ],
        );
        let destination = dir.path("extracted");
        let report = extract_mrpack(&archive, &destination, &ExtractOptions::default()).unwrap();
        assert_eq!(report.files, 2);
        assert_eq!(
            fs::read(destination.join("overrides/config/test.cfg")).unwrap(),
            b"enabled=true"
        );

        let dispatched = dir.path("dispatched");
        let report = extract_archive(&archive, &dispatched, &ExtractOptions::default()).unwrap();
        assert_eq!(report.files, 2);

        let unknown = dir.path("unknown.rar");
        let err =
            extract_archive(&unknown, &dir.path("nope"), &ExtractOptions::default()).unwrap_err();
        assert!(matches!(err, ExtractError::Archive(_)));
    }

    #[test]
    fn parallel_zip_extraction_performance_smoke() {
        let dir = TestDir::new();
        let archive = dir.path("bulk.zip");
        let payload = vec![0x5a_u8; 32 * 1024];
        let mut fixtures = Vec::new();
        let names: Vec<String> = (0..64)
            .map(|index| format!("bulk/file-{index:02}.bin"))
            .collect();
        for name in &names {
            fixtures.push(ZipFixture::file(name, &payload));
        }
        write_zip(&archive, &fixtures);

        let destination = dir.path("bulk-out");
        let options = ExtractOptions::default().with_threads(4);
        let started = Instant::now();
        let report = extract_zip(&archive, &destination, &options).unwrap();
        let elapsed = started.elapsed();

        assert_eq!(report.files, 64);
        assert_eq!(report.bytes, 64 * payload.len() as u64);
        assert!(report.workers >= 2);
        assert_eq!(
            fs::read(destination.join("bulk/file-00.bin")).unwrap(),
            payload
        );
        assert!(
            elapsed < std::time::Duration::from_secs(2),
            "parallel zip extraction too slow: {elapsed:?}"
        );
    }

    #[test]
    fn rejects_empty_or_traversal_entry_path_helpers() {
        assert!(matches!(
            validate_entry_path("../x"),
            Err(ExtractError::UnsafeEntry(_))
        ));
        assert!(matches!(
            validate_entry_path("/x"),
            Err(ExtractError::UnsafeEntry(_))
        ));
        assert!(matches!(
            validate_entry_path("C:evil"),
            Err(ExtractError::UnsafeEntry(_))
        ));
        assert!(matches!(validate_entry_path("./"), Ok(None)));
        assert_eq!(
            validate_entry_path("./a/b.txt").unwrap(),
            Some(PathBuf::from("a/b.txt"))
        );
    }

    #[test]
    fn safe_symlinks_allow_intra_root_and_reject_escapes() {
        assert!(validate_intra_root_symlink(
            Path::new("legal/jdk.xml/LICENSE"),
            "../java.base/LICENSE"
        )
        .is_ok());
        assert!(matches!(
            validate_intra_root_symlink(Path::new("legal/jdk.xml/LICENSE"), "../../../etc/passwd"),
            Err(ExtractError::UnsafeEntry(_))
        ));
        assert!(matches!(
            validate_intra_root_symlink(Path::new("legal/jdk.xml/LICENSE"), "/etc/passwd"),
            Err(ExtractError::UnsafeEntry(_))
        ));
    }
}
