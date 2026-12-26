//! Runtime pack acquisition (single and batch) with manifest caching.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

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
    let Some(catalog) = ["packs.json", "manifest-cache.json"]
        .iter()
        .find_map(|name| {
            let path = runtime.join(name);
            let meta = path.symlink_metadata().ok()?;
            if !meta.is_file() || meta.len() > 4 << 20 {
                return None;
            }
            RuntimePackCatalog::parse(&fs::read_to_string(path).ok()?).ok()
        })
    else {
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
    let cache_base = runtime_root.join("manifest-cache.base");
    let cache_url = runtime_root.join("manifest-cache.url");
    let candidates: Vec<String> = urls
        .iter()
        .flat_map(|raw_url| expand_manifest_url_candidates(raw_url))
        .collect();

    // Warm-start fast path: reuse a fresh cache without any network round-trip.
    // Launch preparation calls this once per runtime pack, so staleness is
    // bounded by RUNTIME_MANIFEST_CACHE_TTL.
    if let Some(catalog) =
        load_fresh_manifest_cache(&cache_json, &cache_base, &cache_url, &candidates)
    {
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
                        write_manifest_cache(runtime_root, &text, &base, url);
                        return Ok(catalog);
                    }
                    Err(err) => last_err = Some(err.into()),
                }
            }
            Err(err) => last_err = Some(err.into()),
        }
    }

    // Offline fallback is scoped to the configured mirrors too. A previous
    // ABI or mirror may describe completely different binaries for the same key.
    if cache_json.is_file() && cache_matches_sources(&cache_url, &candidates) {
        let text = fs::read_to_string(&cache_json)?;
        let base = fs::read_to_string(&cache_base).ok();
        if let Ok(catalog) = RuntimePackCatalog::parse_with_base(&text, base.as_deref()) {
            return Ok(catalog);
        }
    }

    Err(last_err.unwrap_or_else(|| {
        OrchestratorError::Invalid(
            "no runtime manifest sources configured (call RuntimePacks.configureSources or provide local packs.json)".to_string(),
        )
    }))
}

/// How long a cached runtime manifest is trusted before checking the network.
const RUNTIME_MANIFEST_CACHE_TTL: Duration = Duration::from_secs(24 * 60 * 60);

fn cache_matches_sources(cache_url: &Path, candidates: &[String]) -> bool {
    fs::read_to_string(cache_url)
        .is_ok_and(|cached| candidates.iter().any(|url| url == cached.trim()))
}

fn load_fresh_manifest_cache(
    cache_json: &Path,
    cache_base: &Path,
    cache_url: &Path,
    candidates: &[String],
) -> Option<RuntimePackCatalog> {
    let meta = fs::metadata(cache_json).ok()?;
    let modified = meta.modified().ok()?;
    let age = SystemTime::now().duration_since(modified).ok()?;
    if age >= RUNTIME_MANIFEST_CACHE_TTL {
        return None;
    }
    if !cache_matches_sources(cache_url, candidates) {
        return None;
    }
    let text = fs::read_to_string(cache_json).ok()?;
    let base = fs::read_to_string(cache_base).ok();
    RuntimePackCatalog::parse_with_base(&text, base.as_deref()).ok()
}

fn write_manifest_cache(runtime_root: &Path, text: &str, base: &str, url: &str) {
    let temp_json = runtime_root.join("manifest-cache.json.tmp");
    let temp_base = runtime_root.join("manifest-cache.base.tmp");
    let temp_url = runtime_root.join("manifest-cache.url.tmp");
    let ok = fs::write(&temp_json, text).is_ok()
        && fs::write(&temp_base, base).is_ok()
        && fs::write(&temp_url, url).is_ok();
    if !ok {
        let _ = fs::remove_file(&temp_json);
        let _ = fs::remove_file(&temp_base);
        let _ = fs::remove_file(&temp_url);
        return;
    }
    let _ = replace_file(&temp_json, &runtime_root.join("manifest-cache.json"));
    let _ = replace_file(&temp_base, &runtime_root.join("manifest-cache.base"));
    let _ = replace_file(&temp_url, &runtime_root.join("manifest-cache.url"));
}

fn replace_file(temp: &Path, destination: &Path) -> io::Result<()> {
    match fs::rename(temp, destination) {
        Ok(()) => Ok(()),
        Err(first) => {
            // Windows cannot rename over an existing file; retry after removing it.
            if fs::remove_file(destination).is_ok() {
                fs::rename(temp, destination)
            } else {
                Err(first)
            }
        }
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
