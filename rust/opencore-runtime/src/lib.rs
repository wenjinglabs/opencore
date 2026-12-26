//! CAS runtime pack management: content-addressed read-only blobs (`runtime/blobs/<sha256>`),
//! manifest catalog and on-demand download/repair.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha2::{Digest as _, Sha256};
use thiserror::Error;

use opencore_launch::RendererMetadata;

use opencore_download::{
    remove_file_force, set_readonly_0444, DownloadError, DownloadRequest, Downloader,
};
use opencore_extract::{
    extract_tar_xz, extract_zip, validate_entry_path, ExtractError, ExtractOptions,
};

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
    #[error("download error: {0}")]
    Download(#[from] DownloadError),
    #[error("extract error: {0}")]
    Extract(#[from] ExtractError),
    #[error("invalid runtime manifest: {0}")]
    InvalidManifest(String),
    #[error("invalid sha256: {0}")]
    InvalidSha256(String),
    #[error("runtime pack not in catalog: {0:?}")]
    PackNotInCatalog(RuntimePackId),
    #[error("missing or corrupt offline runtime file {0}, reimport the local archive")]
    OfflineFileUnavailable(String),
}

/// All supported runtime pack identifiers (JREs, LWJGL, renderers and native libs).
///
/// Besides the built-in packs, `RendererCustom("<id>")` reserves the key
/// `renderer-<id>` for third-party renderer packs declared in runtime manifests.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuntimePackId {
    Jre17,
    Jre21,
    Jre25,
    Lwjgl33,
    Lwjgl34,
    Lwjgl343,
    RendererMobileGlues,
    RendererZink,
    RendererAngle,
    RendererTurnip,
    RendererGl4es,
    Openal,
    Sdl3,
    Jna,
    Libjsound,
    RendererCustom(String),
}

/// Custom renderer ids become part of directory names, so restrict them to a
/// safe portable character set.
pub fn is_valid_custom_renderer_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id != "."
        && id != ".."
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

impl RuntimePackId {
    pub const ALL: [RuntimePackId; 15] = [
        Self::Jre17,
        Self::Jre21,
        Self::Jre25,
        Self::Lwjgl33,
        Self::Lwjgl34,
        Self::Lwjgl343,
        Self::RendererMobileGlues,
        Self::RendererZink,
        Self::RendererAngle,
        Self::RendererTurnip,
        Self::RendererGl4es,
        Self::Openal,
        Self::Sdl3,
        Self::Jna,
        Self::Libjsound,
    ];

    pub fn key(&self) -> String {
        match self {
            Self::Jre17 => "jre-17".to_string(),
            Self::Jre21 => "jre-21".to_string(),
            Self::Jre25 => "jre-25".to_string(),
            Self::Lwjgl33 => "lwjgl-3.3".to_string(),
            Self::Lwjgl34 => "lwjgl-3.4".to_string(),
            Self::Lwjgl343 => "lwjgl-3.4.3".to_string(),
            Self::RendererMobileGlues => "renderer-mobileglues".to_string(),
            Self::RendererZink => "renderer-zink".to_string(),
            Self::RendererAngle => "renderer-angle".to_string(),
            Self::RendererTurnip => "renderer-turnip".to_string(),
            Self::RendererGl4es => "renderer-gl4es".to_string(),
            Self::Openal => "openal".to_string(),
            Self::Sdl3 => "sdl3".to_string(),
            Self::Jna => "jna".to_string(),
            Self::Libjsound => "libjsound".to_string(),
            Self::RendererCustom(id) => format!("renderer-{id}"),
        }
    }

    pub fn parse_key(value: &str) -> Option<Self> {
        let builtin = match value {
            "jre-17" => Some(Self::Jre17),
            "jre-21" => Some(Self::Jre21),
            "jre-25" => Some(Self::Jre25),
            "lwjgl-3.3" => Some(Self::Lwjgl33),
            "lwjgl-3.4" => Some(Self::Lwjgl34),
            "lwjgl-3.4.3" => Some(Self::Lwjgl343),
            "renderer-mobileglues" => Some(Self::RendererMobileGlues),
            "renderer-zink" => Some(Self::RendererZink),
            "renderer-angle" => Some(Self::RendererAngle),
            "renderer-turnip" => Some(Self::RendererTurnip),
            "renderer-gl4es" => Some(Self::RendererGl4es),
            "openal" => Some(Self::Openal),
            "sdl3" => Some(Self::Sdl3),
            "jna" => Some(Self::Jna),
            "libjsound" => Some(Self::Libjsound),
            _ => None,
        };
        if builtin.is_some() {
            return builtin;
        }
        let custom = value.strip_prefix("renderer-")?;
        if is_valid_custom_renderer_id(custom) {
            Some(Self::RendererCustom(custom.to_string()))
        } else {
            None
        }
    }
}

impl std::fmt::Display for RuntimePackId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.key())
    }
}

impl<'de> Deserialize<'de> for RuntimePackId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::parse_key(&value)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown runtime pack id: {value}")))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimePackFile {
    pub path: String,
    pub sha256: String,
    pub size: u64,
    pub urls: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimePackSpec {
    pub id: RuntimePackId,
    pub version: Option<String>,
    pub files: Vec<RuntimePackFile>,
    /// Optional renderer plugin metadata (library name, env, ABI/API/LWJGL requirements).
    pub renderer: Option<RendererMetadata>,
}

#[derive(Debug, Clone, Default)]
pub struct RuntimePackCatalog {
    packs: BTreeMap<RuntimePackId, RuntimePackSpec>,
}

#[derive(Debug, Deserialize)]
struct RawRuntimePackManifest {
    #[serde(default)]
    packs: Vec<RawRuntimePackSpec>,
}

#[derive(Debug, Deserialize)]
struct RawRuntimePackSpec {
    id: RuntimePackId,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    files: Vec<RawRuntimePackFile>,
    #[serde(default)]
    renderer: Option<RendererMetadata>,
}

#[derive(Debug, Deserialize)]
struct RawRuntimePackFile {
    path: String,
    sha256: String,
    size: u64,
    #[serde(default)]
    urls: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct FlatRuntimeManifestEntry {
    path: String,
    size: u64,
    sha256: String,
}

impl RuntimePackCatalog {
    /// Parses a runtime pack manifest JSON document (standard `packs.json` format).
    pub fn parse(json: &str) -> Result<Self, RuntimeError> {
        Self::parse_with_base(json, None)
    }

    /// Parses either standard `packs.json` or a flat key-value runtime manifest
    /// (e.g. `https://mirror.example.com/runtime/manifest.json`), resolving
    /// relative URLs against `base_url` when supplied. Flat entries without a
    /// base may name an existing local blob as `blobs/<sha256>`. These never
    /// fall back to a remote source or read a user-supplied filesystem path.
    pub fn parse_with_base(json: &str, base_url: Option<&str>) -> Result<Self, RuntimeError> {
        let value: serde_json::Value = serde_json::from_str(json)?;
        let Some(object) = value.as_object() else {
            return Err(RuntimeError::InvalidManifest(
                "manifest root must be a JSON object".to_string(),
            ));
        };
        if object.contains_key("packs") {
            let raw: RawRuntimePackManifest = serde_json::from_value(value)?;
            return Self::from_raw_packs(raw, base_url);
        }
        let flat: BTreeMap<String, FlatRuntimeManifestEntry> = serde_json::from_value(value)?;
        Self::from_flat_manifest(&flat, base_url)
    }

