//! Minecraft, loader and modpack installation orchestration.

pub mod health;
mod pooled;
mod quilt;

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use opencore_download::{BatchStage, DownloadError, DownloadRequest, Downloader};
use opencore_extract::{apply_mrpack_overrides, extract_zip, ExtractOptions, ExtractReport};
use opencore_instance::InstanceMetadata;
use opencore_java::{default_java_major, discover_extracted_java};
use opencore_loaders::{
    fabric_profile_from_meta, parse_forge_promotions, pick_fabric_loader_version,
    pick_neoforge_version_for_mc, resolve_forge_processors, ForgeInstallProfile,
    LoaderDistribution, ResolvedProcessor,
};
use opencore_mojang::{AssetIndex, MojangVersionJson, PlannedFile, PlatformTarget};
use opencore_mrpack::{sha1_file_hex, MrpackError, MrpackIndex};
use opencore_orchestrator_types::{
    default_asset_base_url, default_fabric_meta_url, default_forge_promotions_url,
    default_manifest_url, default_neoforge_versions_url, LaunchProfileFile, OrchestratorError,
};
pub use opencore_processors::{
    all_outputs_match, finalize_forge_processors, run_forge_processors, CommandProcessorRunner,
    ProcessorRunner,
};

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

/// Android cannot execute a PATH command. Resolve the required runtime before
/// handing the processor batch to the service that loads libjvm in-process.
pub async fn ensure_android_processor_java(
    prepared: &mut PreparedInstall,
    root: &Path,
    sources: &[String],
    downloader: &Downloader,
) -> Result<(), OrchestratorError> {
    if prepared.pending_processors.is_empty() {
        return Ok(());
    }
    let dir = Path::new(&prepared.instance_dir);
    let profile: LaunchProfileFile =
        serde_json::from_slice(&fs::read(dir.join("launch-profile.json"))?)?;
    let metadata: InstanceMetadata =
        serde_json::from_slice(&fs::read(dir.join(".installer/pending-instance.json"))?)?;
    let major = profile
        .java_major
        .or_else(|| default_java_major(&metadata.mc_version))
        .ok_or_else(|| OrchestratorError::Invalid("unknown processor Java version".into()))?;
    let key = format!("jre-{major}");
    let runtime = root.join("runtime");
    let home = runtime.join("extracted").join(&key);
    let usable = || {
        ["lib/server/libjvm.so", "lib/libjvm.so"]
            .iter()
            .any(|lib| home.join(lib).is_file())
    };
    if !usable() || !sources.is_empty() || runtime.join("packs.json").is_file() {
        opencore_runtime_packs::ensure_runtime_pack_from_sources(
            &runtime,
            &key,
            sources,
            Some(&runtime.join("packs.json")),
            downloader,
        )
        .await?;
    }
    if !usable() {
        return Err(OrchestratorError::Processor(format!(
            "{key} is missing libjvm.so"
        )));
    }
    prepared.java_binary = home.join("bin/java").to_string_lossy().into_owned();
    Ok(())
}

fn validate_instance_id(id: &str) -> Result<(), OrchestratorError> {
    if id.trim().is_empty()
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
    let plan = build_mojang_install_plan(version_json, asset_index_json, target, asset_base_url)?;
    let profile = fabric_profile_from_meta(mc_version, loader_version, fabric_meta_json)?;
    let loader_version = profile
        .id
        .trim_start_matches("fabric-loader-")
        .trim_end_matches(&format!("-{mc_version}"))
        .to_string();
    merge_knot(plan, profile, "fabric", loader_version, target)
}

