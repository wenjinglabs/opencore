//! Launch plan preparation from installed instance metadata.

mod game_mod;
mod memory;

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use opencore_instance::InstanceScanner;
pub use opencore_java::{default_java_major, discover_extracted_java, mc_version_at_least};
use opencore_launch::{
    apply_android_runtime_overlay, compile_launch_plan, AccountInfo, LaunchPlan, RendererMetadata,
};
use opencore_orchestrator_types::{LaunchProfileFile, OrchestratorError};
pub use opencore_overlay::{
    discover_android_runtime_overlay, discover_android_runtime_overlay_with_options,
    AndroidOverlayOptions,
};
pub use opencore_runtime_packs::{
    ensure_runtime_pack, ensure_runtime_pack_from_sources, ensure_runtime_packs_from_sources,
    RuntimePackEnsureResult,
};

/// JSON request used by the Kotlin shell to compile a launch plan from an installed instance.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchPrepareRequest {
    pub root: String,
    pub version_id: String,
    #[serde(default)]
    pub game_directory: Option<String>,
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
    /// Optional renderer metadata supplied by `Renderer.Custom` (host override).
    #[serde(default)]
    pub renderer_metadata: Option<RendererMetadata>,
    /// Device ABI (e.g. `arm64-v8a`) used to validate renderer requirements.
    #[serde(default)]
    pub platform_abi: Option<String>,
    /// Android API level used to validate renderer requirements.
    #[serde(default)]
    pub android_api: Option<u32>,
}

/// This request carries the game credential and arbitrary host-provided
/// paths/arguments. Keep Debug diagnostic-only and do not change serde/JNI.
impl fmt::Debug for LaunchPrepareRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LaunchPrepareRequest")
            .field("root", &"<redacted>")
            .field("version_id", &"<redacted>")
            .field("game_directory_set", &self.game_directory.is_some())
            .field("account", &self.account)
            .field("native_library_dir", &"<redacted>")
            .field("java_binary_set", &self.java_binary.is_some())
            .field("renderer_set", &self.renderer.is_some())
            .field("allow_renderer_fallback", &self.allow_renderer_fallback)
            .field("runtime_root_set", &self.runtime_root.is_some())
            .field("extra_jvm_args_count", &self.extra_jvm_args.len())
            .field("extra_game_args_count", &self.extra_game_args.len())
            .field("extra_env_count", &self.extra_env.len())
            .field("memory_mb", &self.memory_mb)
            .field("resolution", &self.resolution)
            .field("renderer_metadata_set", &self.renderer_metadata.is_some())
            .field("platform_abi_set", &self.platform_abi.is_some())
            .field("android_api", &self.android_api)
            .finish()
    }
}

fn default_true() -> bool {
    true
}

/// Compiles a [`LaunchPlan`] from the files persisted by the installer,
/// automatically applying extracted Android runtime packs (JRE, LWJGL, renderer,
/// OpenAL, SDL3, JNA, libjsound) when present under `<runtime_root>/extracted/`.
pub fn prepare_launch(request: &LaunchPrepareRequest) -> Result<LaunchPlan, OrchestratorError> {
    prepare(request, None)
}

/// Android can supply a BALANCED device snapshot alongside the usual request.
/// Keep the public Rust request and callers without a snapshot unchanged.
pub fn prepare_android_launch(json: &str) -> Result<LaunchPlan, OrchestratorError> {
    #[derive(Deserialize)]
    struct AndroidLaunch {
        #[serde(flatten)]
        request: LaunchPrepareRequest,
        #[serde(rename = "balancedMemory")]
        memory: Option<memory::DeviceMemory>,
    }
    let input: AndroidLaunch = serde_json::from_str(json)?;
    prepare(&input.request, input.memory)
}

fn prepare(
    request: &LaunchPrepareRequest,
    memory: Option<memory::DeviceMemory>,
) -> Result<LaunchPlan, OrchestratorError> {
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
    let profile: LaunchProfileFile = {
        let profile_json = fs::read_to_string(instance_dir.join("launch-profile.json"))?;
        serde_json::from_str(&profile_json)?
    };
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
    let installed = instance_dir.join(".minecraft");
    let game_directory = request
        .game_directory
        .as_deref()
        .map(Path::new)
        .unwrap_or(&installed);
    if request.game_directory.is_some() {
        if !game_directory.is_absolute() {
            return Err(OrchestratorError::Invalid(
                "gameDirectory must be absolute".into(),
            ));
        }
        fs::create_dir_all(game_directory)?;
    }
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
    let mut extra_jvm_args = request.extra_jvm_args.clone();
    if request.platform_abi.as_deref() == Some("x86_64") {
        extra_jvm_args.push(format!(
            "-Dopencore.startup.loader={}",
            metadata.loader.as_deref().unwrap_or("vanilla")
        ));
    }
    game_mod::activate(
        &mut extra_jvm_args,
        &metadata.mc_version,
        metadata.loader.as_deref(),
        metadata.loader_version.as_deref(),
        request.platform_abi.as_deref(),
        &profile.main_class,
    );
    let mut inputs = opencore_launch::LaunchInputs {
        java_binary: java_binary.clone(),
        main_class: profile.main_class,
        classpath,
        jvm_args: profile.jvm_args,
        game_args: profile.game_args,
        game_directory: game_directory.to_string_lossy().into_owned(),
        assets_root: opencore_instance::asset_pool(
            root,
            &instance_dir,
            &profile.assets_index_name,
        )?
        .unwrap_or_else(|| instance_dir.clone())
        .join(".minecraft/assets")
        .to_string_lossy()
        .into_owned(),
        assets_index_name: profile.assets_index_name,
        libraries_directory: installed.join("libraries").to_string_lossy().into_owned(),
        natives_directory: instance_dir.join("natives").to_string_lossy().into_owned(),
        native_library_dir: request.native_library_dir.clone(),
        version_name: request.version_id.clone(),
        version_type: metadata.loader.unwrap_or_else(|| "release".to_string()),
        account: request.account.clone(),
        launcher_name: "opencore".to_string(),
        launcher_version: env!("CARGO_PKG_VERSION").to_string(),
        memory_mb: request.memory_mb,
        resolution: request.resolution,
        extra_jvm_args,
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
    let prefer_lwjgl_343 = mc_version_at_least(&metadata.mc_version, "26.3");
    let overlay = discover_android_runtime_overlay_with_options(
        &runtime_root,
        Path::new(&java_binary),
        request.renderer.as_deref(),
        request.allow_renderer_fallback,
        jna_version.as_deref(),
        &AndroidOverlayOptions {
            prefer_lwjgl_34,
            prefer_lwjgl_343,
            platform_abi: request.platform_abi.clone(),
            android_api: request.android_api,
            host_renderer_metadata: request.renderer_metadata.clone(),
        },
    );
    if !request.allow_renderer_fallback {
        if let Some(requested) = request.renderer.as_deref() {
            if !overlay
                .as_ref()
                .and_then(|o| o.renderer.as_deref())
                .is_some_and(|actual| actual.eq_ignore_ascii_case(requested.trim()))
            {
                return Err(OrchestratorError::Invalid(format!(
                    "unavailable renderer: {requested}"
                )));
            }
        }
    }
    if let Some(memory) = memory.filter(|_| request.platform_abi.as_deref() == Some("x86_64")) {
        memory.apply(&mut inputs, game_directory);
    }
    if let Some(overlay) = overlay {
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