    fn from_raw_packs(
        raw: RawRuntimePackManifest,
        base_url: Option<&str>,
    ) -> Result<Self, RuntimeError> {
        let mut packs = BTreeMap::new();
        for raw_pack in raw.packs {
            let mut files = Vec::with_capacity(raw_pack.files.len());
            for raw_file in raw_pack.files {
                let sha256 = normalize_sha256(&raw_file.sha256)?;
                if validate_entry_path(&raw_file.path)
                    .map_err(|err| {
                        RuntimeError::InvalidManifest(format!(
                            "unsafe path {}: {err}",
                            raw_file.path
                        ))
                    })?
                    .is_none()
                {
                    return Err(RuntimeError::InvalidManifest(format!(
                        "empty path in pack {}",
                        raw_pack.id.key()
                    )));
                }
                if raw_file.urls.is_empty() {
                    return Err(RuntimeError::InvalidManifest(format!(
                        "pack {} file {} has no URLs",
                        raw_pack.id.key(),
                        raw_file.path
                    )));
                }
                let mut resolved_urls = Vec::with_capacity(raw_file.urls.len());
                for url in &raw_file.urls {
                    let resolved = resolve_manifest_url(url, base_url).ok_or_else(|| {
                        RuntimeError::InvalidManifest(format!(
                            "invalid URL for {}: {url}",
                            raw_file.path
                        ))
                    })?;
                    resolved_urls.push(resolved);
                }
                files.push(RuntimePackFile {
                    path: raw_file.path,
                    sha256,
                    size: raw_file.size,
                    urls: resolved_urls,
                });
            }
            if let Some(renderer) = &raw_pack.renderer {
                validate_renderer_metadata(renderer, &raw_pack.id.key())?;
            }
            if packs.contains_key(&raw_pack.id) {
                return Err(RuntimeError::InvalidManifest(format!(
                    "duplicate runtime pack id: {}",
                    raw_pack.id.key()
                )));
            }
            packs.insert(
                raw_pack.id.clone(),
                RuntimePackSpec {
                    id: raw_pack.id,
                    version: raw_pack.version,
                    files,
                    renderer: raw_pack.renderer,
                },
            );
        }
        Ok(Self { packs })
    }

    fn from_flat_manifest(
        flat: &BTreeMap<String, FlatRuntimeManifestEntry>,
        base_url: Option<&str>,
    ) -> Result<Self, RuntimeError> {
        let mut packs = BTreeMap::new();
        let mut register = |id: RuntimePackId,
                            keys: &[&str],
                            optional_keys: &[&str]|
         -> Result<(), RuntimeError> {
            let mut files = Vec::new();
            for key in keys {
                let Some(entry) = flat.get(*key) else {
                    return Ok(());
                };
                files.push(flat_entry_to_pack_file(key, entry, base_url)?);
            }
            for key in optional_keys {
                if let Some(entry) = flat.get(*key) {
                    files.push(flat_entry_to_pack_file(key, entry, base_url)?);
                }
            }
            if !files.is_empty() {
                packs.insert(
                    id.clone(),
                    RuntimePackSpec {
                        id,
                        version: None,
                        files,
                        renderer: None,
                    },
                );
            }
            Ok(())
        };

        register(
            RuntimePackId::Jre17,
            &[
                "java/jre17/universal.tar.xz",
                if cfg!(target_arch = "x86_64") {
                    "java/jre17/bin-x86_64.tar.xz"
                } else {
                    "java/jre17/bin-arm64.tar.xz"
                },
            ],
            &[],
        )?;
        register(
            RuntimePackId::Jre21,
            &[
                "java/jre21/universal.tar.xz",
                if cfg!(target_arch = "x86_64") {
                    "java/jre21/bin-x86_64.tar.xz"
                } else {
                    "java/jre21/bin-arm64.tar.xz"
                },
            ],
            &[],
        )?;
        register(
            RuntimePackId::Jre25,
            &[
                "java/jre25/universal.tar.xz",
                if cfg!(target_arch = "x86_64") {
                    "java/jre25/bin-x86_64.tar.xz"
                } else {
                    "java/jre25/bin-arm64.tar.xz"
                },
            ],
            &[],
        )?;
        register(RuntimePackId::Lwjgl33, &["lwjgl/3.3.3"], &[])?;
        register(RuntimePackId::Lwjgl34, &["lwjgl/3.4.1"], &[])?;
        register(RuntimePackId::Lwjgl343, &["lwjgl/3.4.3"], &[])?;
        register(
            RuntimePackId::RendererMobileGlues,
            &["mobile/libmobileglues.so"],
            &["cpp/libc++_shared.so"],
        )?;
        register(
            RuntimePackId::RendererGl4es,
            &["gl4es/libgl4es_114.so"],
            &["cpp/libc++_shared.so"],
        )?;
        register(
            RuntimePackId::RendererAngle,
            &["angle/libEGL_angle.so", "angle/libGLESv2_angle.so"],
            &["cpp/libc++_shared.so"],
        )?;
        register(
            RuntimePackId::RendererZink,
            &[
                "zink/libEGL_mesa.so",
                "zink/libglapi.so",
                "zink/libzink_dri.so",
            ],
            &["cpp/libc++_shared.so"],
        )?;
        register(
            RuntimePackId::RendererTurnip,
            &["turnip/libvulkan_freedreno.so"],
            &[],
        )?;
        register(RuntimePackId::Openal, &["game/libopenal.so"], &[])?;
        register(RuntimePackId::Sdl3, &["game/libSDL3.so"], &[])?;
        let jna_keys: Vec<&str> = flat
            .keys()
            .map(String::as_str)
            .filter(|key| key.starts_with("jna/") && key.ends_with("/libjnidispatch.so"))
            .collect();
        if !jna_keys.is_empty() {
            register(RuntimePackId::Jna, &jna_keys, &[])?;
        }
        register(
            RuntimePackId::Libjsound,
            &["jsound/libjsound.so"],
            &["cpp/libc++_shared.so"],
        )?;

        // Flat manifest custom renderer entries: `renderer/<id>/<relative-path>`.
        let mut custom_groups: BTreeMap<String, Vec<(&str, &str)>> = BTreeMap::new();
        for key in flat.keys() {
            let Some(rest) = key.strip_prefix("renderer/") else {
                continue;
            };
            let Some((id, relative)) = rest.split_once('/') else {
                continue;
            };
            if is_valid_custom_renderer_id(id) && !relative.is_empty() {
                custom_groups
                    .entry(id.to_string())
                    .or_default()
                    .push((key.as_str(), relative));
            }
        }
        for (id, entries) in custom_groups {
            let mut files = Vec::with_capacity(entries.len());
            for (key, relative) in entries {
                if validate_entry_path(relative)
                    .map_err(|err| {
                        RuntimeError::InvalidManifest(format!(
                            "unsafe custom renderer path {relative}: {err}"
                        ))
                    })?
                    .is_none()
                {
                    return Err(RuntimeError::InvalidManifest(format!(
                        "empty custom renderer path under {key}"
                    )));
                }
                let entry = flat.get(key).expect("custom renderer key exists");
                let mut file = flat_entry_to_pack_file(key, entry, base_url)?;
                file.path = relative.to_string();
                files.push(file);
            }
            let mut so_files = files.iter().filter(|file| file.path.ends_with(".so"));
            let library = match (so_files.next(), so_files.next()) {
                (Some(single), None) => single
                    .path
                    .rsplit('/')
                    .next()
                    .filter(|name| !name.is_empty())
                    .map(str::to_string),
                _ => None,
            };
            let pack_id = RuntimePackId::RendererCustom(id);
            packs.insert(
                pack_id.clone(),
                RuntimePackSpec {
                    id: pack_id,
                    version: None,
                    files,
                    renderer: Some(RendererMetadata {
                        library,
                        ..RendererMetadata::default()
                    }),
                },
            );
        }

        Ok(Self { packs })
    }

    pub fn get(&self, id: RuntimePackId) -> Option<&RuntimePackSpec> {
        self.packs.get(&id)
    }

    pub fn ids(&self) -> impl Iterator<Item = RuntimePackId> + '_ {
        self.packs.keys().cloned()
    }

