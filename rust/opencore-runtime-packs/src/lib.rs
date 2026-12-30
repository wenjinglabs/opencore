//! Runtime pack acquisition (single and batch) with manifest caching.

use std::fs;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use opencore_download::Downloader;
use opencore_extract::ExtractOptions;
use opencore_orchestrator_types::{default_runtime_manifest_urls, OrchestratorError};
use opencore_runtime::{BlobState, CasStore, PackInstallReport, RuntimePackCatalog, RuntimePackId};

/// Result returned when ensuring and extracting a runtime pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimePackEnsureResult {
    pub report: PackInstallReport,
    pub extracted_dir: PathBuf,
}

/// Prime the existing CAS verification cache for an already installed runtime.
/// A cached manifest is only a source of blob IDs. A launch must still select
/// its own catalog, match blob stamps and validate the extraction index.
pub fn preverify_installed(runtime: &Path, major: u32) -> usize {
    if !runtime.symlink_metadata().is_ok_and(|m| m.is_dir())
        || !["blobs", "extracted"]
            .iter()
            .all(|p| runtime.join(p).symlink_metadata().is_ok_and(|m| m.is_dir()))
        || runtime
            .join("verify-cache")
            .symlink_metadata()
            .is_ok_and(|m| !m.is_dir())
    {
        return 0;
    }
    const PREVERIFY_MANIFEST_LIMIT: u64 = 4 << 20;
    let local_catalog = || {
        let path = runtime.join("packs.json");
        let meta = path.symlink_metadata().ok()?;
        if !meta.is_file() || meta.len() > PREVERIFY_MANIFEST_LIMIT {
            return None;
        }
        RuntimePackCatalog::parse(&fs::read_to_string(path).ok()?).ok()
    };
    let Some(catalog) = local_catalog().or_else(|| {
        // This path only warms the hash cache; it does not select a catalog
        // for a later launch or authorize any download.
        read_manifest_cache(
            &runtime.join("manifest-cache.json"),
            false,
            PREVERIFY_MANIFEST_LIMIT,
        )?
        .catalog()
    }) else {
        return 0;
    };
    let store = CasStore::new(runtime);
    let java = format!("jre-{major}");
    let mut verified = 0;
    let mut seen = std::collections::BTreeSet::new();
    let mut remaining = 256u64 << 20;
    for id in catalog.ids() {
        let key = id.key();
        if (key.starts_with("jre-") && key != java)
            || !store
                .extracted_pack_dir(id.clone())
                .symlink_metadata()
                .is_ok_and(|m| m.is_dir())
        {
            continue;
        }
        let Some(spec) = catalog.get(id) else {
            continue;
        };
        for item in &spec.files {
            if seen.len() >= 64 {
                return verified;
            }
            if item.size > remaining || !seen.insert(&item.sha256) {
                continue;
            }
            remaining -= item.size;
            if matches!(
                store.verify_blob(&item.sha256, Some(item.size)),
                Ok(BlobState::Valid { .. })
            ) {
                verified += 1;
            }
        }
    }
    verified
}

/// Ensures one runtime pack using a catalog manifest stored on disk (`packs.json`).
pub async fn ensure_runtime_pack(
    runtime_root: &Path,
    manifest_path: &Path,
    pack_key: &str,
    downloader: &Downloader,
) -> Result<PackInstallReport, OrchestratorError> {
    let ensured = ensure_runtime_pack_from_sources(
        runtime_root,
        pack_key,
        &[],
        Some(manifest_path),
        downloader,
    )
    .await?;
    Ok(ensured.report)
}

/// Ensures and extracts one runtime pack from configured remote manifest sources
/// (supporting both `packs.json` and flat `manifest.json` such as
/// `https://mirror.example.com/runtime/manifest.json`), falling back to a local
/// manifest file when no remote sources are explicitly configured.
pub async fn ensure_runtime_pack_from_sources(
    runtime_root: &Path,
    pack_key: &str,
    sources: &[String],
    local_manifest_path: Option<&Path>,
    downloader: &Downloader,
) -> Result<RuntimePackEnsureResult, OrchestratorError> {
    let id = RuntimePackId::parse_key(pack_key)
        .ok_or_else(|| OrchestratorError::Invalid(format!("unknown runtime pack: {pack_key}")))?;
    let catalog =
        load_runtime_catalog(runtime_root, sources, local_manifest_path, downloader).await?;
    let store = CasStore::new(runtime_root);
    let (report, extracted_dir) = store
        .ensure_and_extract_pack(&catalog, id, downloader, &ExtractOptions::default())
        .await?;
    Ok(RuntimePackEnsureResult {
        report,
        extracted_dir,
    })
}