async fn knot_plan(
    request: &RemoteInstallRequest,
    downloader: &Downloader,
    loader: &str,
    version_json: &str,
    asset_index_json: &str,
    target: &PlatformTarget,
) -> Result<InstanceInstallPlan, OrchestratorError> {
    let game = &request.mc_version;
    if loader == "quilt" {
        let (version, profile) =
            quilt::profile(downloader, game, request.loader_version.as_deref(), target).await?;
        let base = build_mojang_install_plan(
            version_json,
            asset_index_json,
            target,
            &request.asset_base_url,
        )?;
        return merge_knot(base, profile, loader, version, target);
    }
    let meta_url = request.fabric_meta_url.replace("{mc_version}", game);
    let meta = downloader.fetch_text(&meta_url).await?;
    let resolved = match &request.loader_version {
        Some(version) => version.clone(),
        None => pick_fabric_loader_version(&meta, true)?.version,
    };
    build_fabric_install_plan(
        game,
        Some(&resolved),
        &meta,
        version_json,
        asset_index_json,
        target,
        &request.asset_base_url,
    )
}

fn merge_knot(
    mut plan: InstanceInstallPlan,
    profile: opencore_loaders::LoaderProfile,
    loader: &str,
    loader_version: String,
    target: &PlatformTarget,
) -> Result<InstanceInstallPlan, OrchestratorError> {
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
    plan.id = profile.id;
    plan.loader = Some(loader.to_string());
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
    let report = install_files(plan, root, downloader, true).await?;
    publish_instance(Path::new(&report.instance_dir), &plan_metadata(plan), false)?;
    Ok(report)
}

fn plan_metadata(plan: &InstanceInstallPlan) -> InstanceMetadata {
    InstanceMetadata {
        id: plan.id.clone(),
        name: plan.id.clone(),
        mc_version: plan.mc_version.clone(),
        loader: plan.loader.clone(),
        loader_version: plan.loader_version.clone(),
    }
}