    pub fn len(&self) -> usize {
        self.packs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.packs.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlobIssue {
    SizeMismatch { expected: u64, actual: u64 },
    HashMismatch { expected: String, actual: String },
    NotReadOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlobState {
    Valid { size: u64 },
    Missing,
    Corrupted(BlobIssue),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackVerification {
    pub pack: RuntimePackId,
    pub valid: bool,
    pub files: Vec<(String, BlobState)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackInstallReport {
    pub pack: RuntimePackId,
    pub downloaded: usize,
    pub reused: usize,
    pub repaired_permissions: usize,
    pub bytes_downloaded: u64,
}

/// Content-addressed read-only blob store rooted at `<root>/blobs/<sha256>`.
#[derive(Debug, Clone)]
pub struct CasStore {
    root: PathBuf,
}

impl CasStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn runtime_root(&self) -> &Path {
        &self.root
    }

    pub fn blobs_dir(&self) -> PathBuf {
        self.root.join("blobs")
    }

    pub fn extracted_dir(&self) -> PathBuf {
        self.root.join("extracted")
    }

    pub fn extracted_pack_dir(&self, pack: RuntimePackId) -> PathBuf {
        self.extracted_dir().join(pack.key())
    }

    pub fn blob_path(&self, sha256: &str) -> Result<PathBuf, RuntimeError> {
        let normalized = normalize_sha256(sha256)?;
        Ok(self.blobs_dir().join(normalized))
    }

    /// Verifies a blob's size, SHA-256 content hash and read-only permission.
    pub fn verify_blob(
        &self,
        sha256: &str,
        expected_size: Option<u64>,
    ) -> Result<BlobState, RuntimeError> {
        let normalized = normalize_sha256(sha256)?;
        let path = self.blobs_dir().join(&normalized);
        let meta = match fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(BlobState::Missing),
            Err(err) => return Err(err.into()),
        };
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Ok(BlobState::Corrupted(BlobIssue::HashMismatch {
                expected: normalized,
                actual: "not a regular file".to_string(),
            }));
        }
        let actual_size = meta.len();
        if let Some(expected) = expected_size {
            if actual_size != expected {
                self.invalidate_verify_cache(&normalized);
                return Ok(BlobState::Corrupted(BlobIssue::SizeMismatch {
                    expected,
                    actual: actual_size,
                }));
            }
        }
        // Warm-launch fast path: read-only blobs are immutable in normal
        // operation, so a matching (size, mtime) cache entry lets us skip
        // re-hashing tens of megabytes on every launch. Any modification
        // updates mtime and falls through to a full SHA-256 verification.
        if is_readonly(&meta) && self.verify_cache_matches(&normalized, actual_size, &meta) {
            return Ok(BlobState::Valid { size: actual_size });
        }
        let actual_hash = sha256_file_hex(&path)?;
        if !actual_hash.eq_ignore_ascii_case(&normalized) {
            self.invalidate_verify_cache(&normalized);
            return Ok(BlobState::Corrupted(BlobIssue::HashMismatch {
                expected: normalized,
                actual: actual_hash,
            }));
        }
        if !is_readonly(&meta) {
            return Ok(BlobState::Corrupted(BlobIssue::NotReadOnly));
        }
        self.record_verify_cache(&normalized, actual_size, &meta);
        Ok(BlobState::Valid { size: actual_size })
    }

    fn verify_cache_path(&self, sha256: &str) -> PathBuf {
        self.root.join("verify-cache").join(sha256)
    }

    fn verify_cache_matches(&self, sha256: &str, size: u64, meta: &fs::Metadata) -> bool {
        let Some(stamp) = blob_mtime_stamp(size, meta) else {
            return false;
        };
        fs::read_to_string(self.verify_cache_path(sha256))
            .ok()
            .is_some_and(|cached| cached.trim() == stamp)
    }

    fn record_verify_cache(&self, sha256: &str, size: u64, meta: &fs::Metadata) {
        let Some(stamp) = blob_mtime_stamp(size, meta) else {
            return;
        };
        let path = self.verify_cache_path(sha256);
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        // Home-screen verification and a foreground pack request can overlap.
        use std::io::Write;
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let temp = path.with_extension(format!(
            "{}.{}.tmp",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let Ok(mut out) = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
        else {
            return;
        };
        let result = out.write_all(stamp.as_bytes());
        drop(out);
        if result.and_then(|_| fs::rename(&temp, &path)).is_err() {
            let _ = fs::remove_file(&temp);
        }
    }

    fn invalidate_verify_cache(&self, sha256: &str) {
        let _ = fs::remove_file(self.verify_cache_path(sha256));
    }

    pub fn verify_pack(&self, spec: &RuntimePackSpec) -> Result<PackVerification, RuntimeError> {
        let mut valid = true;
        let mut files = Vec::with_capacity(spec.files.len());
        for file in &spec.files {
            let state = self.verify_blob(&file.sha256, Some(file.size))?;
            if !matches!(state, BlobState::Valid { .. }) {
                valid = false;
            }
            files.push((file.path.clone(), state));
        }
        Ok(PackVerification {
            pack: spec.id.clone(),
            valid,
            files,
        })
    }

    /// Ensures every file of `pack` is present and valid, downloading only
    /// missing/corrupted blobs. Unused packs are never touched.
    pub async fn ensure_pack(
        &self,
        catalog: &RuntimePackCatalog,
        pack: RuntimePackId,
        downloader: &Downloader,
    ) -> Result<PackInstallReport, RuntimeError> {
        let spec = catalog
            .get(pack.clone())
            .ok_or_else(|| RuntimeError::PackNotInCatalog(pack.clone()))?;
        fs::create_dir_all(self.blobs_dir())?;
        let mut report = PackInstallReport {
            pack,
            downloaded: 0,
            reused: 0,
            repaired_permissions: 0,
            bytes_downloaded: 0,
        };
        for file in &spec.files {
            let normalized = normalize_sha256(&file.sha256)?;
            let path = self.blobs_dir().join(&normalized);
            match self.verify_blob(&file.sha256, Some(file.size))? {
                BlobState::Valid { .. } => {
                    report.reused += 1;
                }
                BlobState::Corrupted(BlobIssue::NotReadOnly) => {
                    set_readonly_0444(&path)?;
                    report.repaired_permissions += 1;
                }
                BlobState::Corrupted(_) | BlobState::Missing if file.urls.is_empty() => {
                    return Err(RuntimeError::OfflineFileUnavailable(file.path.clone()));
                }
                BlobState::Corrupted(_) | BlobState::Missing => {
                    remove_file_force(&path).await?;
                    let request = DownloadRequest::new(path, file.urls.clone())
                        .with_sha256(normalized)
                        .with_expected_size(file.size);
                    downloader.download(request).await?;
                    report.downloaded += 1;
                    report.bytes_downloaded += file.size;
                }
            }
        }
        Ok(report)
    }

    /// Batch variant of [`ensure_pack`] + [`extract_pack`]: verifies each unique
    /// blob once, downloads missing/corrupted blobs concurrently through
    /// `download_many`, then extracts each requested pack. Per-pack failures are
    /// returned in place so callers can still use the packs that succeeded.
    pub async fn ensure_and_extract_packs_batch(
        &self,
        catalog: &RuntimePackCatalog,
        packs: &[RuntimePackId],
        downloader: &Downloader,
        options: &ExtractOptions,
    ) -> Vec<Result<(PackInstallReport, PathBuf), String>> {
        enum BlobOutcome {
            Pending,
            Reused,
            Repaired,
            Downloaded,
            Failed(String),
        }

        let specs: Vec<Option<&RuntimePackSpec>> =
            packs.iter().map(|pack| catalog.get(pack.clone())).collect();
        if !packs.is_empty() && specs.iter().any(Option::is_some) {
            if let Err(err) = fs::create_dir_all(self.blobs_dir()) {
                return packs.iter().map(|_| Err(err.to_string())).collect();
            }
        }

        let mut blob_states: BTreeMap<String, BlobOutcome> = BTreeMap::new();
        let mut downloads: Vec<(String, DownloadRequest)> = Vec::new();
        for spec in specs.iter().flatten() {
            for file in &spec.files {
                let normalized = match normalize_sha256(&file.sha256) {
                    Ok(normalized) => normalized,
                    Err(err) => {
                        blob_states
                            .entry(file.sha256.clone())
                            .or_insert_with(|| BlobOutcome::Failed(err.to_string()));
                        continue;
                    }
                };
                if blob_states.contains_key(&normalized) {
                    continue;
                }
                let path = self.blobs_dir().join(&normalized);
                let outcome = match self.verify_blob(&file.sha256, Some(file.size)) {
                    Ok(BlobState::Valid { .. }) => BlobOutcome::Reused,
                    Ok(BlobState::Corrupted(BlobIssue::NotReadOnly)) => {
                        match set_readonly_0444(&path) {
                            Ok(()) => BlobOutcome::Repaired,
                            Err(err) => BlobOutcome::Failed(err.to_string()),
                        }
                    }
                    Ok(BlobState::Corrupted(_) | BlobState::Missing) if file.urls.is_empty() => {
                        BlobOutcome::Failed(
                            RuntimeError::OfflineFileUnavailable(file.path.clone()).to_string(),
                        )
                    }
                    Ok(BlobState::Corrupted(_) | BlobState::Missing) => {
                        if let Err(err) = remove_file_force(&path).await {
                            BlobOutcome::Failed(err.to_string())
                        } else {
                            let request = DownloadRequest::new(path, file.urls.clone())
                                .with_sha256(normalized.clone())
                                .with_expected_size(file.size);
                            downloads.push((normalized.clone(), request));
                            BlobOutcome::Pending
                        }
                    }
                    Err(err) => BlobOutcome::Failed(err.to_string()),
                };
                blob_states.insert(normalized, outcome);
            }
        }

        if !downloads.is_empty() {
            let keys: Vec<String> = downloads.iter().map(|(key, _)| key.clone()).collect();
            let requests: Vec<DownloadRequest> =
                downloads.into_iter().map(|(_, request)| request).collect();
            let results = downloader.download_many(requests).await;
            for (key, result) in keys.into_iter().zip(results) {
                match result {
                    Ok(_) => {
                        let path = self.blobs_dir().join(&key);
                        if let Ok(meta) = fs::metadata(&path) {
                            if is_readonly(&meta) {
                                self.record_verify_cache(&key, meta.len(), &meta);
                            }
                        }
                        blob_states.insert(key, BlobOutcome::Downloaded);
                    }
                    Err(err) => {
                        blob_states.insert(key, BlobOutcome::Failed(err.to_string()));
                    }
                }
            }
        }

        let mut results = Vec::with_capacity(packs.len());
        for (index, pack) in packs.iter().cloned().enumerate() {
            let Some(spec) = specs[index] else {
                results.push(Err(format!("runtime pack not in catalog: {}", pack.key())));
                continue;
            };
            let mut report = PackInstallReport {
                pack,
                downloaded: 0,
                reused: 0,
                repaired_permissions: 0,
                bytes_downloaded: 0,
            };
            let mut failure: Option<String> = None;
            for file in &spec.files {
                let lookup_key =
                    normalize_sha256(&file.sha256).unwrap_or_else(|_| file.sha256.clone());
                match blob_states.get(&lookup_key) {
                    Some(BlobOutcome::Reused) => report.reused += 1,
                    Some(BlobOutcome::Repaired) => report.repaired_permissions += 1,
                    Some(BlobOutcome::Downloaded) => {
                        report.downloaded += 1;
                        report.bytes_downloaded += file.size;
                    }
                    Some(BlobOutcome::Failed(message)) => {
                        failure.get_or_insert_with(|| message.clone());
                    }
                    Some(BlobOutcome::Pending) | None => {
                        failure.get_or_insert_with(|| "blob was not prepared".to_string());
                    }
                }
            }
            if let Some(message) = failure {
                results.push(Err(message));
                continue;
            }
            match self.extract_pack(spec, options) {
                Ok(extracted_dir) => results.push(Ok((report, extracted_dir))),
                Err(err) => results.push(Err(err.to_string())),
            }
        }
        results
    }

    /// Unpacks a verified CAS pack into `<runtime_root>/extracted/<pack-key>/`,
    /// sniffing `.tar.xz` and `.zip` magic bytes and caching via a stamp file.
    pub fn extract_pack(
        &self,
        spec: &RuntimePackSpec,
        options: &ExtractOptions,
    ) -> Result<PathBuf, RuntimeError> {
        let dest = self.extracted_pack_dir(spec.id.clone());
        let stamp_path = dest.join(".opencore-pack-stamp");
        let expected_stamp = pack_stamp(spec);
        if dest.is_dir()
            && fs::read_to_string(&stamp_path).ok().as_deref() == Some(&expected_stamp)
            && extracted_files_intact(&dest)
        {
            return Ok(dest);
        }

        fs::create_dir_all(self.extracted_dir())?;
        let staging =
            self.extracted_dir()
                .join(format!(".{}.staging-{}", spec.id.key(), std::process::id()));
        if staging.exists() {
            remove_tree_force(&staging)?;
        }
        fs::create_dir_all(&staging)?;

        // JRE packs contain large single XZ blocks. Stream them into the
        // staging directory and keep ZIP and download parallelism independent.
        let jre_options = options.clone().with_safe_symlinks(true).with_threads(1);
        let result = (|| -> Result<(), RuntimeError> {
            for file in &spec.files {
                let blob = self.blob_path(&file.sha256)?;
                match detect_blob_format(&blob, &file.path)? {
                    BlobFormat::TarXz => {
                        extract_tar_xz(&blob, &staging, &jre_options)?;
                    }
                    BlobFormat::Zip => {
                        extract_zip(&blob, &staging, options)?;
                    }
                    BlobFormat::RawFile => {
                        let logical = Path::new(&file.path);
                        let name = logical.file_name().ok_or_else(|| {
                            RuntimeError::InvalidManifest(format!(
                                "missing filename in pack file {}",
                                file.path
                            ))
                        })?;
                        let out_path = if spec.id == RuntimePackId::Jna {
                            let version_dir = logical
                                .parent()
                                .and_then(|parent| parent.file_name())
                                .and_then(|name| name.to_str())
                                .filter(|name| !name.is_empty() && *name != "jna");
                            if let Some(version) = version_dir {
                                let dir = staging.join(version);
                                fs::create_dir_all(&dir)?;
                                dir.join(name)
                            } else {
                                staging.join(name)
                            }
                        } else {
                            staging.join(name)
                        };
                        fs::copy(&blob, &out_path)?;
                        set_runtime_file_mode(&out_path)?;
                    }
                }
            }
            if let Some(renderer) = &spec.renderer {
                let metadata_path = staging.join("renderer-metadata.json");
                fs::write(&metadata_path, serde_json::to_vec_pretty(renderer)?)?;
                set_runtime_file_mode(&metadata_path)?;
            }
            let mut files = BTreeMap::new();
            index_files(&staging, Path::new(""), &mut files)?;
            fs::write(staging.join(FILE_INDEX), serde_json::to_vec(&files)?)?;
            fs::write(staging.join(".opencore-pack-stamp"), &expected_stamp)?;
            Ok(())
        })();

        if let Err(err) = result {
            let _ = remove_tree_force(&staging);
            return Err(err);
        }
        if dest.exists() {
            remove_tree_force(&dest)?;
        }
        fs::rename(&staging, &dest)?;
        Ok(dest)
    }

    /// Ensures CAS blobs are downloaded/verified and extracts the pack into
    /// `<runtime_root>/extracted/<pack-key>/`.
    pub async fn ensure_and_extract_pack(
        &self,
        catalog: &RuntimePackCatalog,
        pack: RuntimePackId,
        downloader: &Downloader,
        options: &ExtractOptions,
    ) -> Result<(PackInstallReport, PathBuf), RuntimeError> {
        let report = self.ensure_pack(catalog, pack.clone(), downloader).await?;
        let spec = catalog
            .get(pack.clone())
            .ok_or_else(|| RuntimeError::PackNotInCatalog(pack.clone()))?;
        let extracted = self.extract_pack(spec, options)?;
        Ok((report, extracted))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlobFormat {
    TarXz,
    Zip,
    RawFile,
}

fn detect_blob_format(blob: &Path, logical_path: &str) -> Result<BlobFormat, RuntimeError> {
    let mut header = [0u8; 6];
    let mut file = File::open(blob)?;
    let read = file.read(&mut header)?;
    if read >= 6 && header == [0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00] {
        return Ok(BlobFormat::TarXz);
    }
    if read >= 4 && header[..4] == [0x50, 0x4B, 0x03, 0x04] {
        return Ok(BlobFormat::Zip);
    }
    let lower = logical_path.to_ascii_lowercase();
    if lower.ends_with(".tar.xz") || lower.ends_with(".txz") {
        return Ok(BlobFormat::TarXz);
    }
    if lower.ends_with(".zip") {
        return Ok(BlobFormat::Zip);
    }
    Ok(BlobFormat::RawFile)
}

const FILE_INDEX: &str = ".opencore-files.json";

// Index the expanded files, not the archives. Do not follow directory links
// while walking a JRE, and avoid hashing hundreds of files on a warm launch.
fn index_files(root: &Path, relative: &Path, files: &mut BTreeMap<PathBuf, u64>) -> io::Result<()> {
    for entry in fs::read_dir(root.join(relative))? {
        let entry = entry?;
        let path = relative.join(entry.file_name());
        let meta = entry.metadata()?;
        if meta.is_dir() {
            index_files(root, &path, files)?;
        } else {
            files.insert(path, meta.len());
        }
    }
    Ok(())
}

fn extracted_files_intact(root: &Path) -> bool {
    let Ok(bytes) = fs::read(root.join(FILE_INDEX)) else {
        return false;
    };
    let Ok(files) = serde_json::from_slice::<BTreeMap<PathBuf, u64>>(&bytes) else {
        return false;
    };
    !files.is_empty()
        && files.into_iter().all(|(path, size)| {
            path.components()
                .all(|component| matches!(component, std::path::Component::Normal(_)))
                && fs::symlink_metadata(root.join(path))
                    .is_ok_and(|m| !m.is_dir() && m.len() == size)
        })
}

fn pack_stamp(spec: &RuntimePackSpec) -> String {
    let mut lines: Vec<String> = spec
        .files
        .iter()
        .map(|file| format!("{}={}", file.path, file.sha256))
        .collect();
    if let Some(renderer) = &spec.renderer {
        lines.push(format!(
            "renderer={}",
            serde_json::to_string(renderer).unwrap_or_default()
        ));
    }
    lines.sort();
    lines.join("\n")
}

fn resolve_manifest_url(url: &str, base_url: Option<&str>) -> Option<String> {
    if url.starts_with("https://") || url.starts_with("http://") {
        return Some(url.to_string());
    }
    let base = base_url?;
    if !(base.starts_with("https://") || base.starts_with("http://")) {
        return None;
    }
    let trimmed_base = base.trim_end_matches('/');
    let trimmed_rel = url.trim_start_matches('/');
    if trimmed_rel.is_empty() {
        return None;
    }
    Some(format!("{trimmed_base}/{trimmed_rel}"))
}

fn validate_renderer_metadata(
    metadata: &RendererMetadata,
    pack_key: &str,
) -> Result<(), RuntimeError> {
    if let Some(library) = &metadata.library {
        if library.is_empty()
            || library.contains('/')
            || library.contains('\\')
            || library == "."
            || library == ".."
        {
            return Err(RuntimeError::InvalidManifest(format!(
                "invalid renderer library name for {pack_key}: {library}"
            )));
        }
    }
    if metadata.env.keys().any(|key| key.trim().is_empty()) {
        return Err(RuntimeError::InvalidManifest(format!(
            "empty environment variable name for {pack_key}"
        )));
    }
    if metadata.abis.iter().any(|abi| abi.trim().is_empty()) {
        return Err(RuntimeError::InvalidManifest(format!(
            "empty ABI entry for {pack_key}"
        )));
    }
    Ok(())
}

fn flat_entry_to_pack_file(
    key: &str,
    entry: &FlatRuntimeManifestEntry,
    base_url: Option<&str>,
) -> Result<RuntimePackFile, RuntimeError> {
    let sha256 = normalize_sha256(&entry.sha256)?;
    if validate_entry_path(key)
        .map_err(|err| RuntimeError::InvalidManifest(format!("unsafe key {key}: {err}")))?
        .is_none()
    {
        return Err(RuntimeError::InvalidManifest(format!(
            "empty manifest key: {key}"
        )));
    }
    let urls = if base_url.is_none() && entry.path == format!("blobs/{sha256}") {
        Vec::new()
    } else {
        vec![resolve_manifest_url(&entry.path, base_url).ok_or_else(|| {
            RuntimeError::InvalidManifest(format!(
                "cannot resolve flat manifest entry {key} -> {} without base URL",
                entry.path
            ))
        })?]
    };
    Ok(RuntimePackFile {
        path: key.to_string(),
        sha256,
        size: entry.size,
        urls,
    })
}

fn remove_tree_force(path: &Path) -> io::Result<()> {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Ok(());
    };
    if meta.file_type().is_symlink() || !meta.is_dir() {
        make_path_writable(path);
        return fs::remove_file(path);
    }
    make_path_writable(path);
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        remove_tree_force(&entry.path())?;
    }
    fs::remove_dir(path)
}

#[cfg(unix)]
fn make_path_writable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = fs::symlink_metadata(path) {
        if !meta.file_type().is_symlink() {
            let mode = meta.permissions().mode();
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode | 0o200));
        }
    }
}

#[cfg(not(unix))]
fn make_path_writable(path: &Path) {
    if let Ok(meta) = fs::symlink_metadata(path) {
        if !meta.file_type().is_symlink() {
            let mut perms = meta.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            let _ = fs::set_permissions(path, perms);
        }
    }
}

#[cfg(unix)]
fn set_runtime_file_mode(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn set_runtime_file_mode(path: &Path) -> io::Result<()> {
    make_path_writable(path);
    Ok(())
}

fn normalize_sha256(value: &str) -> Result<String, RuntimeError> {
    let normalized = value.trim().to_ascii_lowercase();
    if normalized.len() != 64 || !normalized.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(RuntimeError::InvalidSha256(value.to_string()));
    }
    Ok(normalized)
}

fn blob_mtime_stamp(size: u64, meta: &fs::Metadata) -> Option<String> {
    let modified = meta.modified().ok()?;
    let since_epoch = modified.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(format!(
        "{size} {} {}",
        since_epoch.as_secs(),
        since_epoch.subsec_nanos()
    ))
}

fn sha256_file_hex(path: &Path) -> Result<String, RuntimeError> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    Ok(out)
}