/// Batch variant of [`ensure_runtime_pack_from_sources`]: loads the runtime
/// catalog once and prepares several packs together, downloading each unique
/// missing blob once with bounded concurrency. Outcomes are returned in input
/// order; a bad/missing pack does not prevent other packs from succeeding.
pub async fn ensure_runtime_packs_from_sources(
    runtime_root: &Path,
    pack_keys: &[String],
    sources: &[String],
    local_manifest_path: Option<&Path>,
    downloader: &Downloader,
) -> Result<Vec<Result<RuntimePackEnsureResult, String>>, OrchestratorError> {
    let catalog =
        load_runtime_catalog(runtime_root, sources, local_manifest_path, downloader).await?;
    let store = CasStore::new(runtime_root);
    let mut ids = Vec::new();
    let mut positions = Vec::new();
    let mut results: Vec<Option<Result<RuntimePackEnsureResult, String>>> =
        (0..pack_keys.len()).map(|_| None).collect();
    for (index, key) in pack_keys.iter().enumerate() {
        match RuntimePackId::parse_key(key.trim()) {
            Some(id) => {
                ids.push(id);
                positions.push(index);
            }
            None => {
                results[index] = Some(Err(format!("unknown runtime pack: {key}")));
            }
        }
    }
    if !ids.is_empty() {
        let outcomes = store
            .ensure_and_extract_packs_batch(&catalog, &ids, downloader, &ExtractOptions::default())
            .await;
        for (index, outcome) in positions.into_iter().zip(outcomes) {
            results[index] = Some(
                outcome.map(|(report, extracted_dir)| RuntimePackEnsureResult {
                    report,
                    extracted_dir,
                }),
            );
        }
    }
    Ok(results
        .into_iter()
        .map(|result| result.expect("every requested pack has an outcome"))
        .collect())
}

async fn load_runtime_catalog(
    runtime_root: &Path,
    sources: &[String],
    local_manifest_path: Option<&Path>,
    downloader: &Downloader,
) -> Result<RuntimePackCatalog, OrchestratorError> {
    // When caller has no explicit remote sources and a local packs.json exists on disk,
    // honor the local file directly (supports offline/mock tests).
    if sources.is_empty() {
        if let Some(path) = local_manifest_path {
            if path.is_file() {
                let json = fs::read_to_string(path)?;
                return Ok(RuntimePackCatalog::parse(&json)?);
            }
        }
    }

    let mut urls: Vec<String> = sources
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    for fallback in default_runtime_manifest_urls() {
        if !urls.iter().any(|existing| existing == &fallback) {
            urls.push(fallback);
        }
    }

    let cache_json = runtime_root.join("manifest-cache.json");
    let candidates: Vec<String> = urls
        .iter()
        .flat_map(|raw_url| expand_manifest_url_candidates(raw_url))
        .collect();

    // Warm-start fast path: reuse a fresh cache without any network round-trip.
    // Launch preparation calls this once per runtime pack, so staleness is
    // bounded by RUNTIME_MANIFEST_CACHE_TTL.
    if let Some(catalog) = load_manifest_cache(&cache_json, &candidates, true) {
        return Ok(catalog);
    }

    let mut last_err: Option<OrchestratorError> = None;
    for url in &candidates {
        match downloader.fetch_text(url).await {
            Ok(text) => {
                let base = manifest_base_url(url);
                match RuntimePackCatalog::parse_with_base(&text, Some(&base)) {
                    Ok(catalog) => {
                        let _ = fs::create_dir_all(runtime_root);
                        write_manifest_cache(
                            runtime_root,
                            ManifestCache {
                                version: MANIFEST_CACHE_VERSION,
                                candidates: candidates.clone(),
                                url: url.clone(),
                                text,
                            },
                        );
                        return Ok(catalog);
                    }
                    Err(err) => last_err = Some(err.into()),
                }
            }
            Err(err) => last_err = Some(err.into()),
        }
    }

    // Stale offline fallback is scoped to the *same ordered* mirrors too.
    // Reusing a shared fallback URL after changing ABI/source preference
    // could give us incompatible binaries for the same pack key.
    if let Some(catalog) = load_manifest_cache(&cache_json, &candidates, false) {
        return Ok(catalog);
    }

    Err(last_err.unwrap_or_else(|| {
        OrchestratorError::Invalid(
            "no runtime manifest sources configured (call RuntimePacks.configureSources or provide local packs.json)".to_string(),
        )
    }))
}

