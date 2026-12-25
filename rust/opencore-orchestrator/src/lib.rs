//! Installation and launch orchestration built on top of the pure engine modules.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use zip::ZipArchive;

use opencore_download::{DownloadError, DownloadRequest, Downloader};
use opencore_extract::{
    apply_mrpack_overrides, extract_zip, ExtractError, ExtractOptions, ExtractReport,
};
use opencore_instance::{InstanceError, InstanceMetadata, InstanceScanner};
use opencore_launch::{
    apply_android_runtime_overlay, compile_launch_plan, AccountInfo, AndroidRuntimeOverlay,
    LaunchPlan, LaunchPlanError,
};
use opencore_loaders::{
    fabric_profile_from_meta, parse_forge_promotions, pick_fabric_loader_version,
    pick_neoforge_version_for_mc, resolve_forge_processors, ForgeInstallProfile,
    LoaderDistribution, LoaderError, ResolvedProcessor,
};
use opencore_mojang::{AssetIndex, ManifestError, MojangVersionJson, PlannedFile, PlatformTarget};
use opencore_mrpack::{sha1_file_hex, MrpackError, MrpackIndex};
use opencore_runtime::{
    CasStore, PackInstallReport, RuntimeError, RuntimePackCatalog, RuntimePackId,
};

#[derive(Debug, Error)]
pub enum OrchestratorError {
    #[error("manifest error: {0}")]
    Manifest(#[from] ManifestError),
    #[error("loader error: {0}")]
    Loader(#[from] LoaderError),
    #[error("mrpack error: {0}")]
    Mrpack(#[from] MrpackError),
    #[error("download error: {0}")]
    Download(#[from] DownloadError),
    #[error("extract error: {0}")]
    Extract(#[from] ExtractError),
    #[error("instance error: {0}")]
    Instance(#[from] InstanceError),
    #[error("runtime error: {0}")]
    Runtime(#[from] RuntimeError),
    #[error("launch plan error: {0}")]
    LaunchPlan(#[from] LaunchPlanError),
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid request: {0}")]
    Invalid(String),
    #[error("unsupported: {0}")]
    Unsupported(String),
    #[error("processor failed: {0}")]
    Processor(String),
}

/// Launch-critical profile persisted next to `instance.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchProfileFile {
    pub main_class: String,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,
    pub assets_index_name: String,
    /// Paths relative to the instance directory (deterministic order).
    pub classpath: Vec<String>,
    /// Required Java major version (e.g. 17 for 1.20.1, 21 for 1.20.5+).
    #[serde(default)]
    pub java_major: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceInstallPlan {
    pub id: String,
    pub mc_version: String,
    pub loader: Option<String>,
    pub loader_version: Option<String>,
    /// Files relative to the instance directory (`<root>/instances/<id>`).
    pub files: Vec<PlannedFile>,
    pub launch_profile: LaunchProfileFile,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallReport {
    pub id: String,
    pub instance_dir: String,
    pub files: usize,
    pub bytes: u64,
}

/// JSON request used by the Kotlin shell for remote installation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteInstallRequest {
    pub root: String,
    pub mc_version: String,
    #[serde(default)]
    pub loader: Option<String>,
    #[serde(default)]
    pub loader_version: Option<String>,
    #[serde(default = "default_manifest_url")]
    pub manifest_url: String,
    #[serde(default = "default_fabric_meta_url")]
    pub fabric_meta_url: String,
    #[serde(default = "default_asset_base_url")]
    pub asset_base_url: String,
    #[serde(default = "default_forge_promotions_url")]
    pub forge_promotions_url: String,
    #[serde(default = "default_neoforge_versions_url")]
    pub neoforge_versions_url: String,
    #[serde(default)]
    pub forge_installer_url: Option<String>,
    #[serde(default)]
    pub java_binary: Option<String>,
}

pub fn default_manifest_url() -> String {
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json".to_string()
}

pub fn default_fabric_meta_url() -> String {
    "https://meta.fabricmc.net/v2/versions/loader/{mc_version}".to_string()
}

pub fn default_asset_base_url() -> String {
    "https://resources.download.minecraft.net".to_string()
}

pub fn default_forge_promotions_url() -> String {
    "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json".to_string()
}

pub fn default_neoforge_versions_url() -> String {
    "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge".to_string()
}

pub fn default_runtime_manifest_urls() -> Vec<String> {
    Vec::new()
}

/// JSON request used by the Kotlin shell to compile a launch plan from an installed instance.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchPrepareRequest {
    pub root: String,
    pub version_id: String,
    pub account: AccountInfo,
    pub native_library_dir: String,
    #[serde(default)]
    pub java_binary: Option<String>,
    #[serde(default)]
    pub renderer: Option<String>,
    #[serde(default = "default_true")]
    pub allow_renderer_fallback: bool,
    #[serde(default)]
    pub runtime_root: Option<String>,
    #[serde(default)]
    pub extra_jvm_args: Vec<String>,
    #[serde(default)]
    pub extra_game_args: Vec<String>,
    #[serde(default)]
    pub extra_env: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub memory_mb: Option<u32>,
    #[serde(default)]
    pub resolution: Option<(u32, u32)>,
}

/// Result returned when ensuring and extracting a runtime pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimePackEnsureResult {
    pub report: PackInstallReport,
    pub extracted_dir: PathBuf,
}

/// Output of the download/extraction phase of an installation.
///
/// For vanilla and Fabric installs `pending_processors` is empty. For Forge and
/// NeoForge installs on Android (where `execv` on app-writable JRE binaries is
/// denied by SELinux), the host runs `pending_processors` in an isolated process
/// via `JNI_CreateJavaVM` and then calls [`finalize_forge_processors`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedInstall {
    pub version_id: String,
    pub instance_dir: String,
    pub java_binary: String,
    pub working_dir: String,
    pub pending_processors: Vec<ResolvedProcessor>,
}

/// Executes a resolved Forge/NeoForge installer processor.
pub trait ProcessorRunner {
    fn run(&self, processor: &ResolvedProcessor) -> Result<(), OrchestratorError>;
}

/// Host/device processor runner invoking an external `java` binary via [`Command`].
#[derive(Debug, Clone)]
pub struct CommandProcessorRunner {
    pub java_binary: PathBuf,
}

impl ProcessorRunner for CommandProcessorRunner {
    fn run(&self, processor: &ResolvedProcessor) -> Result<(), OrchestratorError> {
        let sep = if cfg!(windows) { ";" } else { ":" };
        let cp = processor
            .classpath
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(sep);
        let output = Command::new(&self.java_binary)
            .arg("-cp")
            .arg(&cp)
            .arg(&processor.main_class)
            .args(&processor.args)
            .output()
            .map_err(|err| {
                OrchestratorError::Processor(format!(
                    "failed to spawn {} for {}: {err}",
                    self.java_binary.display(),
                    processor.main_class
                ))
            })?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            return Err(OrchestratorError::Processor(format!(
                "processor {} exited with {}: {} {}",
                processor.main_class,
                output.status,
                stderr.trim(),
                stdout.trim()
            )));
        }
        Ok(())
    }
}

fn default_true() -> bool {
    true
}

fn validate_instance_id(id: &str) -> Result<(), OrchestratorError> {
    if id.is_empty()
        || id == "."
        || id == ".."
        || id.contains('/')
        || id.contains('\\')
        || id.contains(':')
        || id.contains('\0')
    {
        return Err(OrchestratorError::Invalid(format!(
            "invalid instance id: {id:?}"
        )));
    }
    Ok(())
}

fn prefix_game_files(files: Vec<PlannedFile>) -> Vec<PlannedFile> {
    files
        .into_iter()
        .map(|mut file| {
            file.path = format!(".minecraft/{}", file.path);
            file
        })
        .collect()
}

fn classpath_from_files(files: &[PlannedFile]) -> Vec<String> {
    files
        .iter()
        .filter(|file| file.path.ends_with(".jar"))
        .map(|file| file.path.clone())
        .collect()
}

fn library_identity_key(path: &str) -> Option<(String, String)> {
    // `.minecraft/libraries/<group...>/<artifact>/<version>/<artifact>-<version>(-<classifier>)?.jar`
    let rel = path.strip_prefix(".minecraft/libraries/")?;
    let parts: Vec<&str> = rel.split('/').collect();
    if parts.len() < 4 {
        return None;
    }
    let filename = *parts.last()?;
    let version = parts[parts.len() - 2];
    let artifact = parts[parts.len() - 3];
    let group_artifact = parts[..parts.len() - 2].join("/");
    let stem = filename.strip_suffix(".jar").unwrap_or(filename);
    let prefix = format!("{artifact}-{version}");
    let classifier = stem
        .strip_prefix(&prefix)
        .and_then(|rest| rest.strip_prefix('-'))
        .unwrap_or("")
        .to_string();
    Some((group_artifact, classifier))
}

fn build_forge_runtime_classpath(
    forge_files: &[PlannedFile],
    base_files: &[PlannedFile],
    mc_version: &str,
) -> Vec<String> {
    let vanilla_client_jar = format!(".minecraft/versions/{mc_version}/{mc_version}.jar");
    let mut seen_keys = HashSet::new();
    let mut seen_paths = HashSet::new();
    let mut out = Vec::new();
    for file in forge_files {
        if !file.path.ends_with(".jar") {
            continue;
        }
        if let Some(key) = library_identity_key(&file.path) {
            seen_keys.insert(key);
        }
        if seen_paths.insert(file.path.clone()) {
            out.push(file.path.clone());
        }
    }
    for file in base_files {
        if !file.path.ends_with(".jar") || file.path == vanilla_client_jar {
            continue;
        }
        if let Some(key) = library_identity_key(&file.path) {
            if seen_keys.contains(&key) {
                continue;
            }
            seen_keys.insert(key);
        }
        if seen_paths.insert(file.path.clone()) {
            out.push(file.path.clone());
        }
    }
    out
}

fn dedupe_files(files: Vec<PlannedFile>) -> Vec<PlannedFile> {
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(files.len());
    for file in files {
        if seen.insert(file.path.clone()) {
            out.push(file);
        }
    }
    out
}

/// Fabric Loader rejects a classpath containing two versions of the same Maven
/// artifact (e.g. vanilla ASM 9.6 plus Fabric's ASM 9.10.1). Keep the later
/// entry per `(group/artifact, classifier)` while preserving first-seen order.
fn dedupe_fabric_libraries(files: Vec<PlannedFile>) -> Vec<PlannedFile> {
    let mut out: Vec<PlannedFile> = Vec::with_capacity(files.len());
    let mut seen_paths = HashSet::new();
    let mut by_identity: HashMap<(String, String), usize> = HashMap::new();
    for file in files {
        let Some(key) = library_identity_key(&file.path) else {
            if seen_paths.insert(file.path.clone()) {
                out.push(file);
            }
            continue;
        };
        if let Some(&index) = by_identity.get(&key) {
            if out[index].path != file.path {
                seen_paths.remove(&out[index].path);
                seen_paths.insert(file.path.clone());
                out[index] = file;
            }
            continue;
        }
        if seen_paths.insert(file.path.clone()) {
            by_identity.insert(key, out.len());
            out.push(file);
        }
    }
    out
}

/// Builds an install plan for a vanilla Minecraft version plus its asset index.
pub fn build_mojang_install_plan(
    version_json: &str,
    asset_index_json: &str,
    target: &PlatformTarget,
    asset_base_url: &str,
) -> Result<InstanceInstallPlan, OrchestratorError> {
    let version = MojangVersionJson::parse(version_json)?;
    let asset_index = AssetIndex::parse(asset_index_json)?;
    let plan = version.plan_install(
        Some(&asset_index),
        target,
        "https://libraries.minecraft.net/",
        asset_base_url,
    )?;
    let assets_index_name = version
        .asset_index
        .as_ref()
        .map(|index| index.id.clone())
        .or_else(|| version.assets.clone())
        .unwrap_or_default();
    let files = prefix_game_files(plan.files);
    let classpath = classpath_from_files(&files);
    Ok(InstanceInstallPlan {
        id: version.id.clone(),
        mc_version: version.id.clone(),
        loader: None,
        loader_version: None,
        files,
        launch_profile: LaunchProfileFile {
            main_class: plan.main_class,
            jvm_args: plan.jvm_args,
            game_args: plan.game_args,
            assets_index_name,
            classpath,
            java_major: version.java_major_version(),
        },
    })
}

/// Builds an install plan for Fabric by merging the vanilla plan with Fabric Meta libraries.
pub fn build_fabric_install_plan(
    mc_version: &str,
    loader_version: Option<&str>,
    fabric_meta_json: &str,
    version_json: &str,
    asset_index_json: &str,
    target: &PlatformTarget,
    asset_base_url: &str,
) -> Result<InstanceInstallPlan, OrchestratorError> {
    let mut plan =
        build_mojang_install_plan(version_json, asset_index_json, target, asset_base_url)?;
    let profile = fabric_profile_from_meta(mc_version, loader_version, fabric_meta_json)?;
    let mut extra = Vec::new();
    for file in profile.resolve_libraries(target, "https://maven.fabricmc.net/")? {
        extra.push(PlannedFile {
            path: format!(".minecraft/libraries/{}", file.path),
            url: file.url,
            sha1: file.sha1,
            size: file.size,
        });
    }
    plan.files = dedupe_fabric_libraries(plan.files.into_iter().chain(extra).collect());
    plan.launch_profile.classpath = classpath_from_files(&plan.files);
    plan.launch_profile.main_class = profile.main_class;
    plan.launch_profile.jvm_args.extend(profile.jvm_args);
    plan.launch_profile.game_args.extend(profile.game_args);
    let loader_version = profile
        .id
        .trim_start_matches("fabric-loader-")
        .split('-')
        .next()
        .unwrap_or_default()
        .to_string();
    plan.id = profile.id;
    plan.loader = Some("fabric".to_string());
    plan.loader_version = Some(loader_version);
    Ok(plan)
}

/// Builds a Forge/NeoForge install plan from the embedded `version.json`, installer
/// profile and the vanilla base version. Processor execution is handled separately.
pub fn build_forge_install_plan(
    base_version_json: &str,
    forge_version_json: &str,
    install_profile_json: &str,
    asset_index_json: &str,
    target: &PlatformTarget,
    distribution: LoaderDistribution,
    asset_base_url: &str,
) -> Result<InstanceInstallPlan, OrchestratorError> {
    let base =
        build_mojang_install_plan(base_version_json, asset_index_json, target, asset_base_url)?;
    let base_version = MojangVersionJson::parse(base_version_json)?;
    let forge_version = MojangVersionJson::parse(forge_version_json)?;
    let profile = ForgeInstallProfile::parse(install_profile_json)?;
    profile.validate()?;
    if profile.minecraft != base_version.id {
        return Err(OrchestratorError::Invalid(format!(
            "Forge profile targets {}, base version is {}",
            profile.minecraft, base_version.id
        )));
    }
    let repository = distribution.maven_base();
    let loader_name = match distribution {
        LoaderDistribution::MinecraftForge => "forge",
        LoaderDistribution::NeoForge => "neoforge",
    };

    let mut forge_runtime_files = Vec::new();
    for library in forge_version.resolve_libraries(target, repository)? {
        forge_runtime_files.push(PlannedFile {
            path: format!(".minecraft/libraries/{}", library.path),
            url: library.url,
            sha1: library.sha1,
            size: library.size,
        });
    }
    let classpath =
        build_forge_runtime_classpath(&forge_runtime_files, &base.files, &base_version.id);

    let mut files = base.files;
    files.extend(forge_runtime_files);
    for file in profile.plan(distribution, target)?.files {
        files.push(PlannedFile {
            path: format!(".minecraft/{}", file.path),
            url: file.url,
            sha1: file.sha1,
            size: file.size,
        });
    }
    let files = dedupe_files(files);

    let mut jvm_args = forge_version.resolve_jvm_args(target);
    jvm_args.extend(base.launch_profile.jvm_args);
    let mut game_args = base.launch_profile.game_args;
    game_args.extend(forge_version.resolve_game_args(target));

    let forge_java_major = forge_version
        .java_major_version()
        .or(base.launch_profile.java_major);
    let instance_id = if !forge_version.id.trim().is_empty() {
        forge_version.id.clone()
    } else if profile
        .version
        .starts_with(&format!("{}-{}-", base_version.id, loader_name))
    {
        profile.version.clone()
    } else {
        format!("{}-{}-{}", base_version.id, loader_name, profile.version)
    };

    Ok(InstanceInstallPlan {
        id: instance_id,
        mc_version: base_version.id,
        loader: Some(loader_name.to_string()),
        loader_version: Some(profile.version),
        files,
        launch_profile: LaunchProfileFile {
            main_class: forge_version.main_class,
            jvm_args,
            game_args,
            assets_index_name: base.launch_profile.assets_index_name,
            classpath,
            java_major: forge_java_major,
        },
    })
}

/// Executes an install plan: downloads every file with the Rust downloader and writes
/// `instance.json` + `launch-profile.json`.
pub async fn execute_install_plan(
    plan: &InstanceInstallPlan,
    root: &Path,
    downloader: &Downloader,
) -> Result<InstallReport, OrchestratorError> {
    validate_instance_id(&plan.id)?;
    let instance_dir = root.join("instances").join(&plan.id);
    fs::create_dir_all(instance_dir.join("natives"))?;
    fs::create_dir_all(instance_dir.join(".minecraft"))?;

    let mut requests = Vec::with_capacity(plan.files.len());
    let mut skipped_files = 0usize;
    let mut skipped_bytes = 0u64;
    for file in &plan.files {
        let destination = instance_dir.join(&file.path);
        if destination.is_file() {
            if let Ok(meta) = fs::metadata(&destination) {
                if file.url.is_empty() {
                    skipped_files += 1;
                    skipped_bytes += meta.len();
                    continue;
                }
                let size_ok = file.size.is_none_or(|expected| meta.len() == expected);
                let sha_ok = match &file.sha1 {
                    Some(expected) => sha1_file_hex(&destination)
                        .map(|actual| actual.eq_ignore_ascii_case(expected))
                        .unwrap_or(false),
                    None => file.size.is_some(),
                };
                if size_ok && sha_ok {
                    skipped_files += 1;
                    skipped_bytes += meta.len();
                    continue;
                }
            }
        }
        if file.url.is_empty() {
            continue;
        }
        let mut request = DownloadRequest::new(destination, [file.url.clone()]);
        if let Some(sha1) = &file.sha1 {
            request = request.with_sha1(sha1.clone());
        }
        if let Some(size) = file.size {
            request = request.with_expected_size(size);
        }
        requests.push(request);
    }
    let mut pending = requests;
    let mut bytes = skipped_bytes;
    let mut downloaded = skipped_files;
    let mut last_error: Option<DownloadError> = None;
    for attempt in 0..3 {
        if pending.is_empty() {
            break;
        }
        let batch = std::mem::take(&mut pending);
        let results = downloader.download_many(batch.clone()).await;
        let mut retryable = Vec::new();
        for (req, result) in batch.into_iter().zip(results) {
            match result {
                Ok(ok) => {
                    downloaded += 1;
                    bytes += ok.bytes;
                }
                Err(err) => {
                    let is_transport = matches!(
                        &err,
                        DownloadError::AllSourcesFailed { failures }
                            if failures
                                .iter()
                                .all(|f| matches!(f.kind, opencore_download::SourceFailureKind::Transport(_)))
                    );
                    if is_transport && attempt < 2 {
                        retryable.push(req);
                    } else {
                        last_error = Some(err);
                    }
                }
            }
        }
        if let Some(err) = last_error {
            return Err(err.into());
        }
        pending = retryable;
    }
    if let Some(err) = last_error {
        return Err(err.into());
    }

    let metadata = InstanceMetadata {
        id: plan.id.clone(),
        name: plan.id.clone(),
        mc_version: plan.mc_version.clone(),
        loader: plan.loader.clone(),
        loader_version: plan.loader_version.clone(),
    };
    fs::write(
        instance_dir.join("instance.json"),
        serde_json::to_string_pretty(&metadata)?,
    )?;
    fs::write(
        instance_dir.join("launch-profile.json"),
        serde_json::to_string_pretty(&plan.launch_profile)?,
    )?;

    Ok(InstallReport {
        id: plan.id.clone(),
        instance_dir: instance_dir.to_string_lossy().into_owned(),
        files: downloaded,
        bytes,
    })
}

fn read_mrpack_index(archive: &Path) -> Result<MrpackIndex, OrchestratorError> {
    let mut zip = ZipArchive::new(File::open(archive)?)
        .map_err(|err| OrchestratorError::Mrpack(MrpackError::Invalid(err.to_string())))?;
    let mut index_file = zip
        .by_name("modrinth.index.json")
        .map_err(|err| OrchestratorError::Mrpack(MrpackError::Invalid(err.to_string())))?;
    let mut json = String::new();
    index_file.read_to_string(&mut json)?;
    Ok(MrpackIndex::parse(&json)?)
}

/// Installs a Modrinth `.mrpack`: downloads SHA-1 verified files, applies overrides
/// and writes instance metadata.
async fn apply_mrpack_contents(
    index: &MrpackIndex,
    archive: &Path,
    game_dir: &Path,
    downloader: &Downloader,
    extract_options: &ExtractOptions,
) -> Result<(usize, u64, ExtractReport), OrchestratorError> {
    fs::create_dir_all(game_dir)?;
    let invalid: std::collections::HashSet<PathBuf> =
        index.verify_existing_files(game_dir)?.into_iter().collect();
    let requests: Vec<_> = index
        .files
        .iter()
        .filter(|file| invalid.contains(&file.path))
        .map(|file| file.download_request(game_dir))
        .collect();
    let download_count = requests.len();
    let mut bytes = 0u64;
    for result in downloader.download_many(requests).await {
        bytes += result?.bytes;
    }
    let overrides = apply_mrpack_overrides(archive, game_dir, extract_options)?;
    Ok((download_count, bytes, overrides))
}

fn mrpack_instance_metadata(index: &MrpackIndex) -> InstanceMetadata {
    let (loader, loader_version) = match &index.loader {
        opencore_mrpack::MrpackLoader::Fabric { version } => ("fabric", version.clone()),
        opencore_mrpack::MrpackLoader::Forge { version } => ("forge", version.clone()),
        opencore_mrpack::MrpackLoader::NeoForge { version } => ("neoforge", version.clone()),
    };
    InstanceMetadata {
        id: index.version_id.clone(),
        name: index.name.clone(),
        mc_version: index.mc_version.clone(),
        loader: Some(loader.to_string()),
        loader_version: Some(loader_version),
    }
}

pub async fn install_mrpack(
    archive: &Path,
    root: &Path,
    downloader: &Downloader,
    extract_options: &ExtractOptions,
) -> Result<InstallReport, OrchestratorError> {
    let index = read_mrpack_index(archive)?;
    validate_instance_id(&index.version_id)?;
    let instance_dir = root.join("instances").join(&index.version_id);
    let game_dir = instance_dir.join(".minecraft");
    let (download_count, bytes, overrides) =
        apply_mrpack_contents(&index, archive, &game_dir, downloader, extract_options).await?;
    let metadata = mrpack_instance_metadata(&index);
    fs::write(
        instance_dir.join("instance.json"),
        serde_json::to_string_pretty(&metadata)?,
    )?;

    Ok(InstallReport {
        id: index.version_id,
        instance_dir: instance_dir.to_string_lossy().into_owned(),
        files: download_count + overrides.files,
        bytes: bytes + overrides.bytes,
    })
}

/// Runs resolved Forge/NeoForge client processors, skipping steps whose
/// declared outputs already match their expected SHA-1, and verifies outputs
/// after each processor completes.
pub fn run_forge_processors(
    processors: &[ResolvedProcessor],
    runner: &dyn ProcessorRunner,
) -> Result<usize, OrchestratorError> {
    let mut executed = 0usize;
    for processor in processors {
        if !processor.outputs.is_empty() && all_outputs_match(&processor.outputs)? {
            continue;
        }
        for output_path in processor.outputs.keys() {
            if let Some(parent) = output_path.parent() {
                fs::create_dir_all(parent)?;
            }
        }
        runner.run(processor)?;
        for (output_path, expected_sha1) in &processor.outputs {
            if !output_path.is_file() {
                return Err(OrchestratorError::Processor(format!(
                    "processor {} did not produce expected output {}",
                    processor.main_class,
                    output_path.display()
                )));
            }
            if !expected_sha1.is_empty() {
                let actual = sha1_file_hex(output_path)?;
                if !actual.eq_ignore_ascii_case(expected_sha1) {
                    return Err(OrchestratorError::Processor(format!(
                        "processor {} output {} sha1 mismatch: expected {expected_sha1}, got {actual}",
                        processor.main_class,
                        output_path.display()
                    )));
                }
            }
        }
        executed += 1;
    }
    Ok(executed)
}

fn all_outputs_match(
    outputs: &std::collections::BTreeMap<PathBuf, String>,
) -> Result<bool, OrchestratorError> {
    for (path, expected_sha1) in outputs {
        if !path.is_file() {
            return Ok(false);
        }
        if !expected_sha1.is_empty() {
            let actual = sha1_file_hex(path)?;
            if !actual.eq_ignore_ascii_case(expected_sha1) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

fn read_zip_entry_string(archive: &Path, name: &str) -> Result<String, OrchestratorError> {
    let mut zip = ZipArchive::new(File::open(archive)?)
        .map_err(|err| OrchestratorError::Invalid(format!("invalid installer jar: {err}")))?;
    let trimmed = name.trim_start_matches('/');
    let mut entry = zip.by_name(trimmed).map_err(|err| {
        OrchestratorError::Invalid(format!("missing {trimmed} in installer jar: {err}"))
    })?;
    let mut text = String::new();
    entry.read_to_string(&mut text)?;
    Ok(text)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), OrchestratorError> {
    if !src.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else if from.is_file() {
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent)?;
            }
            if to.is_file() {
                let _ = fs::remove_file(&to);
            }
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

/// Prepares a Forge/NeoForge install from an installer jar: extracts `maven/`
/// libraries and `data/` entries, downloads all dependencies/assets, writes
/// `instance.json` + `launch-profile.json`, and returns any pending client
/// processors whose outputs do not yet match their expected SHA-1.
#[allow(clippy::too_many_arguments)]
pub async fn prepare_forge_install_from_installer_jar(
    installer_jar: &Path,
    base_version_json: &str,
    asset_index_json: &str,
    root: &Path,
    distribution: LoaderDistribution,
    asset_base_url: &str,
    downloader: &Downloader,
    java_binary: &Path,
) -> Result<(InstallReport, PreparedInstall), OrchestratorError> {
    prepare_forge_install_from_installer_jar_with_id(
        installer_jar,
        base_version_json,
        asset_index_json,
        root,
        distribution,
        asset_base_url,
        downloader,
        java_binary,
        None,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn prepare_forge_install_from_installer_jar_with_id(
    installer_jar: &Path,
    base_version_json: &str,
    asset_index_json: &str,
    root: &Path,
    distribution: LoaderDistribution,
    asset_base_url: &str,
    downloader: &Downloader,
    java_binary: &Path,
    instance_id: Option<&str>,
) -> Result<(InstallReport, PreparedInstall), OrchestratorError> {
    let install_profile_json = read_zip_entry_string(installer_jar, "install_profile.json")?;
    let profile = ForgeInstallProfile::parse(&install_profile_json)?;
    profile.validate()?;
    let version_entry = profile.json.as_deref().unwrap_or("/version.json");
    let forge_version_json = read_zip_entry_string(installer_jar, version_entry)?;
    let target = PlatformTarget::android_native();
    let mut plan = build_forge_install_plan(
        base_version_json,
        &forge_version_json,
        &install_profile_json,
        asset_index_json,
        &target,
        distribution,
        asset_base_url,
    )?;
    if let Some(id) = instance_id {
        plan.id = id.to_string();
    }

    let instance_dir = root.join("instances").join(&plan.id);
    let installer_extract_dir = instance_dir.join(".installer");
    let libraries_dir = instance_dir.join(".minecraft").join("libraries");
    extract_zip(
        installer_jar,
        &installer_extract_dir,
        &ExtractOptions::default(),
    )?;
    // Copy bundled `maven/**` jars (e.g. universal/fmlcore/fmlloader) before downloading.
    copy_dir_recursive(&installer_extract_dir.join("maven"), &libraries_dir)?;

    let report = execute_install_plan(&plan, root, downloader).await?;
    let minecraft_jar = instance_dir
        .join(".minecraft")
        .join("versions")
        .join(&plan.mc_version)
        .join(format!("{}.jar", plan.mc_version));
    let processors = resolve_forge_processors(
        &profile,
        &libraries_dir,
        &installer_extract_dir,
        installer_jar,
        &minecraft_jar,
        "client",
    )?;

    let mut pending = Vec::new();
    let mut expected_outputs: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();
    for processor in processors {
        if !processor.outputs.is_empty() && all_outputs_match(&processor.outputs)? {
            continue;
        }
        for (output_path, sha1) in &processor.outputs {
            if let Some(parent) = output_path.parent() {
                fs::create_dir_all(parent)?;
            }
            expected_outputs.insert(output_path.to_string_lossy().into_owned(), sha1.clone());
        }
        // Ensure parent dirs exist for `--output <path>` / `--slim` / `--extra` args too.
        for window in processor.args.windows(2) {
            if matches!(
                window[0].as_str(),
                "--output" | "--slim" | "--extra" | "--to"
            ) {
                if let Some(parent) = Path::new(&window[1]).parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = fs::create_dir_all(parent);
                    }
                }
            }
        }
        pending.push(processor);
    }

    if pending.is_empty() {
        let _ = fs::remove_dir_all(&installer_extract_dir);
    } else {
        let instance_json = instance_dir.join("instance.json");
        if instance_json.is_file() {
            fs::rename(
                &instance_json,
                installer_extract_dir.join("pending-instance.json"),
            )?;
        }
        fs::write(
            installer_extract_dir.join("expected-outputs.json"),
            serde_json::to_string_pretty(&expected_outputs)?,
        )?;
    }

    let prepared = PreparedInstall {
        version_id: plan.id.clone(),
        instance_dir: instance_dir.to_string_lossy().into_owned(),
        java_binary: java_binary.to_string_lossy().into_owned(),
        working_dir: instance_dir
            .join(".minecraft")
            .to_string_lossy()
            .into_owned(),
        pending_processors: pending,
    };
    Ok((report, prepared))
}

/// Verifies all expected processor outputs recorded in `<instance>/.installer/expected-outputs.json`
/// and cleans up the temporary `.installer/` directory.
pub fn finalize_forge_processors(instance_dir: &Path) -> Result<(), OrchestratorError> {
    let installer_dir = instance_dir.join(".installer");
    let expected_file = installer_dir.join("expected-outputs.json");
    if expected_file.is_file() {
        let json = fs::read_to_string(&expected_file)?;
        let expected: std::collections::BTreeMap<String, String> = serde_json::from_str(&json)?;
        for (path_str, expected_sha1) in expected {
            let path = Path::new(&path_str);
            if !path.is_file() {
                return Err(OrchestratorError::Processor(format!(
                    "Forge processor did not produce expected output {}",
                    path.display()
                )));
            }
            if !expected_sha1.is_empty() {
                let actual = sha1_file_hex(path)?;
                if !actual.eq_ignore_ascii_case(&expected_sha1) {
                    return Err(OrchestratorError::Processor(format!(
                        "Forge processor output {} sha1 mismatch: expected {expected_sha1}, got {actual}",
                        path.display()
                    )));
                }
            }
        }
    }
    let pending_instance = installer_dir.join("pending-instance.json");
    if pending_instance.is_file() {
        fs::rename(&pending_instance, instance_dir.join("instance.json"))?;
    }
    let _ = fs::remove_dir_all(&installer_dir);
    Ok(())
}

/// Installs Forge 1.20.1+ or NeoForge from a downloaded installer jar:
/// extracts `install_profile.json`, `version.json`, `maven/` and `data/` entries,
/// downloads all libraries/assets, executes client processors and writes
/// `instance.json` + `launch-profile.json`.
#[allow(clippy::too_many_arguments)]
pub async fn install_forge_from_installer_jar(
    installer_jar: &Path,
    base_version_json: &str,
    asset_index_json: &str,
    root: &Path,
    distribution: LoaderDistribution,
    asset_base_url: &str,
    downloader: &Downloader,
    runner: &dyn ProcessorRunner,
) -> Result<InstallReport, OrchestratorError> {
    let java_binary = discover_extracted_java(&root.join("runtime"), Some(17))
        .unwrap_or_else(|| PathBuf::from("java"));
    let (report, prepared) = prepare_forge_install_from_installer_jar(
        installer_jar,
        base_version_json,
        asset_index_json,
        root,
        distribution,
        asset_base_url,
        downloader,
        &java_binary,
    )
    .await?;
    if !prepared.pending_processors.is_empty() {
        run_forge_processors(&prepared.pending_processors, runner)?;
        finalize_forge_processors(Path::new(&prepared.instance_dir))?;
    }
    Ok(report)
}

/// Resolves remote manifests and prepares an installation (returning pending
/// Forge/NeoForge processors for host-side isolated execution on Android).
pub async fn resolve_and_install_prepare(
    request: &RemoteInstallRequest,
    downloader: &Downloader,
) -> Result<PreparedInstall, OrchestratorError> {
    resolve_and_install_prepare_with_instance_id(request, downloader, None).await
}

async fn resolve_and_install_prepare_with_instance_id(
    request: &RemoteInstallRequest,
    downloader: &Downloader,
    instance_id: Option<&str>,
) -> Result<PreparedInstall, OrchestratorError> {
    let manifest_json = downloader.fetch_text(&request.manifest_url).await?;
    let manifest = opencore_mojang::MojangVersionManifest::parse(&manifest_json)?;
    let entry = manifest.find(&request.mc_version).ok_or_else(|| {
        OrchestratorError::Invalid(format!(
            "version not found in manifest: {}",
            request.mc_version
        ))
    })?;
    let version_json = downloader.fetch_text(&entry.url).await?;
    let version = MojangVersionJson::parse(&version_json)?;
    version.validate_supported()?;
    let asset_index_ref = version
        .asset_index
        .clone()
        .ok_or_else(|| OrchestratorError::Invalid("version has no assetIndex".to_string()))?;
    let asset_index_json = downloader.fetch_text(&asset_index_ref.url).await?;
    let target = PlatformTarget::android_native();
    let root = Path::new(&request.root);
    let preferred_java = version
        .java_major_version()
        .or_else(|| default_java_major(&request.mc_version));
    let java_binary = request
        .java_binary
        .as_deref()
        .map(PathBuf::from)
        .or_else(|| discover_extracted_java(&root.join("runtime"), preferred_java))
        .unwrap_or_else(|| PathBuf::from("java"));
    let loader = request
        .loader
        .as_deref()
        .unwrap_or("vanilla")
        .to_ascii_lowercase();

    match loader.as_str() {
        "" | "vanilla" | "none" => {
            let mut plan = build_mojang_install_plan(
                &version_json,
                &asset_index_json,
                &target,
                &request.asset_base_url,
            )?;
            if let Some(id) = instance_id {
                plan.id = id.to_string();
            }
            let report = execute_install_plan(&plan, root, downloader).await?;
            Ok(PreparedInstall {
                version_id: report.id,
                working_dir: Path::new(&report.instance_dir)
                    .join(".minecraft")
                    .to_string_lossy()
                    .into_owned(),
                instance_dir: report.instance_dir,
                java_binary: java_binary.to_string_lossy().into_owned(),
                pending_processors: Vec::new(),
            })
        }
        "fabric" => {
            let meta_url = request
                .fabric_meta_url
                .replace("{mc_version}", &request.mc_version);
            let meta_json = downloader.fetch_text(&meta_url).await?;
            let resolved = match &request.loader_version {
                Some(version) => Some(version.clone()),
                None => Some(pick_fabric_loader_version(&meta_json, true)?.version),
            };
            let mut plan = build_fabric_install_plan(
                &request.mc_version,
                resolved.as_deref(),
                &meta_json,
                &version_json,
                &asset_index_json,
                &target,
                &request.asset_base_url,
            )?;
            if let Some(id) = instance_id {
                plan.id = id.to_string();
            }
            let report = execute_install_plan(&plan, root, downloader).await?;
            Ok(PreparedInstall {
                version_id: report.id,
                working_dir: Path::new(&report.instance_dir)
                    .join(".minecraft")
                    .to_string_lossy()
                    .into_owned(),
                instance_dir: report.instance_dir,
                java_binary: java_binary.to_string_lossy().into_owned(),
                pending_processors: Vec::new(),
            })
        }
        "forge" | "neoforge" => {
            let distribution = if loader == "forge" {
                LoaderDistribution::MinecraftForge
            } else {
                LoaderDistribution::NeoForge
            };
            let installer_url = if let Some(explicit) = &request.forge_installer_url {
                explicit.clone()
            } else {
                let resolved_version = match &request.loader_version {
                    Some(version) => version.clone(),
                    None => match distribution {
                        LoaderDistribution::MinecraftForge => {
                            let promos =
                                downloader.fetch_text(&request.forge_promotions_url).await?;
                            parse_forge_promotions(&promos, &request.mc_version)?.ok_or_else(
                                || {
                                    OrchestratorError::Invalid(format!(
                                        "no Forge build found for {}",
                                        request.mc_version
                                    ))
                                },
                            )?
                        }
                        LoaderDistribution::NeoForge => {
                            let listing = downloader
                                .fetch_text(&request.neoforge_versions_url)
                                .await?;
                            pick_neoforge_version_for_mc(&listing, &request.mc_version)?
                                .ok_or_else(|| {
                                    OrchestratorError::Invalid(format!(
                                        "no NeoForge build found for {}",
                                        request.mc_version
                                    ))
                                })?
                        }
                    },
                };
                distribution.installer_url(&request.mc_version, &resolved_version)
            };
            let cache_dir = root.join("cache");
            fs::create_dir_all(&cache_dir)?;
            let installer_jar =
                cache_dir.join(format!("{}-{}-installer.jar", loader, request.mc_version));
            downloader
                .download(DownloadRequest::new(&installer_jar, [installer_url]))
                .await?;
            let (_, prepared) = prepare_forge_install_from_installer_jar_with_id(
                &installer_jar,
                &version_json,
                &asset_index_json,
                root,
                distribution,
                &request.asset_base_url,
                downloader,
                &java_binary,
                instance_id,
            )
            .await?;
            Ok(prepared)
        }
        other => Err(OrchestratorError::Invalid(format!(
            "unknown loader: {other}"
        ))),
    }
}

/// Installs a `.mrpack` completely (base game + loader + mod files + overrides)
/// under the pack's `versionId` instance and returns any pending loader processors.
pub async fn resolve_and_install_mrpack_prepare(
    archive: &Path,
    root: &Path,
    downloader: &Downloader,
) -> Result<PreparedInstall, OrchestratorError> {
    let template = RemoteInstallRequest {
        root: root.to_string_lossy().into_owned(),
        mc_version: String::new(),
        loader: None,
        loader_version: None,
        manifest_url: default_manifest_url(),
        fabric_meta_url: default_fabric_meta_url(),
        asset_base_url: default_asset_base_url(),
        forge_promotions_url: default_forge_promotions_url(),
        neoforge_versions_url: default_neoforge_versions_url(),
        forge_installer_url: None,
        java_binary: None,
    };
    resolve_and_install_mrpack_prepare_with_template(archive, root, downloader, template).await
}

async fn resolve_and_install_mrpack_prepare_with_template(
    archive: &Path,
    root: &Path,
    downloader: &Downloader,
    mut request: RemoteInstallRequest,
) -> Result<PreparedInstall, OrchestratorError> {
    let index = read_mrpack_index(archive)?;
    validate_instance_id(&index.version_id)?;
    let (loader, loader_version) = match &index.loader {
        opencore_mrpack::MrpackLoader::Fabric { version } => ("fabric", version.clone()),
        opencore_mrpack::MrpackLoader::Forge { version } => ("forge", version.clone()),
        opencore_mrpack::MrpackLoader::NeoForge { version } => ("neoforge", version.clone()),
    };
    request.root = root.to_string_lossy().into_owned();
    request.mc_version = index.mc_version.clone();
    request.loader = Some(loader.to_string());
    request.loader_version = Some(loader_version);
    let prepared =
        resolve_and_install_prepare_with_instance_id(&request, downloader, Some(&index.version_id))
            .await?;
    let instance_dir = PathBuf::from(&prepared.instance_dir);
    let game_dir = instance_dir.join(".minecraft");
    apply_mrpack_contents(
        &index,
        archive,
        &game_dir,
        downloader,
        &ExtractOptions::default(),
    )
    .await?;
    let metadata = mrpack_instance_metadata(&index);
    let metadata_json = serde_json::to_string_pretty(&metadata)?;
    if prepared.pending_processors.is_empty() {
        fs::write(instance_dir.join("instance.json"), metadata_json)?;
    } else {
        fs::write(
            instance_dir
                .join(".installer")
                .join("pending-instance.json"),
            metadata_json,
        )?;
    }
    Ok(prepared)
}

/// Resolves remote manifests and installs a vanilla, Fabric, Forge or NeoForge instance.
pub async fn resolve_and_install(
    request: &RemoteInstallRequest,
    downloader: &Downloader,
) -> Result<InstallReport, OrchestratorError> {
    let root = Path::new(&request.root);
    let java_binary = request
        .java_binary
        .as_deref()
        .map(PathBuf::from)
        .or_else(|| discover_extracted_java(&root.join("runtime"), Some(17)))
        .unwrap_or_else(|| PathBuf::from("java"));
    let runner = CommandProcessorRunner { java_binary };
    resolve_and_install_with_runner(request, downloader, &runner).await
}

/// Resolves remote manifests and installs using an injected [`ProcessorRunner`].
pub async fn resolve_and_install_with_runner(
    request: &RemoteInstallRequest,
    downloader: &Downloader,
    runner: &dyn ProcessorRunner,
) -> Result<InstallReport, OrchestratorError> {
    let manifest_json = downloader.fetch_text(&request.manifest_url).await?;
    let manifest = opencore_mojang::MojangVersionManifest::parse(&manifest_json)?;
    let entry = manifest.find(&request.mc_version).ok_or_else(|| {
        OrchestratorError::Invalid(format!(
            "version not found in manifest: {}",
            request.mc_version
        ))
    })?;
    let version_json = downloader.fetch_text(&entry.url).await?;
    let version = MojangVersionJson::parse(&version_json)?;
    version.validate_supported()?;
    let asset_index_ref = version
        .asset_index
        .clone()
        .ok_or_else(|| OrchestratorError::Invalid("version has no assetIndex".to_string()))?;
    let asset_index_json = downloader.fetch_text(&asset_index_ref.url).await?;
    let target = PlatformTarget::android_native();
    let loader = request
        .loader
        .as_deref()
        .unwrap_or("vanilla")
        .to_ascii_lowercase();

    match loader.as_str() {
        "" | "vanilla" | "none" => {
            let plan = build_mojang_install_plan(
                &version_json,
                &asset_index_json,
                &target,
                &request.asset_base_url,
            )?;
            execute_install_plan(&plan, Path::new(&request.root), downloader).await
        }
        "fabric" => {
            let meta_url = request
                .fabric_meta_url
                .replace("{mc_version}", &request.mc_version);
            let meta_json = downloader.fetch_text(&meta_url).await?;
            let resolved = match &request.loader_version {
                Some(version) => Some(version.clone()),
                None => Some(pick_fabric_loader_version(&meta_json, true)?.version),
            };
            let plan = build_fabric_install_plan(
                &request.mc_version,
                resolved.as_deref(),
                &meta_json,
                &version_json,
                &asset_index_json,
                &target,
                &request.asset_base_url,
            )?;
            execute_install_plan(&plan, Path::new(&request.root), downloader).await
        }
        "forge" | "neoforge" => {
            let distribution = if loader == "forge" {
                LoaderDistribution::MinecraftForge
            } else {
                LoaderDistribution::NeoForge
            };
            let installer_url = if let Some(explicit) = &request.forge_installer_url {
                explicit.clone()
            } else {
                let resolved_version = match &request.loader_version {
                    Some(version) => version.clone(),
                    None => match distribution {
                        LoaderDistribution::MinecraftForge => {
                            let promos =
                                downloader.fetch_text(&request.forge_promotions_url).await?;
                            parse_forge_promotions(&promos, &request.mc_version)?.ok_or_else(
                                || {
                                    OrchestratorError::Invalid(format!(
                                        "no Forge build found for {}",
                                        request.mc_version
                                    ))
                                },
                            )?
                        }
                        LoaderDistribution::NeoForge => {
                            let listing = downloader
                                .fetch_text(&request.neoforge_versions_url)
                                .await?;
                            pick_neoforge_version_for_mc(&listing, &request.mc_version)?
                                .ok_or_else(|| {
                                    OrchestratorError::Invalid(format!(
                                        "no NeoForge build found for {}",
                                        request.mc_version
                                    ))
                                })?
                        }
                    },
                };
                distribution.installer_url(&request.mc_version, &resolved_version)
            };
            let root = Path::new(&request.root);
            let cache_dir = root.join("cache");
            fs::create_dir_all(&cache_dir)?;
            let installer_jar =
                cache_dir.join(format!("{}-{}-installer.jar", loader, request.mc_version));
            downloader
                .download(DownloadRequest::new(&installer_jar, [installer_url]))
                .await?;
            install_forge_from_installer_jar(
                &installer_jar,
                &version_json,
                &asset_index_json,
                root,
                distribution,
                &request.asset_base_url,
                downloader,
                runner,
            )
            .await
        }
        other => Err(OrchestratorError::Invalid(format!(
            "unknown loader: {other}"
        ))),
    }
}

/// Compiles a [`LaunchPlan`] from the files persisted by the installer,
/// automatically applying extracted Android runtime packs (JRE, LWJGL, renderer,
/// OpenAL, SDL3, JNA, libjsound) when present under `<runtime_root>/extracted/`.
pub fn prepare_launch(request: &LaunchPrepareRequest) -> Result<LaunchPlan, OrchestratorError> {
    let root = Path::new(&request.root);
    let runtime_root = request
        .runtime_root
        .as_deref()
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("runtime"));
    let scanner = InstanceScanner::new(root);
    let metadata = scanner.load(&request.version_id)?.ok_or_else(|| {
        OrchestratorError::Invalid(format!("instance not found: {}", request.version_id))
    })?;
    let instance_dir = root.join("instances").join(&request.version_id);
    let profile_json = fs::read_to_string(instance_dir.join("launch-profile.json"))?;
    let profile: LaunchProfileFile = serde_json::from_str(&profile_json)?;
    if profile.classpath.is_empty() {
        return Err(OrchestratorError::Invalid(
            "instance launch-profile has an empty classpath".to_string(),
        ));
    }
    let classpath: Vec<String> = profile
        .classpath
        .iter()
        .map(|relative| instance_dir.join(relative).to_string_lossy().into_owned())
        .collect();
    let game_directory = instance_dir.join(".minecraft");
    let preferred_java = profile
        .java_major
        .or_else(|| default_java_major(&metadata.mc_version));
    let java_binary = request
        .java_binary
        .clone()
        .or_else(|| {
            discover_extracted_java(&runtime_root, preferred_java)
                .map(|path| path.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| {
            runtime_root
                .join("jre-21/bin/java")
                .to_string_lossy()
                .into_owned()
        });
    let mut inputs = opencore_launch::LaunchInputs {
        java_binary: java_binary.clone(),
        main_class: profile.main_class,
        classpath,
        jvm_args: profile.jvm_args,
        game_args: profile.game_args,
        game_directory: game_directory.to_string_lossy().into_owned(),
        assets_root: game_directory.join("assets").to_string_lossy().into_owned(),
        assets_index_name: profile.assets_index_name,
        libraries_directory: game_directory
            .join("libraries")
            .to_string_lossy()
            .into_owned(),
        natives_directory: instance_dir.join("natives").to_string_lossy().into_owned(),
        native_library_dir: request.native_library_dir.clone(),
        version_name: request.version_id.clone(),
        version_type: metadata.loader.unwrap_or_else(|| "release".to_string()),
        account: request.account.clone(),
        launcher_name: "opencore".to_string(),
        launcher_version: env!("CARGO_PKG_VERSION").to_string(),
        memory_mb: request.memory_mb,
        resolution: request.resolution,
        extra_jvm_args: request.extra_jvm_args.clone(),
        extra_game_args: request.extra_game_args.clone(),
        extra_env: request.extra_env.clone(),
    };

    let jna_version = profile.classpath.iter().find_map(|entry| {
        let file_name = Path::new(entry).file_name()?.to_str()?;
        let version = file_name.strip_prefix("jna-")?.strip_suffix(".jar")?;
        if !version.starts_with(|ch: char| ch.is_ascii_digit()) {
            return None;
        }
        Some(version.to_string())
    });
    let prefer_lwjgl_34 = mc_version_at_least(&metadata.mc_version, "26.1");
    if let Some(overlay) = discover_android_runtime_overlay(
        &runtime_root,
        Path::new(&java_binary),
        request.renderer.as_deref(),
        request.allow_renderer_fallback,
        jna_version.as_deref(),
        prefer_lwjgl_34,
    ) {
        if let Some(bin_dir) = Path::new(&java_binary).parent() {
            let jre_home = if bin_dir.file_name().and_then(|n| n.to_str()) == Some("bin") {
                bin_dir.parent().unwrap_or(bin_dir)
            } else {
                bin_dir
            };
            inputs
                .extra_env
                .entry("JAVA_HOME".to_string())
                .or_insert_with(|| jre_home.to_string_lossy().into_owned());
        }
        inputs
            .extra_env
            .entry("HOME".to_string())
            .or_insert_with(|| game_directory.to_string_lossy().into_owned());
        let tmp_dir = instance_dir.join("tmp");
        let _ = fs::create_dir_all(&tmp_dir);
        let tmp_dir_str = tmp_dir.to_string_lossy().into_owned();
        inputs
            .extra_env
            .entry("TMPDIR".to_string())
            .or_insert_with(|| tmp_dir_str.clone());
        if !inputs
            .jvm_args
            .iter()
            .chain(inputs.extra_jvm_args.iter())
            .any(|arg| arg.starts_with("-Djava.io.tmpdir="))
        {
            inputs
                .extra_jvm_args
                .push(format!("-Djava.io.tmpdir={tmp_dir_str}"));
        }
        if inputs.memory_mb.is_none() {
            inputs.memory_mb = Some(1024);
        }
        let main_lower = inputs.main_class.to_ascii_lowercase();
        if (main_lower.contains("bootstraplauncher") || main_lower.contains("modlauncher"))
            && !inputs
                .jvm_args
                .iter()
                .chain(inputs.extra_jvm_args.iter())
                .any(|arg| arg.contains("fml.earlyprogresswindow"))
        {
            inputs
                .extra_jvm_args
                .push("-Dfml.earlyprogresswindow=false".to_string());
        }
        apply_android_runtime_overlay(&mut inputs, &overlay);
    }

    Ok(compile_launch_plan(&inputs)?)
}

fn default_java_major(mc_version: &str) -> Option<u32> {
    let mut parts = mc_version.split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    if major > 1 {
        return Some(25);
    }
    let minor: u32 = parts.next()?.parse().ok()?;
    let patch: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    if minor >= 21 || (minor == 20 && patch >= 5) {
        Some(21)
    } else {
        Some(17)
    }
}

fn mc_version_at_least(version: &str, threshold: &str) -> bool {
    fn parts(value: &str) -> Vec<u32> {
        value
            .split(['-', '+'])
            .next()
            .unwrap_or(value)
            .split('.')
            .map(|part| {
                part.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
                    .parse()
                    .unwrap_or(0)
            })
            .collect()
    }
    let left = parts(version);
    let right = parts(threshold);
    for index in 0..left.len().max(right.len()) {
        let a = left.get(index).copied().unwrap_or(0);
        let b = right.get(index).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    true
}

fn discover_extracted_java(runtime_root: &Path, preferred_major: Option<u32>) -> Option<PathBuf> {
    let extracted = runtime_root.join("extracted");
    let order: Vec<&str> = match preferred_major {
        Some(17) => vec!["jre-17", "jre-21", "jre-25"],
        Some(25) => vec!["jre-25", "jre-21", "jre-17"],
        _ => vec!["jre-21", "jre-17", "jre-25"],
    };
    for key in order {
        let jre_home = extracted.join(key);
        let candidate = jre_home.join("bin").join("java");
        if candidate.is_file() {
            return Some(candidate);
        }
        let lib_jli = jre_home.join("lib").join("libjli.so");
        if lib_jli.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Built-in Android renderer matrix: `(renderer_id, extracted_pack_dir)`.
/// Order is the automatic fallback priority when the requested renderer is unavailable.
const RENDERER_PACKS: [(&str, &str); 5] = [
    ("mobileglues", "renderer-mobileglues"),
    ("gl4es", "renderer-gl4es"),
    ("angle", "renderer-angle"),
    ("zink", "renderer-zink"),
    ("turnip", "renderer-turnip"),
];

fn jna_version_key(version: &str) -> Vec<u64> {
    version
        .split('.')
        .map(|part| {
            part.split(|ch: char| !ch.is_ascii_digit())
                .next()
                .and_then(|digits| digits.parse().ok())
                .unwrap_or(0)
        })
        .collect()
}

/// Picks the extracted JNA directory matching the instance's `jna-*.jar`
/// version. When the exact version is not in the manifest, use the nearest
/// available native version (e.g. JNA 5.12.1 uses the compatible 5.13 native 6.x).
fn select_jna_dir(jna_root: &Path, requested: Option<&str>) -> Option<PathBuf> {
    if !jna_root.is_dir() {
        return None;
    }
    let mut versions: Vec<(Vec<u64>, String, PathBuf)> = fs::read_dir(jna_root)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_dir() || !renderer_pack_usable(&path) {
                return None;
            }
            let name = entry.file_name().to_str()?.to_string();
            Some((jna_version_key(&name), name, path))
        })
        .collect();
    versions.sort_by(|left, right| left.0.cmp(&right.0));
    if let Some(requested) = requested {
        if let Some((_, _, path)) = versions.iter().find(|(_, name, _)| name == requested) {
            return Some(path.clone());
        }
        let key = jna_version_key(requested);
        if let Some((_, _, path)) = versions.iter().find(|(version, _, _)| version >= &key) {
            return Some(path.clone());
        }
        if let Some((_, _, path)) = versions.last() {
            return Some(path.clone());
        }
    }
    if renderer_pack_usable(jna_root) {
        return Some(jna_root.to_path_buf());
    }
    versions.last().map(|(_, _, path)| path.clone())
}

fn renderer_pack_usable(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        path.is_file()
            && path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("so"))
    })
}

fn discover_android_runtime_overlay(
    runtime_root: &Path,
    java_binary: &Path,
    requested_renderer: Option<&str>,
    allow_renderer_fallback: bool,
    jna_version: Option<&str>,
    prefer_lwjgl_34: bool,
) -> Option<AndroidRuntimeOverlay> {
    let extracted = runtime_root.join("extracted");
    if !extracted.is_dir() {
        return None;
    }

    let mut lwjgl_jars = Vec::new();
    let mut native_dirs = Vec::new();
    let mut seen_dirs = BTreeSet::new();
    let mut push_dir = |dir: PathBuf| {
        if dir.is_dir() {
            let s = dir.to_string_lossy().into_owned();
            if seen_dirs.insert(s.clone()) {
                native_dirs.push(s);
            }
        }
    };

    // Prefer the LWJGL line matching the instance's Minecraft version (26.1+
    // uses 3.4.x; 1.20.x-1.21.x uses 3.3.x), falling back to the other line.
    let lwjgl_order = if prefer_lwjgl_34 {
        ["lwjgl-3.4", "lwjgl-3.3"]
    } else {
        ["lwjgl-3.3", "lwjgl-3.4"]
    };
    for lwjgl_key in lwjgl_order {
        let dir = extracted.join(lwjgl_key);
        if !dir.is_dir() {
            continue;
        }
        if let Ok(entries) = fs::read_dir(&dir) {
            let mut jars: Vec<String> = entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    if !path.is_file()
                        || !path
                            .extension()
                            .and_then(|ext| ext.to_str())
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
                    {
                        return false;
                    }
                    // Exclude legacy LWJGL2 compatibility jar (`lwjgl-lwjglx.jar`) which
                    // causes JPMS split-package conflicts under Forge/NeoForge ModuleLayer.
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or_default()
                        .to_ascii_lowercase();
                    !name.contains("lwjglx")
                })
                .map(|path| path.to_string_lossy().into_owned())
                .collect();
            jars.sort();
            lwjgl_jars = jars;
        }
        push_dir(dir.join("natives").join("arm64-v8a"));
        push_dir(dir.join("natives").join("x86_64"));
        push_dir(dir);
        break;
    }

    // Renderer matrix selection: requested renderer wins when its extracted pack is
    // usable; otherwise fall back through the built-in matrix when allowed.
    let requested = requested_renderer
        .map(|name| name.trim().to_ascii_lowercase())
        .filter(|name| !name.is_empty());
    let mut renderer_candidates: Vec<(String, PathBuf)> = Vec::new();
    if let Some(req) = requested.as_deref() {
        if let Some((name, pack_dir)) = RENDERER_PACKS.iter().find(|(name, _)| *name == req) {
            renderer_candidates.push(((*name).to_string(), extracted.join(pack_dir)));
        } else {
            // Custom renderer id: accept `<extracted>/<id>` and
            // `<extracted>/renderer-<id>`.
            renderer_candidates.push((req.to_string(), extracted.join(req)));
            renderer_candidates.push((req.to_string(), extracted.join(format!("renderer-{req}"))));
        }
    }
    if requested.is_none() || allow_renderer_fallback {
        for (name, pack_dir) in RENDERER_PACKS {
            let dir = extracted.join(pack_dir);
            if !renderer_candidates
                .iter()
                .any(|(_, existing)| existing == &dir)
            {
                renderer_candidates.push((name.to_string(), dir));
            }
        }
    }
    let mut resolved_renderer: Option<String> = None;
    for (name, dir) in renderer_candidates {
        if renderer_pack_usable(&dir) {
            push_dir(dir);
            resolved_renderer = Some(name);
            break;
        }
    }

    // Add companion native runtime packs.
    for pack_dir in ["openal", "sdl3", "libjsound"] {
        push_dir(extracted.join(pack_dir));
    }
    if let Some(dir) = select_jna_dir(&extracted.join("jna"), jna_version) {
        push_dir(dir);
    }

    // Add JRE native lib dirs if java_binary sits under extracted JRE.
    if let Some(bin_dir) = java_binary.parent() {
        let jre_home = if bin_dir.file_name().and_then(|n| n.to_str()) == Some("bin") {
            bin_dir.parent().unwrap_or(bin_dir)
        } else {
            bin_dir
        };
        push_dir(jre_home.join("lib"));
        push_dir(jre_home.join("lib/server"));
        push_dir(jre_home.join("lib/jli"));
    }

    if lwjgl_jars.is_empty() && native_dirs.is_empty() && resolved_renderer.is_none() {
        return None;
    }
    Some(AndroidRuntimeOverlay {
        lwjgl_jars,
        native_dirs,
        renderer: resolved_renderer,
        renderer_lib: None,
    })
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

    if cache_json.is_file() {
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
    let cached_url = fs::read_to_string(cache_url).ok()?;
    let cached_url = cached_url.trim();
    if !candidates.iter().any(|candidate| candidate == cached_url) {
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

#[cfg(test)]
#[path = "orchestrator_tests.rs"]
mod tests;