#[cfg(unix)]
fn is_readonly(meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o222 == 0
}

#[cfg(not(unix))]
fn is_readonly(meta: &fs::Metadata) -> bool {
    meta.permissions().readonly()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TestDir {
        root: PathBuf,
    }

    impl TestDir {
        fn new() -> Self {
            let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
            let root = std::env::temp_dir()
                .join(format!("opencore-runtime-test-{}-{id}", std::process::id()));
            fs::create_dir_all(&root).unwrap();
            Self { root }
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
        if meta.is_dir() {
            if let Ok(entries) = fs::read_dir(path) {
                for entry in entries.flatten() {
                    make_tree_writable(&entry.path());
                }
            }
        } else if !meta.is_dir() {
            make_writable(path);
        }
    }

    #[cfg(unix)]
    fn make_writable(path: &Path) {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o644));
    }

    #[cfg(not(unix))]
    #[allow(clippy::permissions_set_readonly_false)]
    fn make_writable(path: &Path) {
        if let Ok(meta) = fs::metadata(path) {
            let mut permissions = meta.permissions();
            permissions.set_readonly(false);
            let _ = fs::set_permissions(path, permissions);
        }
    }

    fn sha256_hex(data: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(data);
        let digest = hasher.finalize();
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::with_capacity(64);
        for byte in digest {
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0f) as usize] as char);
        }
        out
    }

    fn manifest_json() -> String {
        let mut packs = Vec::new();
        for id in RuntimePackId::ALL {
            packs.push(format!(
                r#"{{"id":"{}","version":"1.0","files":[{{"path":"file.bin","sha256":"{}","size":1,"urls":["https://mirror.example.com/opencore/{}/file.bin"]}}]}}"#,
                id.key(),
                "a".repeat(64),
                id.key()
            ));
        }
        format!(r#"{{"packs":[{}]}}"#, packs.join(","))
    }

    #[test]
    fn catalog_parses_all_supported_pack_ids_and_rejects_bad_manifests() {
        let catalog = RuntimePackCatalog::parse(&manifest_json()).unwrap();
        assert_eq!(catalog.len(), RuntimePackId::ALL.len());
        for id in RuntimePackId::ALL.iter().cloned() {
            let key = id.key();
            assert_eq!(catalog.get(id.clone()).unwrap().id, id);
            assert_eq!(RuntimePackId::parse_key(&key), Some(id));
        }
        assert!(RuntimePackCatalog::parse(r#"{"packs":[{"id":"jre-8","files":[]}]}"#).is_err());
        assert!(RuntimePackCatalog::parse(
            r#"{"packs":[{"id":"jre-21","files":[{"path":"a","sha256":"xyz","size":1,"urls":["https://x/a"]}]}]}"#
        )
        .is_err());
        assert!(RuntimePackCatalog::parse(
            r#"{"packs":[{"id":"jre-21","files":[{"path":"../a","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","size":1,"urls":["https://x/a"]}]}]}"#
        )
        .is_err());
        assert!(RuntimePackCatalog::parse(
            r#"{"packs":[{"id":"jre-21","files":[{"path":"a","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","size":1,"urls":[]}]}]}"#
        )
        .is_err());
    }

    #[tokio::test]
    async fn offline_flat_manifest_uses_only_exact_local_blobs() {
        let dir = TestDir::new();
        let store = CasStore::new(dir.root.join("runtime"));
        let data = b"local sound library";
        let hash = sha256_hex(data);
        let flat = serde_json::json!({
            "game/libopenal.so": {"path": format!("blobs/{hash}"), "size": data.len(), "sha256": hash},
        }).to_string();
        for invalid in [
            "blobs/elsewhere",
            "../blobs/file",
            "/tmp/local",
            "file:///tmp/local",
        ] {
            let bad = flat.replace(&format!("blobs/{hash}"), invalid);
            assert!(RuntimePackCatalog::parse(&bad).is_err());
        }
        let catalog = RuntimePackCatalog::parse(&flat).unwrap();
        let pack = RuntimePackId::Openal;
        assert!(catalog.get(pack.clone()).unwrap().files[0].urls.is_empty());
        let downloader = Downloader::with_default_config().unwrap();
        let err = store
            .ensure_pack(&catalog, pack.clone(), &downloader)
            .await
            .unwrap_err();
        assert!(matches!(err, RuntimeError::OfflineFileUnavailable(_)));
        let path = store.blob_path(&hash).unwrap();
        fs::write(&path, b"bad").unwrap();
        let results = store
            .ensure_and_extract_packs_batch(
                &catalog,
                std::slice::from_ref(&pack),
                &downloader,
                &ExtractOptions::default(),
            )
            .await;
        assert!(results[0]
            .as_ref()
            .unwrap_err()
            .contains("offline runtime file"));
        assert_eq!(fs::read(&path).unwrap(), b"bad");
        fs::write(&path, data).unwrap();
        set_readonly_0444(&path).unwrap();
        let results = store
            .ensure_and_extract_packs_batch(
                &catalog,
                &[pack],
                &downloader,
                &ExtractOptions::default(),
            )
            .await;
        let (report, output) = results[0].as_ref().unwrap();
        assert_eq!(report.downloaded, 0);
        assert_eq!(report.reused, 1);
        assert_eq!(fs::read(output.join("libopenal.so")).unwrap(), data);
    }

    #[test]
    fn flat_manifest_uses_target_arch_jre_bin_part() {
        let bin_key = if cfg!(target_arch = "x86_64") {
            "java/jre21/bin-x86_64.tar.xz"
        } else {
            "java/jre21/bin-arm64.tar.xz"
        };
        let hash = "a".repeat(64);
        let flat = format!(
            r#"{{
              "java/jre21/universal.tar.xz": {{"path":"blobs/{hash}","size":1,"sha256":"{hash}"}},
              "{bin_key}": {{"path":"blobs/{hash}","size":1,"sha256":"{hash}"}}
            }}"#
        );
        let catalog =
            RuntimePackCatalog::parse_with_base(&flat, Some("https://mirror.example.com")).unwrap();
        let spec = catalog.get(RuntimePackId::Jre21).unwrap();
        assert_eq!(spec.files.len(), 2);
        assert!(spec.files.iter().any(|file| file.path == bin_key));
        assert_eq!(
            spec.files[0].urls[0],
            format!("https://mirror.example.com/blobs/{hash}")
        );
    }

    #[test]
    fn catalog_parses_custom_renderer_metadata_and_flat_renderer_keys() {
        let custom_json = format!(
            r#"{{"packs":[{{"id":"renderer-mygles","version":"1.2.3","renderer":{{"library":"libmygles.so","env":{{"MYGLES_MODE":"fast"}},"abis":["arm64-v8a"],"minApi":31,"minLwjgl":"3.3","maxLwjgl":"3.4"}},"files":[{{"path":"libmygles.so","sha256":"{}","size":1,"urls":["https://mirror.example.com/libmygles.so"]}}]}}]}}"#,
            "a".repeat(64)
        );
        let catalog = RuntimePackCatalog::parse(&custom_json).unwrap();
        let id = RuntimePackId::parse_key("renderer-mygles").unwrap();
        assert_eq!(id, RuntimePackId::RendererCustom("mygles".to_string()));
        let spec = catalog.get(id).unwrap();
        let metadata = spec.renderer.as_ref().unwrap();
        assert_eq!(metadata.library.as_deref(), Some("libmygles.so"));
        assert_eq!(
            metadata.env.get("MYGLES_MODE").map(String::as_str),
            Some("fast")
        );
        assert_eq!(metadata.min_api, Some(31));
        assert_eq!(metadata.max_lwjgl.as_deref(), Some("3.4"));

        assert!(RuntimePackId::parse_key("renderer-../escape").is_none());
        assert!(RuntimePackCatalog::parse(
            r#"{"packs":[{"id":"renderer-ok","renderer":{"library":"../lib.so"},"files":[]}]}"#
        )
        .is_err());

        let flat = format!(
            r#"{{"renderer/mygles/libmygles.so":{{"path":"https://mirror.example.com/blob/libmygles.so","size":1,"sha256":"{}"}}}}"#,
            "a".repeat(64)
        );
        let flat_catalog = RuntimePackCatalog::parse(&flat).unwrap();
        let flat_spec = flat_catalog
            .get(RuntimePackId::RendererCustom("mygles".to_string()))
            .unwrap();
        assert_eq!(flat_spec.files[0].path, "libmygles.so");
        assert_eq!(
            flat_spec.renderer.as_ref().unwrap().library.as_deref(),
            Some("libmygles.so")
        );
    }

    #[test]
    fn flat_manifest_registers_all_jna_versions_and_extracts_by_version() {
        let hash = "a".repeat(64);
        let flat = format!(
            r#"{{
              "jna/5.14.0/libjnidispatch.so": {{"path":"blobs/{hash}","size":1,"sha256":"{hash}"}},
              "jna/5.13.0/libjnidispatch.so": {{"path":"blobs/{hash}","size":1,"sha256":"{hash}"}}
            }}"#
        );
        let catalog =
            RuntimePackCatalog::parse_with_base(&flat, Some("https://mirror.example.com")).unwrap();
        let spec = catalog.get(RuntimePackId::Jna).unwrap();
        assert_eq!(spec.files.len(), 2);
        assert_eq!(spec.files[0].path, "jna/5.13.0/libjnidispatch.so");
        assert_eq!(spec.files[1].path, "jna/5.14.0/libjnidispatch.so");

        let dir = TestDir::new();
        let store = CasStore::new(dir.root.join("runtime"));
        let payload = b"libjnidispatch";
        let real_hash = sha256_hex(payload);
        let spec = RuntimePackSpec {
            id: RuntimePackId::Jna,
            version: None,
            renderer: None,
            files: vec![
                RuntimePackFile {
                    path: "jna/5.13.0/libjnidispatch.so".to_string(),
                    sha256: real_hash.clone(),
                    size: payload.len() as u64,
                    urls: vec!["https://example.invalid/a".to_string()],
                },
                RuntimePackFile {
                    path: "jna/5.14.0/libjnidispatch.so".to_string(),
                    sha256: real_hash.clone(),
                    size: payload.len() as u64,
                    urls: vec!["https://example.invalid/b".to_string()],
                },
            ],
        };
        fs::create_dir_all(store.blobs_dir()).unwrap();
        fs::write(store.blob_path(&real_hash).unwrap(), payload).unwrap();
        let extracted = store
            .extract_pack(&spec, &ExtractOptions::default())
            .unwrap();
        assert_eq!(
            fs::read(extracted.join("5.13.0/libjnidispatch.so")).unwrap(),
            payload
        );
        assert_eq!(
            fs::read(extracted.join("5.14.0/libjnidispatch.so")).unwrap(),
            payload
        );
    }

    #[test]
    fn cas_verifies_corruption_and_fixes_readonly_permissions() {
        let dir = TestDir::new();
        let store = CasStore::new(dir.root.join("runtime"));
        let payload = b"runtime blob payload";
        let hash = sha256_hex(payload);
        assert_eq!(
            store.blob_path(&hash).unwrap(),
            dir.root.join("runtime/blobs").join(&hash)
        );
        assert!(store.blob_path("not-a-sha").is_err());

        let spec = RuntimePackSpec {
            id: RuntimePackId::Jre21,
            version: Some("21.0.1".to_string()),
            renderer: None,
            files: vec![RuntimePackFile {
                path: "lib/server/libjvm.so".to_string(),
                sha256: hash.clone(),
                size: payload.len() as u64,
                urls: vec!["https://example.invalid/libjvm.so".to_string()],
            }],
        };
        assert_eq!(
            store
                .verify_blob(&hash, Some(payload.len() as u64))
                .unwrap(),
            BlobState::Missing
        );
        fs::create_dir_all(store.blobs_dir()).unwrap();
        let blob = store.blob_path(&hash).unwrap();
        fs::write(&blob, payload).unwrap();
        // Writable blob is flagged as corrupted so Android DCL won't reject it.
        assert_eq!(
            store
                .verify_blob(&hash, Some(payload.len() as u64))
                .unwrap(),
            BlobState::Corrupted(BlobIssue::NotReadOnly)
        );
        set_readonly_0444(&blob).unwrap();
        assert_eq!(
            store
                .verify_blob(&hash, Some(payload.len() as u64))
                .unwrap(),
            BlobState::Valid {
                size: payload.len() as u64
            }
        );
        assert!(store.verify_pack(&spec).unwrap().valid);
        assert!(store
            .runtime_root()
            .join("verify-cache")
            .join(&hash)
            .is_file());

        // Tampered content of the same length is a hash mismatch.
        make_writable(&blob);
        fs::write(&blob, vec![b'X'; payload.len()]).unwrap();
        set_readonly_0444(&blob).unwrap();
        match store
            .verify_blob(&hash, Some(payload.len() as u64))
            .unwrap()
        {
            BlobState::Corrupted(BlobIssue::HashMismatch { expected, actual }) => {
                assert_eq!(expected, hash);
                assert_ne!(actual, hash);
            }
            other => panic!("unexpected state: {other:?}"),
        }
        assert!(!store
            .runtime_root()
            .join("verify-cache")
            .join(&hash)
            .is_file());
    }

    #[tokio::test]
    async fn ensure_pack_repairs_missing_corrupted_and_never_touches_unused() {
        let dir = TestDir::new();
        let jre_good = b"already cached jre blob".to_vec();
        let jre_missing = b"downloaded jre blob".to_vec();
        let lwjgl_payload = b"lwjgl native library".to_vec();
        let jre_good_hash = sha256_hex(&jre_good);
        let jre_missing_hash = sha256_hex(&jre_missing);
        let lwjgl_hash = sha256_hex(&lwjgl_payload);

        let server = MockServer::start(vec![
            ("/jre-missing".to_string(), jre_missing.clone()),
            ("/lwjgl".to_string(), lwjgl_payload.clone()),
        ])
        .await;
        let catalog = RuntimePackCatalog::parse(&format!(
            r#"{{"packs":[
              {{"id":"jre-21","files":[
                {{"path":"lib/libjvm.so","sha256":"{jre_good_hash}","size":{},"urls":["{base}/jre-good"]}},
                {{"path":"lib/libjava.so","sha256":"{jre_missing_hash}","size":{},"urls":["{base}/jre-missing"]}}
              ]}},
              {{"id":"lwjgl-3.3","files":[
                {{"path":"liblwjgl.so","sha256":"{lwjgl_hash}","size":{},"urls":["{base}/lwjgl"]}}
              ]}}
            ]}}"#,
            jre_good.len(),
            jre_missing.len(),
            lwjgl_payload.len(),
            base = server.base_url()
        ))
        .unwrap();
        let store = CasStore::new(dir.root.join("runtime"));
        fs::create_dir_all(store.blobs_dir()).unwrap();
        let good_blob = store.blob_path(&jre_good_hash).unwrap();
        fs::write(&good_blob, &jre_good).unwrap();
        set_readonly_0444(&good_blob).unwrap();

        let downloader = Downloader::with_default_config().unwrap();
        let report = store
            .ensure_pack(&catalog, RuntimePackId::Jre21, &downloader)
            .await
            .unwrap();
        assert_eq!(report.reused, 1);
        assert_eq!(report.downloaded, 1);
        assert_eq!(report.bytes_downloaded, jre_missing.len() as u64);
        assert_eq!(server.requested_paths(), vec!["/jre-missing".to_string()]);
        assert_eq!(
            fs::read(store.blob_path(&jre_missing_hash).unwrap()).unwrap(),
            jre_missing
        );
        // Unused pack was never downloaded.
        assert_eq!(
            store.verify_blob(&lwjgl_hash, None).unwrap(),
            BlobState::Missing
        );

        // Corrupt the downloaded JRE blob; the next ensure re-downloads only it.
        let damaged_blob = store.blob_path(&jre_missing_hash).unwrap();
        make_writable(&damaged_blob);
        fs::write(&damaged_blob, vec![b'x'; jre_missing.len()]).unwrap();
        set_readonly_0444(&damaged_blob).unwrap();
        let verification = store
            .verify_pack(catalog.get(RuntimePackId::Jre21).unwrap())
            .unwrap();
        assert!(!verification.valid);
        let report = store
            .ensure_pack(&catalog, RuntimePackId::Jre21, &downloader)
            .await
            .unwrap();
        assert_eq!(report.reused, 1);
        assert_eq!(report.downloaded, 1);
        assert_eq!(
            server.requested_paths(),
            vec!["/jre-missing".to_string(), "/jre-missing".to_string()]
        );
        assert!(
            store
                .verify_pack(catalog.get(RuntimePackId::Jre21).unwrap())
                .unwrap()
                .valid
        );

        // A writable-but-valid blob is repaired by permissions without downloading.
        make_writable(&good_blob);
        let report = store
            .ensure_pack(&catalog, RuntimePackId::Jre21, &downloader)
            .await
            .unwrap();
        assert_eq!(report.repaired_permissions, 1);
        assert_eq!(report.downloaded, 0);
        assert_eq!(server.requested_paths().len(), 2);

        let report = store
            .ensure_pack(&catalog, RuntimePackId::Lwjgl33, &downloader)
            .await
            .unwrap();
        assert_eq!(report.downloaded, 1);
        assert_eq!(server.requested_paths().len(), 3);
    }

    #[tokio::test]
    async fn batch_ensure_downloads_shared_blobs_once_and_reports_per_pack() {
        let dir = TestDir::new();
        let shared = b"shared-native-lib".to_vec();
        let jre_payload = b"jre-only-payload".to_vec();
        let lwjgl_payload = b"lwjgl-only-payload".to_vec();
        let shared_hash = sha256_hex(&shared);
        let jre_hash = sha256_hex(&jre_payload);
        let lwjgl_hash = sha256_hex(&lwjgl_payload);
        let server = MockServer::start(vec![
            ("/shared".to_string(), shared.clone()),
            ("/jre".to_string(), jre_payload.clone()),
            ("/lwjgl".to_string(), lwjgl_payload.clone()),
        ])
        .await;
        let base = server.base_url();
        let catalog = RuntimePackCatalog::parse(&format!(
            r#"{{"packs":[
              {{"id":"jre-21","files":[
                {{"path":"lib/libjvm.so","sha256":"{jre_hash}","size":{},"urls":["{base}/jre"]}},
                {{"path":"lib/libshared.so","sha256":"{shared_hash}","size":{},"urls":["{base}/shared"]}}
              ]}},
              {{"id":"lwjgl-3.3","files":[
                {{"path":"liblwjgl.so","sha256":"{lwjgl_hash}","size":{},"urls":["{base}/lwjgl"]}},
                {{"path":"libshared.so","sha256":"{shared_hash}","size":{},"urls":["{base}/shared"]}}
              ]}}
            ]}}"#,
            jre_payload.len(),
            shared.len(),
            lwjgl_payload.len(),
            shared.len(),
        ))
        .unwrap();
        let store = CasStore::new(dir.root.join("runtime"));
        let downloader = Downloader::with_default_config().unwrap();

        let results = store
            .ensure_and_extract_packs_batch(
                &catalog,
                &[
                    RuntimePackId::Jre21,
                    RuntimePackId::Lwjgl33,
                    RuntimePackId::Sdl3,
                ],
                &downloader,
                &ExtractOptions::default(),
            )
            .await;
        assert_eq!(results.len(), 3);
        let (jre_report, jre_dir) = results[0].as_ref().unwrap();
        assert_eq!(jre_report.downloaded, 2);
        assert_eq!(jre_report.reused, 0);
        assert_eq!(&fs::read(jre_dir.join("libjvm.so")).unwrap(), &jre_payload);
        let (lwjgl_report, lwjgl_dir) = results[1].as_ref().unwrap();
        assert_eq!(lwjgl_report.downloaded, 2);
        assert_eq!(
            &fs::read(lwjgl_dir.join("liblwjgl.so")).unwrap(),
            &lwjgl_payload
        );
        assert!(results[2].is_err());
        assert_eq!(
            server
                .requested_paths()
                .iter()
                .filter(|path| path.as_str() == "/shared")
                .count(),
            1
        );
        for hash in [&shared_hash, &jre_hash, &lwjgl_hash] {
            assert!(store
                .runtime_root()
                .join("verify-cache")
                .join(hash)
                .is_file());
        }

        // A warm batch reuses every blob and extraction stamp offline.
        let again = store
            .ensure_and_extract_packs_batch(
                &catalog,
                &[RuntimePackId::Jre21, RuntimePackId::Lwjgl33],
                &downloader,
                &ExtractOptions::default(),
            )
            .await;
        assert_eq!(again[0].as_ref().unwrap().0.reused, 2);
        assert_eq!(again[1].as_ref().unwrap().0.reused, 2);
        assert_eq!(server.requested_paths().len(), 3);

        // Corrupting a shared blob re-downloads it only once for both packs.
        let shared_blob = store.blob_path(&shared_hash).unwrap();
        make_writable(&shared_blob);
        fs::write(&shared_blob, vec![b'X'; shared.len()]).unwrap();
        set_readonly_0444(&shared_blob).unwrap();
        let repaired = store
            .ensure_and_extract_packs_batch(
                &catalog,
                &[RuntimePackId::Jre21, RuntimePackId::Lwjgl33],
                &downloader,
                &ExtractOptions::default(),
            )
            .await;
        assert_eq!(repaired[0].as_ref().unwrap().0.downloaded, 1);
        assert_eq!(repaired[0].as_ref().unwrap().0.reused, 1);
        assert_eq!(repaired[1].as_ref().unwrap().0.downloaded, 1);
        assert_eq!(&fs::read(&shared_blob).unwrap(), &shared);
        assert_eq!(
            server
                .requested_paths()
                .iter()
                .filter(|path| path.as_str() == "/shared")
                .count(),
            2
        );
    }

    #[tokio::test]
    async fn ensure_pack_missing_from_catalog_errors() {
        let dir = TestDir::new();
        let store = CasStore::new(dir.root.join("runtime"));
        let catalog = RuntimePackCatalog::default();
        let downloader = Downloader::with_default_config().unwrap();
        let err = store
            .ensure_pack(&catalog, RuntimePackId::Sdl3, &downloader)
            .await
            .unwrap_err();
        assert!(matches!(
            err,
            RuntimeError::PackNotInCatalog(RuntimePackId::Sdl3)
        ));
    }

    struct MockServer {
        addr: std::net::SocketAddr,
        requested: Arc<Mutex<Vec<String>>>,
        task: tokio::task::JoinHandle<()>,
    }

    impl MockServer {
        async fn start(routes: Vec<(String, Vec<u8>)>) -> Self {
            type MockRoutes = Arc<Mutex<Vec<(String, Vec<u8>)>>>;
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let routes: MockRoutes = Arc::new(Mutex::new(routes));
            let requested = Arc::new(Mutex::new(Vec::new()));
            let server_requested = Arc::clone(&requested);
            let task = tokio::spawn(async move {
                while let Ok((mut socket, _)) = listener.accept().await {
                    let routes = Arc::clone(&routes);
                    let requested = Arc::clone(&server_requested);
                    tokio::spawn(async move {
                        let mut buf = Vec::new();
                        let mut tmp = [0u8; 1024];
                        while !buf.windows(4).any(|window| window == b"\r\n\r\n") {
                            match socket.read(&mut tmp).await {
                                Ok(0) | Err(_) => return,
                                Ok(n) => buf.extend_from_slice(&tmp[..n]),
                            }
                        }
                        let text = String::from_utf8_lossy(&buf);
                        let path = text
                            .lines()
                            .next()
                            .and_then(|line| line.split_whitespace().nth(1))
                            .unwrap_or("/")
                            .to_string();
                        requested.lock().unwrap().push(path.clone());
                        let body = routes
                            .lock()
                            .unwrap()
                            .iter()
                            .find(|(route, _)| route == &path)
                            .map(|(_, body)| body.clone());
                        let response = match body {
                            Some(body) => {
                                let mut head = format!(
                                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                    body.len()
                                )
                                .into_bytes();
                                head.extend_from_slice(&body);
                                head
                            }
                            None => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
                        };
                        let _ = socket.write_all(&response).await;
                        let _ = socket.flush().await;
                    });
                }
            });
            Self {
                addr,
                requested,
                task,
            }
        }

        fn base_url(&self) -> String {
            format!("http://{}", self.addr)
        }

        fn requested_paths(&self) -> Vec<String> {
            self.requested.lock().unwrap().clone()
        }
    }

    impl Drop for MockServer {
        fn drop(&mut self) {
            self.task.abort();
        }
    }
}