/// How long a cached runtime manifest is trusted before checking the network.
const RUNTIME_MANIFEST_CACHE_TTL: Duration = Duration::from_secs(24 * 60 * 60);

// A cache record is one publication unit: the manifest body, winning URL
// and ordered candidate list cannot come from different requests.
const MANIFEST_CACHE_VERSION: u32 = 1;
const MANIFEST_CACHE_LIMIT: u64 = 16 << 20;

#[derive(Deserialize, Serialize)]
struct ManifestCache {
    version: u32,
    candidates: Vec<String>,
    url: String,
    text: String,
}

impl ManifestCache {
    fn catalog(&self) -> Option<RuntimePackCatalog> {
        if self.version != MANIFEST_CACHE_VERSION || !self.candidates.contains(&self.url) {
            return None;
        }
        // Derive, rather than cache, the base of relative blob URLs.
        let base = manifest_base_url(&self.url);
        RuntimePackCatalog::parse_with_base(&self.text, Some(&base)).ok()
    }
}

fn read_manifest_cache(path: &Path, fresh_only: bool, limit: u64) -> Option<ManifestCache> {
    // Do not treat the legacy body/base/url sidecars as a record: an
    // interrupted legacy update could have combined different origins.
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let file = fs::File::open(path).ok()?;
    // Check the metadata and deserialize from the same open file so a
    // concurrent atomic replacement cannot mix age and contents.
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > limit {
        return None;
    }
    if fresh_only {
        let age = SystemTime::now()
            .duration_since(meta.modified().ok()?)
            .ok()?;
        if age >= RUNTIME_MANIFEST_CACHE_TTL {
            return None;
        }
    }
    // Enforce the read bound too; an externally modified file might grow
    // after the metadata check. An extra byte distinguishes limit from EOF.
    let mut input = BufReader::new(file.take(limit + 1));
    let cache = serde_json::from_reader(&mut input).ok()?;
    (input.get_ref().limit() > 0).then_some(cache)
}

fn load_manifest_cache(
    path: &Path,
    candidates: &[String],
    fresh_only: bool,
) -> Option<RuntimePackCatalog> {
    let cached = read_manifest_cache(path, fresh_only, MANIFEST_CACHE_LIMIT)?;
    if cached.candidates != candidates {
        return None;
    }
    cached.catalog()
}

fn write_manifest_cache(runtime_root: &Path, cache: ManifestCache) {
    if cache.text.len() as u64 > MANIFEST_CACHE_LIMIT {
        return;
    }
    // create_new and unique temp names keep concurrent requests from
    // overwriting one another's staged data. Never remove the previous
    // cache to force a failed rename: a cache write is only an optimization.
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let temp = runtime_root.join(format!(
        "manifest-cache.{}.{}.tmp",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let Ok(file) = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
    else {
        return;
    };
    let mut out = BufWriter::new(file);
    let ok = serde_json::to_writer(&mut out, &cache).is_ok()
        && out.flush().is_ok()
        && out
            .get_ref()
            .metadata()
            .is_ok_and(|m| m.len() <= MANIFEST_CACHE_LIMIT)
        && out.get_ref().sync_all().is_ok();
    drop(out);
    if !ok || fs::rename(&temp, runtime_root.join("manifest-cache.json")).is_err() {
        let _ = fs::remove_file(&temp);
    }
}

fn expand_manifest_url_candidates(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    if trimmed.ends_with(".json") {
        vec![trimmed.to_string()]
    } else {
        let base = trimmed.trim_end_matches('/');
        vec![
            format!("{base}/packs.json"),
            format!("{base}/manifest.json"),
        ]
    }
}

fn manifest_base_url(manifest_url: &str) -> String {
    match manifest_url.rfind('/') {
        Some(idx) if idx > "https://".len() => manifest_url[..idx].to_string(),
        _ => manifest_url.trim_end_matches('/').to_string(),
    }
}