// The scanner treats instance.json as a commit record. Publish it last, after
// the profile, mods, overrides and (when needed) processor outputs are ready.
fn publish_instance(
    dir: &Path,
    metadata: &InstanceMetadata,
    pending: bool,
) -> Result<(), OrchestratorError> {
    let name = if pending {
        ".installer/pending-instance.json"
    } else {
        "instance.json"
    };
    let tmp = dir.join("instance.json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(metadata)?)?;
    fs::rename(tmp, dir.join(name))?;
    Ok(())
}

// Hide an old commit record before a repair starts modifying live files.
// Retain all game data and partial downloads for the next attempt.
fn begin_install(dir: &Path) -> std::io::Result<()> {
    let previous = dir.join("instance.json");
    if previous.is_file() {
        fs::rename(previous, dir.join("instance.json.tmp"))?;
    }
    Ok(())
}

fn sibling_instances(root: &Path, id: &str) -> Vec<PathBuf> {
    fs::read_dir(root.join("instances"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name() != id && e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .filter(|dir| dir.join("instance.json").is_file())
        .filter_map(|dir| dir.canonicalize().ok())
        .take(12)
        .collect()
}

// Only reuse immutable game inputs with a manifest digest. Copy instead of
// linking: a later loader, pack override or local edit must stay isolated.
fn reuse_game_file(file: &PlannedFile, roots: &[PathBuf], dest: &Path) -> bool {
    let (Some(hash), Some(size)) = (&file.sha1, file.size) else {
        return false;
    };
    let relative = Path::new(&file.path);
    if hash.len() != 40
        || ![
            ".minecraft/assets",
            ".minecraft/versions",
            ".minecraft/libraries",
        ]
        .iter()
        .any(|dir| relative.starts_with(dir))
        || relative
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return false;
    }
    for root in roots {
        let path = root.join(relative);
        if !fs::symlink_metadata(&path).is_ok_and(|m| m.is_file() && m.len() == size)
            || !path.canonicalize().is_ok_and(|p| p.starts_with(root))
        {
            continue;
        }
        let Some(parent) = dest.parent() else {
            return false;
        };
        if fs::create_dir_all(parent).is_err() {
            return false;
        }
        let Ok(mut copy) = File::create_new(dest) else {
            return false;
        };
        let copied = File::open(path)
            .and_then(|source| opencore_mrpack::copy_with_sha1(source.take(size), &mut copy));
        drop(copy);
        if copied.is_ok_and(|(n, actual)| n == size && actual.eq_ignore_ascii_case(hash)) {
            let _ = opencore_download::set_readonly_0444(dest);
            return true;
        }
        let _ = fs::remove_file(dest);
    }
    false
}

// Installer filenames are shared by different loader builds for one game
// version. Only reuse a jar when the exact Maven release confirms its digest.
async fn fetch_installer(
    downloader: &Downloader,
    url: String,
    jar: &Path,
) -> Result<(), DownloadError> {
    let official = [
        LoaderDistribution::MinecraftForge,
        LoaderDistribution::NeoForge,
    ]
    .iter()
    .any(|d| url.starts_with(d.maven_base()));
    let mut request = DownloadRequest::new(jar, [url.clone()]);
    if official && jar.is_file() {
        if let Ok(text) = downloader.fetch_text(&format!("{url}.sha1")).await {
            let hash = text.trim();
            if hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                if sha1_file_hex(jar).is_ok_and(|actual| actual.eq_ignore_ascii_case(hash)) {
                    return Ok(());
                }
                request = request.with_sha1(hash.to_string());
            }
        }
    }
    downloader.download(request).await?;
    Ok(())
}

async fn install_files(
    plan: &InstanceInstallPlan,
    root: &Path,
    downloader: &Downloader,
    allow_pool: bool,
) -> Result<InstallReport, OrchestratorError> {
    validate_instance_id(&plan.id)?;
    let instance_dir = root.join("instances").join(&plan.id);
    begin_install(&instance_dir)?;
    fs::create_dir_all(instance_dir.join("natives"))?;
    fs::create_dir_all(instance_dir.join(".minecraft"))?;

    let siblings = sibling_instances(root, &plan.id);
    let shared = if allow_pool {
        pooled::Shared::find(
            root,
            &instance_dir,
            &siblings,
            &plan.launch_profile.assets_index_name,
            &plan.files,
        )
    } else {
        None
    };
    let mut requests = Vec::with_capacity(plan.files.len().min(256));
    let mut skipped_files = 0usize;
    let mut skipped_bytes = 0u64;
    for file in &plan.files {
        if shared.as_ref().is_some_and(|pool| pool.covers(file)) {
            skipped_files += 1;
            skipped_bytes += file.size.unwrap_or_default();
            continue;
        }
        let destination = instance_dir.join(&file.path);
        let metadata = fs::metadata(&destination).ok();
        if let Some(meta) = metadata.as_ref().filter(|meta| meta.is_file()) {
            let size_ok = file.size.is_none_or(|expected| meta.len() == expected);
            if file.url.is_empty()
                || (size_ok
                    && match &file.sha1 {
                        Some(expected) => sha1_file_hex(&destination)
                            .is_ok_and(|actual| actual.eq_ignore_ascii_case(expected)),
                        None => file.size.is_some(),
                    })
            {
                skipped_files += 1;
                skipped_bytes += meta.len();
                continue;
            }
        }
        if file.url.is_empty() {
            continue;
        }
        if !siblings.is_empty()
            && metadata.is_none()
            && reuse_game_file(file, &siblings, &destination)
        {
            skipped_files += 1;
            skipped_bytes += file.size.unwrap_or(0);
            // Discard stale network partials only after the replacement passed validation.
            let mut part = destination.as_os_str().to_owned();
            part.push(".part");
            let _ = fs::remove_file(PathBuf::from(part));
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
    let downloaded = skipped_files + requests.len();
    let bytes = skipped_bytes + downloader.download_batch(requests, 2).await?;
    if let Some(set) = shared {
        set.commit(root, &instance_dir)?;
    }

    fs::write(
        instance_dir.join("launch-profile.json"),
        serde_json::to_vec_pretty(&plan.launch_profile)?,
    )?;
    health::record(root, &instance_dir, plan)?;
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
    let declared = index_file.size();
    // Do not trust a compressed entry to end at its advertised size.
    let mut json = String::with_capacity(declared.min(4 * 1024 * 1024) as usize);
    let actual = index_file
        .by_ref()
        .take(declared.saturating_add(1))
        .read_to_string(&mut json)?;
    if actual as u64 != declared {
        return Err(OrchestratorError::Invalid(
            "invalid mrpack index length".into(),
        ));
    }
    Ok(MrpackIndex::parse(&json)?)
}

/// Installs a Modrinth `.mrpack`: downloads SHA-1 verified files, applies overrides
/// and writes instance metadata.
async fn apply_mrpack_contents(
    index: MrpackIndex,
    archive: &Path,
    root: &Path,
    downloader: &Downloader,
    extract_options: &ExtractOptions,
) -> Result<(usize, u64, ExtractReport), OrchestratorError> {
    health::exclude_pack_files(root, archive, &index)?;
    let game_dir = &root
        .join("instances")
        .join(&index.version_id)
        .join(".minecraft");
    fs::create_dir_all(game_dir)?;
    let requests = index.into_missing_requests(game_dir);
    let download_count = requests.len();
    let bytes = downloader
        .download_stage(BatchStage::Pack, requests, 2)
        .await?;
    downloader.set_stage(BatchStage::Extracting);
    let overrides = apply_mrpack_overrides(archive, game_dir, extract_options)?;
    Ok((download_count, bytes, overrides))
}

fn mrpack_instance_metadata(index: &MrpackIndex) -> InstanceMetadata {
    let (loader, loader_version) = (index.loader.kind(), index.loader.version().to_string());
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
    begin_install(&instance_dir)?;
    let metadata = mrpack_instance_metadata(&index);
    let (download_count, bytes, overrides) =
        apply_mrpack_contents(index, archive, root, downloader, extract_options).await?;
    publish_instance(&instance_dir, &metadata, false)?;

    Ok(InstallReport {
        id: metadata.id,
        instance_dir: instance_dir.to_string_lossy().into_owned(),
        files: download_count + overrides.files,
        bytes: bytes + overrides.bytes,
    })
}

/// Runs resolved Forge/NeoForge client processors, skipping steps whose
/// declared outputs already match their expected SHA-1, and verifies outputs
/// after each processor completes.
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
        true,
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
    allow_pool: bool,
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
    validate_instance_id(&plan.id)?;
    begin_install(&instance_dir)?;
    let installer_extract_dir = instance_dir.join(".installer");
    let libraries_dir = instance_dir.join(".minecraft").join("libraries");
    extract_zip(
        installer_jar,
        &installer_extract_dir,
        &ExtractOptions::default(),
    )?;
    // Copy bundled `maven/**` jars (e.g. universal/fmlcore/fmlloader) before downloading.
    copy_dir_recursive(&installer_extract_dir.join("maven"), &libraries_dir)?;

    let report = install_files(&plan, root, downloader, allow_pool).await?;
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
        fs::write(
            installer_extract_dir.join("expected-outputs.json"),
            serde_json::to_string_pretty(&expected_outputs)?,
        )?;
    }

    if instance_id.is_none() {
        publish_instance(&instance_dir, &plan_metadata(&plan), !pending.is_empty())?;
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
    resolve_and_install_prepare_with_instance_id(request, downloader, None, true).await
}

async fn resolve_and_install_prepare_with_instance_id(
    request: &RemoteInstallRequest,
    downloader: &Downloader,
    instance_id: Option<&str>,
    allow_pool: bool,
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
            let report = if instance_id.is_some() {
                install_files(&plan, root, downloader, allow_pool).await?
            } else {
                execute_install_plan(&plan, root, downloader).await?
            };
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
        "fabric" | "quilt" => {
            let mut plan = knot_plan(
                request,
                downloader,
                &loader,
                &version_json,
                &asset_index_json,
                &target,
            )
            .await?;
            if let Some(id) = instance_id {
                plan.id = id.to_string();
            }
            let report = if instance_id.is_some() {
                install_files(&plan, root, downloader, allow_pool).await?
            } else {
                execute_install_plan(&plan, root, downloader).await?
            };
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
            fetch_installer(downloader, installer_url, &installer_jar).await?;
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
                allow_pool,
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
    resolve_and_install_mrpack_prepare_with_options(archive, root, downloader, None, None).await
}

pub async fn resolve_and_install_mrpack_prepare_with_template(
    archive: &Path,
    root: &Path,
    downloader: &Downloader,
    request: RemoteInstallRequest,
) -> Result<PreparedInstall, OrchestratorError> {
    resolve_and_install_mrpack_prepare_with_options(archive, root, downloader, Some(request), None)
        .await
}

/// Keep the original archive intact when a host needs its own collision-free instance ID.
pub async fn resolve_and_install_mrpack_prepare_with_options(
    archive: &Path,
    root: &Path,
    downloader: &Downloader,
    template: Option<RemoteInstallRequest>,
    instance_id: Option<&str>,
) -> Result<PreparedInstall, OrchestratorError> {
    let mut index = read_mrpack_index(archive)?;
    if let Some(id) = instance_id {
        index.version_id = id.to_owned();
    }
    validate_instance_id(&index.version_id)?;
    let mut request = template.unwrap_or_else(|| RemoteInstallRequest {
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
    });
    let (loader, loader_version) = (index.loader.kind(), index.loader.version().to_string());
    request.root = root.to_string_lossy().into_owned();
    request.mc_version = index.mc_version.clone();
    request.loader = Some(loader.to_string());
    request.loader_version = Some(loader_version);
    let prepared = resolve_and_install_prepare_with_instance_id(
        &request,
        downloader,
        Some(&index.version_id),
        pooled::allowed(archive, &index)?,
    )
    .await?;
    let instance_dir = PathBuf::from(&prepared.instance_dir);
    let metadata = mrpack_instance_metadata(&index);
    apply_mrpack_contents(index, archive, root, downloader, &ExtractOptions::default()).await?;
    publish_instance(
        &instance_dir,
        &metadata,
        !prepared.pending_processors.is_empty(),
    )?;
    Ok(prepared)
}

/// Resolves remote manifests and installs a vanilla, Fabric, Quilt, Forge or NeoForge instance.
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
        "fabric" | "quilt" => {
            let plan = knot_plan(
                request,
                downloader,
                &loader,
                &version_json,
                &asset_index_json,
                &target,
            )
            .await?;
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
            fetch_installer(downloader, installer_url, &installer_jar).await?;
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

#[cfg(test)]
mod reuse_tests {
    use super::*;

    #[test]
    fn copies_only_verified_game_inputs_and_preserves_existing_files() {
        let dir = std::env::temp_dir().join(format!(
            "oc-reuse-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let roots = [dir.canonicalize().unwrap()];
        let mut file = PlannedFile {
            path: ".minecraft/libraries/library.jar".into(),
            url: "https://example.org/library.jar".into(),
            sha1: None,
            size: Some(4),
        };
        let source = dir.join(&file.path);
        let dest = dir.join("out/library.jar");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, "good").unwrap();
        assert!(!reuse_game_file(&file, &roots, &dest));
        file.sha1 = Some(sha1_file_hex(&source).unwrap());
        fs::write(&source, "evil").unwrap();
        assert!(!reuse_game_file(&file, &roots, &dest));
        assert!(!dest.exists());
        fs::write(&source, "good").unwrap();
        assert!(reuse_game_file(&file, &roots, &dest));
        assert!(!reuse_game_file(&file, &roots, &dest));
        fs::write(&source, "edit").unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"good");
        file.path = ".minecraft/saves/level.dat".into();
        let save = dir.join(&file.path);
        fs::create_dir_all(save.parent().unwrap()).unwrap();
        fs::write(save, "good").unwrap();
        assert!(!reuse_game_file(&file, &roots, &dir.join("save")));
        fs::remove_dir_all(dir).unwrap();
    }
}
