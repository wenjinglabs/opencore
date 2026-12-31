//! Pure deterministic LaunchPlan compiler for modern Minecraft (1.20.1+).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum LaunchPlanError {
    #[error("missing required field: {0}")]
    MissingField(&'static str),
    #[error("unresolved placeholder: {0}")]
    UnresolvedPlaceholder(String),
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountInfo {
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    /// Mojang `--userType` value, e.g. `legacy` (offline) or `msa`.
    pub account_type: String,
}

/// Diagnostic formatting is intentionally non-secret. Serialization remains
/// the launch protocol; callers must never use serialized payloads as logs.
impl fmt::Debug for AccountInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let account_type = match self.account_type.as_str() {
            "legacy" => "legacy",
            "msa" => "msa",
            _ => "<redacted>",
        };
        f.debug_struct("AccountInfo")
            .field("username", &"<redacted>")
            .field("uuid", &"<redacted>")
            .field("access_token", &"<redacted>")
            .field("account_type", &account_type)
            .finish()
    }
}

impl AccountInfo {
    pub fn offline(username: &str, uuid: &str) -> Self {
        Self {
            username: username.to_string(),
            uuid: uuid.to_string(),
            access_token: "0".to_string(),
            account_type: "legacy".to_string(),
        }
    }
}

/// All inputs required to compile a launch plan. This struct is plain data:
/// compilation performs no filesystem or network access.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchInputs {
    pub java_binary: String,
    pub main_class: String,
    pub classpath: Vec<String>,
    /// JVM argument templates (e.g. from `version.json` `arguments.jvm`).
    pub jvm_args: Vec<String>,
    /// Game argument templates (e.g. from `version.json` `arguments.game`).
    pub game_args: Vec<String>,
    pub game_directory: String,
    pub assets_root: String,
    pub assets_index_name: String,
    pub libraries_directory: String,
    pub natives_directory: String,
    /// Android app native library directory (contains `libopencore.so` and TTS shim).
    pub native_library_dir: String,
    pub version_name: String,
    pub version_type: String,
    pub account: AccountInfo,
    pub launcher_name: String,
    pub launcher_version: String,
    pub memory_mb: Option<u32>,
    pub resolution: Option<(u32, u32)>,
    pub extra_jvm_args: Vec<String>,
    pub extra_game_args: Vec<String>,
    pub extra_env: BTreeMap<String, String>,
}

/// Diagnostic-only allowlist. JVM/game arguments and environment keys may
/// contain credentials in any position; paths and identities are private.
impl fmt::Debug for LaunchInputs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LaunchInputs")
            .field("java_binary", &"<redacted>")
            .field("main_class", &"<redacted>")
            .field("classpath_count", &self.classpath.len())
            .field("jvm_args_count", &self.jvm_args.len())
            .field("game_args_count", &self.game_args.len())
            .field("game_directory", &"<redacted>")
            .field("assets_root", &"<redacted>")
            .field("assets_index_name", &"<redacted>")
            .field("libraries_directory", &"<redacted>")
            .field("natives_directory", &"<redacted>")
            .field("native_library_dir", &"<redacted>")
            .field("version_name", &"<redacted>")
            .field("version_type", &"<redacted>")
            .field("account", &self.account)
            .field("launcher_name", &"<redacted>")
            .field("launcher_version", &"<redacted>")
            .field("memory_mb", &self.memory_mb)
            .field("resolution", &self.resolution)
            .field("extra_jvm_args_count", &self.extra_jvm_args.len())
            .field("extra_game_args_count", &self.extra_game_args.len())
            .field("extra_env_count", &self.extra_env.len())
            .finish()
    }
}

/// Fully expanded, deterministic launch plan ready to spawn a JVM.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchPlan {
    pub java_binary: String,
    pub main_class: String,
    pub classpath: Vec<String>,
    pub classpath_arg: String,
    pub game_directory: String,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub ld_library_path: String,
}

/// Arguments are fully expanded at this boundary and include the actual
/// game-session credential. Debug only a safe structural summary.
impl fmt::Debug for LaunchPlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LaunchPlan")
            .field("java_binary", &"<redacted>")
            .field("main_class", &"<redacted>")
            .field("classpath_count", &self.classpath.len())
            .field("classpath_arg", &"<redacted>")
            .field("game_directory", &"<redacted>")
            .field("jvm_args_count", &self.jvm_args.len())
            .field("game_args_count", &self.game_args.len())
            .field("env_count", &self.env.len())
            .field("ld_library_path", &"<redacted>")
            .finish()
    }
}

/// Compiles [`LaunchInputs`] into a [`LaunchPlan`] (pure function).
///
/// Guarantees:
/// - all `${placeholder}` tokens are expanded or rejected;
/// - `-Djna.library.path` contains `native_library_dir`;
/// - `env["LD_LIBRARY_PATH"]` contains both `native_library_dir` and `natives_directory`.
pub fn compile_launch_plan(inputs: &LaunchInputs) -> Result<LaunchPlan, LaunchPlanError> {
    if inputs.java_binary.trim().is_empty() {
        return Err(LaunchPlanError::MissingField("java_binary"));
    }
    if inputs.main_class.trim().is_empty() {
        return Err(LaunchPlanError::MissingField("main_class"));
    }
    if inputs.classpath.is_empty() || inputs.classpath.iter().any(|entry| entry.trim().is_empty()) {
        return Err(LaunchPlanError::MissingField("classpath"));
    }

    let classpath_arg = inputs.classpath.join(":");
    let mut vars: BTreeMap<&str, &str> = BTreeMap::new();
    vars.insert("auth_player_name", inputs.account.username.as_str());
    vars.insert("auth_uuid", inputs.account.uuid.as_str());
    vars.insert("auth_access_token", inputs.account.access_token.as_str());
    vars.insert("auth_session", inputs.account.access_token.as_str());
    vars.insert("user_type", inputs.account.account_type.as_str());
    vars.insert("user_properties", "{}");
    vars.insert("clientid", "");
    vars.insert("auth_xuid", "");
    vars.insert("version_name", inputs.version_name.as_str());
    vars.insert("version_type", inputs.version_type.as_str());
    vars.insert("game_directory", inputs.game_directory.as_str());
    vars.insert("assets_root", inputs.assets_root.as_str());
    vars.insert("assets_index_name", inputs.assets_index_name.as_str());
    vars.insert("natives_directory", inputs.natives_directory.as_str());
    vars.insert("launcher_name", inputs.launcher_name.as_str());
    vars.insert("launcher_version", inputs.launcher_version.as_str());
    vars.insert("classpath", classpath_arg.as_str());
    vars.insert("classpath_separator", ":");
    vars.insert("library_directory", inputs.libraries_directory.as_str());
    let (width, height) = inputs
        .resolution
        .map(|(width, height)| (width.to_string(), height.to_string()))
        .unwrap_or_default();
    vars.insert("resolution_width", width.as_str());
    vars.insert("resolution_height", height.as_str());

    let mut jvm_args = Vec::new();
    let has_explicit_max = inputs
        .jvm_args
        .iter()
        .chain(inputs.extra_jvm_args.iter())
        .any(|arg| arg.starts_with("-Xmx") || arg.starts_with("-XX:MaxHeapSize="));
    if let Some(memory_mb) = inputs.memory_mb {
        if !has_explicit_max {
            jvm_args.push(format!("-Xmx{memory_mb}m"));
        }
    }
    for template in &inputs.jvm_args {
        jvm_args.push(expand_placeholders(template, &vars)?);
    }
    for template in &inputs.extra_jvm_args {
        jvm_args.push(expand_placeholders(template, &vars)?);
    }
    consolidate_colon_property(&mut jvm_args, "-Djava.library.path=");
    consolidate_colon_property(&mut jvm_args, "-Djna.library.path=");
    consolidate_colon_property(&mut jvm_args, "-Dorg.lwjgl.librarypath=");
    ensure_jna_library_path(&mut jvm_args, &inputs.native_library_dir);

    let mut game_args = Vec::with_capacity(inputs.game_args.len() + inputs.extra_game_args.len());
    for template in &inputs.game_args {
        game_args.push(expand_placeholders(template, &vars)?);
    }
    for template in &inputs.extra_game_args {
        game_args.push(expand_placeholders(template, &vars)?);
    }

    let mut env = inputs.extra_env.clone();
    let existing_ld = env.remove("LD_LIBRARY_PATH").unwrap_or_default();
    let mut seen = BTreeSet::new();
    let mut ld_entries = Vec::new();
    for entry in std::iter::once(inputs.native_library_dir.as_str())
        .chain(std::iter::once(inputs.natives_directory.as_str()))
        .chain(existing_ld.split(':'))
    {
        if !entry.is_empty() && seen.insert(entry.to_string()) {
            ld_entries.push(entry.to_string());
        }
    }
    let ld_library_path = ld_entries.join(":");
    env.insert("LD_LIBRARY_PATH".to_string(), ld_library_path.clone());

    Ok(LaunchPlan {
        java_binary: inputs.java_binary.clone(),
        main_class: inputs.main_class.clone(),
        classpath: inputs.classpath.clone(),
        classpath_arg,
        game_directory: inputs.game_directory.clone(),
        jvm_args,
        game_args,
        env,
        ld_library_path,
    })
}

fn expand_placeholders(
    template: &str,
    vars: &BTreeMap<&str, &str>,
) -> Result<String, LaunchPlanError> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find('}') else {
            return Err(LaunchPlanError::UnresolvedPlaceholder(template.to_string()));
        };
        let key = &after[..end];
        let Some(value) = vars.get(key) else {
            return Err(LaunchPlanError::UnresolvedPlaceholder(format!(
                "${{{key}}}"
            )));
        };
        out.push_str(value);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn ensure_jna_library_path(jvm_args: &mut Vec<String>, native_library_dir: &str) {
    merge_colon_property(jvm_args, "-Djna.library.path=", &[native_library_dir]);
}

/// Declarative runtime-pack metadata for renderer plugins.
///
/// Third-party renderers can advertise their OpenGL library name, environment
/// flags, supported ABIs, Android API range and LWJGL version range either in
/// the runtime manifest (`packs.json` / `renderer/<id>/...` flat entries) or
/// directly from `Renderer.Custom` via [`LaunchPrepareRequest`].
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RendererMetadata {
    /// OpenGL library filename loaded by LWJGL (`-Dorg.lwjgl.opengl.libname`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
    /// Extra environment variables injected when this renderer is selected.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    /// Supported Android ABIs (e.g. `["arm64-v8a"]`). Empty means any ABI.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub abis: Vec<String>,
    /// Minimum Android API level. `None` means no minimum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_api: Option<u32>,
    /// Maximum Android API level. `None` means no maximum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_api: Option<u32>,
    /// Minimum LWJGL version (numeric dotted, e.g. `"3.3"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_lwjgl: Option<String>,
    /// Maximum LWJGL version (numeric dotted, e.g. `"3.4"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_lwjgl: Option<String>,
}

/// A custom renderer can provide arbitrary environment keys and values;
/// do not expose them or host-provided strings through Debug.
impl fmt::Debug for RendererMetadata {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RendererMetadata")
            .field("library_set", &self.library.is_some())
            .field("env_count", &self.env.len())
            .field("abi_count", &self.abis.len())
            .field("min_api", &self.min_api)
            .field("max_api", &self.max_api)
            .field("min_lwjgl_set", &self.min_lwjgl.is_some())
            .field("max_lwjgl_set", &self.max_lwjgl.is_some())
            .finish()
    }
}

impl RendererMetadata {
    pub fn is_empty(&self) -> bool {
        self.library.as_deref().is_none_or(str::is_empty)
            && self.env.is_empty()
            && self.abis.is_empty()
            && self.min_api.is_none()
            && self.max_api.is_none()
            && self.min_lwjgl.as_deref().is_none_or(str::is_empty)
            && self.max_lwjgl.as_deref().is_none_or(str::is_empty)
    }

    /// Combines manifest metadata with a host-provided override; non-empty
    /// override fields win while environment variables merge key-by-key.
    pub fn merged_with(&self, override_meta: &RendererMetadata) -> Self {
        let mut out = self.clone();
        if let Some(library) = override_meta.library.as_deref().filter(|v| !v.is_empty()) {
            out.library = Some(library.to_string());
        }
        for (key, value) in &override_meta.env {
            out.env.insert(key.clone(), value.clone());
        }
        if !override_meta.abis.is_empty() {
            out.abis = override_meta.abis.clone();
        }
        if override_meta.min_api.is_some() {
            out.min_api = override_meta.min_api;
        }
        if override_meta.max_api.is_some() {
            out.max_api = override_meta.max_api;
        }
        if let Some(value) = override_meta.min_lwjgl.as_deref().filter(|v| !v.is_empty()) {
            out.min_lwjgl = Some(value.to_string());
        }
        if let Some(value) = override_meta.max_lwjgl.as_deref().filter(|v| !v.is_empty()) {
            out.max_lwjgl = Some(value.to_string());
        }
        out
    }

    /// Returns `Some(reason)` when this renderer cannot run on the given
    /// platform / LWJGL version.
    pub fn incompatibility(
        &self,
        abi: Option<&str>,
        android_api: Option<u32>,
        lwjgl_version: Option<&str>,
    ) -> Option<String> {
        if !self.abis.is_empty() {
            if let Some(abi) = abi.map(normalize_abi).filter(|v| !v.is_empty()) {
                if !self
                    .abis
                    .iter()
                    .any(|candidate| normalize_abi(candidate) == abi)
                {
                    return Some(format!("ABI {abi} not supported by renderer"));
                }
            }
        }
        if let (Some(min), Some(api)) = (self.min_api, android_api) {
            if api < min {
                return Some(format!("Android API {api} < required {min}"));
            }
        }
        if let (Some(max), Some(api)) = (self.max_api, android_api) {
            if api > max {
                return Some(format!("Android API {api} > supported {max}"));
            }
        }
        if let Some(current) = lwjgl_version.filter(|v| !v.is_empty()) {
            if let Some(min) = self.min_lwjgl.as_deref().filter(|v| !v.is_empty()) {
                if !version_at_least(current, min) {
                    return Some(format!("LWJGL {current} < required {min}"));
                }
            }
            if let Some(max) = self.max_lwjgl.as_deref().filter(|v| !v.is_empty()) {
                if !version_within_max_series(current, max) {
                    return Some(format!("LWJGL {current} > supported {max}"));
                }
            }
        }
        None
    }
}

fn normalize_abi(value: &str) -> String {
    let lowered = value.trim().to_ascii_lowercase();
    match lowered.as_str() {
        "arm64" | "aarch64" | "arm64-v8a" => "arm64-v8a".to_string(),
        "x64" | "x86-64" | "x86_64" => "x86_64".to_string(),
        _ => lowered,
    }
}

fn version_key(value: &str) -> Vec<u64> {
    value
        .trim()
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

fn version_at_least(current: &str, minimum: &str) -> bool {
    let current = version_key(current);
    let minimum = version_key(minimum);
    let len = current.len().max(minimum.len());
    for index in 0..len {
        let left = current.get(index).copied().unwrap_or(0);
        let right = minimum.get(index).copied().unwrap_or(0);
        if left != right {
            return left > right;
        }
    }
    true
}

/// `maximum` with fewer components acts as a series bound: `3.4` accepts any
/// `3.4.x`, while `3.4.2` also caps the patch component.
fn version_within_max_series(current: &str, maximum: &str) -> bool {
    let current = version_key(current);
    let maximum = version_key(maximum);
    let len = maximum.len().max(1);
    for index in 0..len {
        let left = current.get(index).copied().unwrap_or(0);
        let right = maximum.get(index).copied().unwrap_or(0);
        if left != right {
            return left < right;
        }
    }
    true
}

/// Android runtime overlay applied to [`LaunchInputs`] before compilation.
///
/// Replaces desktop Linux LWJGL jars/natives with ADR-2 extracted Android
/// runtime packs and injects renderer + native library paths.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AndroidRuntimeOverlay {
    /// Sorted Android LWJGL jars (e.g. from `<runtime>/extracted/lwjgl-3.3/*.jar`).
    pub lwjgl_jars: Vec<String>,
    /// Extracted native library directories (LWJGL arm64, renderer, OpenAL, JNA, libjsound, JRE lib).
    pub native_dirs: Vec<String>,
    /// Selected renderer id: `"gl4es"`, `"mobileglues"`, `"angle"`, `"zink"`, `"turnip"`, or custom.
    pub renderer: Option<String>,
    /// Explicit OpenGL library filename override (defaults based on `renderer`).
    pub renderer_lib: Option<String>,
    /// Extra environment entries declared by renderer pack metadata.
    pub renderer_env: BTreeMap<String, String>,
}

/// Returns `true` when a classpath entry points to a desktop `org.lwjgl` jar
/// that must be replaced by Android LWJGL runtime jars.
pub fn is_desktop_lwjgl_jar(path: &str) -> bool {
    let normalized = path.replace('\\', "/").to_ascii_lowercase();
    normalized.contains("/org/lwjgl/lwjgl")
        || normalized
            .rsplit('/')
            .next()
            .is_some_and(|name| name.starts_with("lwjgl") && name.ends_with(".jar"))
}

/// Applies Android LWJGL, native runtime directories and renderer environment
/// variables onto [`LaunchInputs`] (pure function).
pub fn apply_android_runtime_overlay(inputs: &mut LaunchInputs, overlay: &AndroidRuntimeOverlay) {
    if !overlay.lwjgl_jars.is_empty() {
        let mut merged = Vec::with_capacity(overlay.lwjgl_jars.len() + inputs.classpath.len());
        let mut seen = BTreeSet::new();
        for jar in &overlay.lwjgl_jars {
            if !jar.is_empty() && seen.insert(jar.clone()) {
                merged.push(jar.clone());
            }
        }
        for jar in &inputs.classpath {
            if !is_desktop_lwjgl_jar(jar) && seen.insert(jar.clone()) {
                merged.push(jar.clone());
            }
        }
        inputs.classpath = merged;
    }

    let mut native_paths: Vec<String> = Vec::new();
    let mut seen_dirs = BTreeSet::new();
    for dir in std::iter::once(inputs.native_library_dir.as_str())
        .chain(overlay.native_dirs.iter().map(String::as_str))
        .chain(std::iter::once(inputs.natives_directory.as_str()))
    {
        if !dir.is_empty() && seen_dirs.insert(dir.to_string()) {
            native_paths.push(dir.to_string());
        }
    }

    if !overlay.native_dirs.is_empty() {
        let dir_refs: Vec<&str> = native_paths.iter().map(String::as_str).collect();
        merge_colon_property(
            &mut inputs.extra_jvm_args,
            "-Dorg.lwjgl.librarypath=",
            &dir_refs,
        );
        merge_colon_property(&mut inputs.extra_jvm_args, "-Djna.library.path=", &dir_refs);
        merge_colon_property(
            &mut inputs.extra_jvm_args,
            "-Djna.boot.library.path=",
            &dir_refs,
        );
        if !inputs
            .jvm_args
            .iter()
            .chain(inputs.extra_jvm_args.iter())
            .any(|arg| arg.starts_with("-Djna.nounpack="))
        {
            inputs
                .extra_jvm_args
                .push("-Djna.nounpack=true".to_string());
        }
        merge_colon_property(
            &mut inputs.extra_jvm_args,
            "-Djava.library.path=",
            &dir_refs,
        );
        let existing_ld = inputs
            .extra_env
            .get("LD_LIBRARY_PATH")
            .cloned()
            .unwrap_or_default();
        let mut ld_list = native_paths.clone();
        for item in existing_ld.split(':') {
            if !item.is_empty() && seen_dirs.insert(item.to_string()) {
                ld_list.push(item.to_string());
            }
        }
        inputs
            .extra_env
            .insert("LD_LIBRARY_PATH".to_string(), ld_list.join(":"));
    }

    if !inputs
        .jvm_args
        .iter()
        .chain(inputs.extra_jvm_args.iter())
        .any(|arg| arg.starts_with("-Djava.awt.headless="))
    {
        inputs
            .extra_jvm_args
            .push("-Djava.awt.headless=true".to_string());
    }

    if let Some(renderer) = overlay.renderer.as_deref() {
        let key = renderer.trim().to_ascii_lowercase();
        let default_lib = match key.as_str() {
            "gl4es" => {
                inputs
                    .extra_env
                    .entry("LIBGL_ES".to_string())
                    .or_insert_with(|| "3".to_string());
                inputs
                    .extra_env
                    .entry("LIBGL_GL".to_string())
                    .or_insert_with(|| "31".to_string());
                inputs
                    .extra_env
                    .entry("LIBGL_USE_MC_COLOR".to_string())
                    .or_insert_with(|| "1".to_string());
                inputs
                    .extra_env
                    .entry("LIBGL_MIPMAP".to_string())
                    .or_insert_with(|| "3".to_string());
                inputs
                    .extra_env
                    .entry("LIBGL_NORMALIZE".to_string())
                    .or_insert_with(|| "1".to_string());
                inputs
                    .extra_env
                    .entry("LIBGL_NOERROR".to_string())
                    .or_insert_with(|| "1".to_string());
                Some("libgl4es_114.so")
            }
            "mobileglues" => Some("libmobileglues.so"),
            "angle" => {
                inputs
                    .extra_env
                    .entry("EGL_NAME".to_string())
                    .or_insert_with(|| "libEGL_angle.so".to_string());
                Some("libGLESv2_angle.so")
            }
            "zink" => {
                inputs
                    .extra_env
                    .entry("GALLIUM_DRIVER".to_string())
                    .or_insert_with(|| "zink".to_string());
                inputs
                    .extra_env
                    .entry("MESA_GL_VERSION_OVERRIDE".to_string())
                    .or_insert_with(|| "4.6".to_string());
                Some("libEGL_mesa.so")
            }
            "turnip" => {
                inputs
                    .extra_env
                    .entry("MESA_LOADER_DRIVER_OVERRIDE".to_string())
                    .or_insert_with(|| "zink".to_string());
                Some("libvulkan_freedreno.so")
            }
            _ => None,
        };
        inputs
            .extra_env
            .insert("OPENCORE_RENDERER".to_string(), key.clone());
        for (env_key, env_value) in &overlay.renderer_env {
            inputs
                .extra_env
                .entry(env_key.clone())
                .or_insert_with(|| env_value.clone());
        }
        if let Some(lib_name) = overlay.renderer_lib.as_deref().or(default_lib) {
            inputs
                .extra_env
                .entry("LIBGL_NAME".to_string())
                .or_insert_with(|| lib_name.to_string());
            if !inputs
                .jvm_args
                .iter()
                .chain(inputs.extra_jvm_args.iter())
                .any(|arg| arg.starts_with("-Dorg.lwjgl.opengl.libname="))
            {
                inputs
                    .extra_jvm_args
                    .push(format!("-Dorg.lwjgl.opengl.libname={lib_name}"));
            }
        }
    }
    if !inputs
        .jvm_args
        .iter()
        .chain(inputs.extra_jvm_args.iter())
        .any(|arg| arg.starts_with("-Dorg.lwjgl.glfw.libname="))
    {
        inputs
            .extra_jvm_args
            .push("-Dorg.lwjgl.glfw.libname=opencore_glfw".to_string());
    }
    // Minecraft 26.3+ uses lwjgl-sdl; load the bundled clean-room SDL3 layer.
    if !inputs
        .jvm_args
        .iter()
        .chain(inputs.extra_jvm_args.iter())
        .any(|arg| arg.starts_with("-Dorg.lwjgl.sdl.libname="))
    {
        inputs
            .extra_jvm_args
            .push("-Dorg.lwjgl.sdl.libname=opencore_sdl".to_string());
    }
    // The x86_64 dev JRE universal archive ships an arm64 jspawnhelper; use
    // the direct fork launch mechanism so ProcessBuilder does not invoke it.
    #[cfg(all(target_os = "android", target_arch = "x86_64"))]
    if !inputs
        .jvm_args
        .iter()
        .chain(inputs.extra_jvm_args.iter())
        .any(|arg| arg.starts_with("-Djdk.lang.Process.launchMechanism="))
    {
        inputs
            .extra_jvm_args
            .push("-Djdk.lang.Process.launchMechanism=FORK".to_string());
    }
}

fn consolidate_colon_property(jvm_args: &mut Vec<String>, prefix: &str) {
    let matching: Vec<usize> = jvm_args
        .iter()
        .enumerate()
        .filter_map(|(idx, arg)| arg.starts_with(prefix).then_some(idx))
        .collect();
    if matching.len() <= 1 {
        return;
    }
    let mut merged: Vec<String> = Vec::new();
    let mut seen = BTreeSet::new();
    for &idx in &matching {
        for item in jvm_args[idx][prefix.len()..].split(':') {
            if !item.is_empty() && seen.insert(item.to_string()) {
                merged.push(item.to_string());
            }
        }
    }
    let first = matching[0];
    jvm_args[first] = format!("{prefix}{}", merged.join(":"));
    for &idx in matching[1..].iter().rev() {
        jvm_args.remove(idx);
    }
}

fn merge_colon_property(jvm_args: &mut Vec<String>, prefix: &str, entries: &[&str]) {
    let mut merged: Vec<String> = Vec::new();
    let mut seen = BTreeSet::new();
    if let Some(arg) = jvm_args.iter().find(|arg| arg.starts_with(prefix)) {
        for item in arg[prefix.len()..].split(':') {
            if !item.is_empty() && seen.insert(item.to_string()) {
                merged.push(item.to_string());
            }
        }
    }
    for entry in entries {
        if !entry.is_empty() && seen.insert((*entry).to_string()) {
            merged.push((*entry).to_string());
        }
    }
    if merged.is_empty() {
        return;
    }
    let formatted = format!("{prefix}{}", merged.join(":"));
    if let Some(arg) = jvm_args.iter_mut().find(|arg| arg.starts_with(prefix)) {
        *arg = formatted;
    } else {
        jvm_args.push(formatted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_inputs() -> LaunchInputs {
        LaunchInputs {
            java_binary: "/data/opencore/runtime/jre-21/bin/java".to_string(),
            main_class: "net.fabricmc.loader.impl.launch.knot.KnotClient".to_string(),
            classpath: vec![
                "/data/opencore/instances/1.20.1-fabric/.minecraft/libraries/org/ow2/asm/asm/9.7/asm-9.7.jar".to_string(),
                "/data/opencore/instances/1.20.1-fabric/.minecraft/versions/1.20.1/1.20.1.jar".to_string(),
                "/data/opencore/instances/1.20.1-fabric/.minecraft/libraries/net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar".to_string(),
            ],
            jvm_args: vec![
                "-Djava.library.path=${natives_directory}".to_string(),
                "-Dminecraft.launcher.brand=${launcher_name}".to_string(),
                "-Dminecraft.launcher.version=${launcher_version}".to_string(),
                "-cp".to_string(),
                "${classpath}".to_string(),
            ],
            game_args: vec![
                "--username".to_string(),
                "${auth_player_name}".to_string(),
                "--version".to_string(),
                "${version_name}".to_string(),
                "--gameDir".to_string(),
                "${game_directory}".to_string(),
                "--assetsDir".to_string(),
                "${assets_root}".to_string(),
                "--assetIndex".to_string(),
                "${assets_index_name}".to_string(),
                "--uuid".to_string(),
                "${auth_uuid}".to_string(),
                "--accessToken".to_string(),
                "${auth_access_token}".to_string(),
                "--userType".to_string(),
                "${user_type}".to_string(),
                "--versionType".to_string(),
                "${version_type}".to_string(),
                "--width".to_string(),
                "${resolution_width}".to_string(),
                "--height".to_string(),
                "${resolution_height}".to_string(),
            ],
            game_directory: "/data/opencore/instances/1.20.1-fabric/.minecraft".to_string(),
            assets_root: "/data/opencore/shared/assets".to_string(),
            assets_index_name: "5".to_string(),
            libraries_directory: "/data/opencore/instances/1.20.1-fabric/.minecraft/libraries"
                .to_string(),
            natives_directory: "/data/opencore/instances/1.20.1-fabric/natives".to_string(),
            native_library_dir: "/data/user/0/io.opencore.sample/lib/arm64".to_string(),
            version_name: "1.20.1".to_string(),
            version_type: "release".to_string(),
            account: AccountInfo::offline(
                "Steve",
                "b50ad385-829d-3141-a216-7e7d7539ba7f",
            ),
            launcher_name: "opencore".to_string(),
            launcher_version: "0.1.0".to_string(),
            memory_mb: Some(2048),
            resolution: Some((1280, 720)),
            extra_jvm_args: vec!["-Dfabric.addMods=".to_string()],
            extra_game_args: vec!["--demo".to_string()],
            extra_env: BTreeMap::from([
                ("TMPDIR".to_string(), "/data/opencore/instances/1.20.1-fabric/tmp".to_string()),
                ("LD_LIBRARY_PATH".to_string(), "/data/opencore/runtime/jre-21/lib".to_string()),
            ]),
        }
    }

    #[test]
    fn compile_expands_placeholders_and_injects_native_paths() {
        let plan = compile_launch_plan(&sample_inputs()).unwrap();
        assert_eq!(plan.java_binary, "/data/opencore/runtime/jre-21/bin/java");
        assert_eq!(plan.classpath_arg.split(':').count(), 3);
        assert_eq!(plan.jvm_args[0], "-Xmx2048m");
        assert_eq!(
            plan.jvm_args[1],
            "-Djava.library.path=/data/opencore/instances/1.20.1-fabric/natives"
        );
        assert!(plan
            .jvm_args
            .contains(&"-Djna.library.path=/data/user/0/io.opencore.sample/lib/arm64".to_string()));
        assert!(plan.jvm_args.iter().any(|arg| arg == "-cp"));
        assert!(plan
            .jvm_args
            .iter()
            .any(|arg| arg.contains("asm-9.7.jar:") && arg.ends_with("fabric-loader-0.16.10.jar")));
        assert!(plan.game_args.contains(&"Steve".to_string()));
        assert!(plan.game_args.contains(&"1280".to_string()));
        assert!(plan.game_args.contains(&"720".to_string()));
        assert!(plan.game_args.contains(&"--demo".to_string()));
        assert_eq!(
            plan.ld_library_path,
            "/data/user/0/io.opencore.sample/lib/arm64:/data/opencore/instances/1.20.1-fabric/natives:/data/opencore/runtime/jre-21/lib"
        );
        assert_eq!(
            plan.env.get("LD_LIBRARY_PATH").map(String::as_str),
            Some(plan.ld_library_path.as_str())
        );
        assert_eq!(
            plan.env.get("TMPDIR").map(String::as_str),
            Some("/data/opencore/instances/1.20.1-fabric/tmp")
        );
    }

    #[test]
    fn max_heap_alias_prevents_inserting_a_second_limit() {
        let mut inputs = sample_inputs();
        inputs.memory_mb = Some(1024);
        inputs.extra_jvm_args.push("-XX:MaxHeapSize=2g".into());
        let args = compile_launch_plan(&inputs).unwrap().jvm_args;
        assert!(!args.iter().any(|a| a.starts_with("-Xmx")));
        assert!(args.contains(&"-XX:MaxHeapSize=2g".into()));
    }

    #[test]
    fn explicit_xmx_overrides_default_memory_argument() {
        let mut inputs = sample_inputs();
        inputs.memory_mb = Some(1024);
        inputs.jvm_args.push("-Xmx2048m".to_string());
        let plan = compile_launch_plan(&inputs).unwrap();
        let xmx: Vec<&String> = plan
            .jvm_args
            .iter()
            .filter(|arg| arg.starts_with("-Xmx"))
            .collect();
        assert_eq!(xmx, vec!["-Xmx2048m"]);
    }

    #[test]
    fn jna_library_path_merges_with_existing_argument() {
        let mut inputs = sample_inputs();
        inputs
            .jvm_args
            .push("-Djna.library.path=/opt/native".to_string());
        let plan = compile_launch_plan(&inputs).unwrap();
        let jna = plan
            .jvm_args
            .iter()
            .find(|arg| arg.starts_with("-Djna.library.path="))
            .unwrap();
        assert_eq!(
            jna,
            "-Djna.library.path=/opt/native:/data/user/0/io.opencore.sample/lib/arm64"
        );
        assert_eq!(
            plan.jvm_args
                .iter()
                .filter(|arg| arg.starts_with("-Djna.library.path="))
                .count(),
            1
        );
    }

    #[test]
    fn compile_is_deterministic() {
        let inputs = sample_inputs();
        let first = compile_launch_plan(&inputs).unwrap();
        let second = compile_launch_plan(&inputs).unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn rejects_missing_fields_and_unknown_placeholders() {
        let mut inputs = sample_inputs();
        inputs.java_binary.clear();
        assert_eq!(
            compile_launch_plan(&inputs).unwrap_err(),
            LaunchPlanError::MissingField("java_binary")
        );

        let mut inputs = sample_inputs();
        inputs.classpath.clear();
        assert_eq!(
            compile_launch_plan(&inputs).unwrap_err(),
            LaunchPlanError::MissingField("classpath")
        );

        let mut inputs = sample_inputs();
        inputs.game_args.push("${unknown_placeholder}".to_string());
        assert!(matches!(
            compile_launch_plan(&inputs),
            Err(LaunchPlanError::UnresolvedPlaceholder(_))
        ));
    }

    #[test]
    fn launch_inputs_json_roundtrip() {
        let inputs = sample_inputs();
        let json = serde_json::to_string(&inputs).unwrap();
        let decoded: LaunchInputs = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, inputs);
    }

    #[test]
    fn android_overlay_wires_renderer_matrix_env() {
        let cases = [
            ("gl4es", Some("libgl4es_114.so")),
            ("mobileglues", Some("libmobileglues.so")),
            ("angle", Some("libGLESv2_angle.so")),
            ("zink", Some("libEGL_mesa.so")),
            ("turnip", Some("libvulkan_freedreno.so")),
        ];
        for (renderer, expected_lib) in cases {
            let mut inputs = sample_inputs();
            apply_android_runtime_overlay(
                &mut inputs,
                &AndroidRuntimeOverlay {
                    renderer: Some(renderer.to_string()),
                    ..AndroidRuntimeOverlay::default()
                },
            );
            let plan = compile_launch_plan(&inputs).unwrap();
            assert_eq!(
                plan.env.get("OPENCORE_RENDERER").map(String::as_str),
                Some(renderer)
            );
            assert_eq!(plan.env.get("LIBGL_NAME").map(String::as_str), expected_lib);
            if let Some(lib) = expected_lib {
                let flag = format!("-Dorg.lwjgl.opengl.libname={lib}");
                assert!(plan.jvm_args.iter().any(|arg| arg == &flag));
            }
        }
        let mut inputs = sample_inputs();
        apply_android_runtime_overlay(
            &mut inputs,
            &AndroidRuntimeOverlay {
                renderer: Some("custom".to_string()),
                ..AndroidRuntimeOverlay::default()
            },
        );
        let plan = compile_launch_plan(&inputs).unwrap();
        assert_eq!(
            plan.env.get("OPENCORE_RENDERER").map(String::as_str),
            Some("custom")
        );
        assert!(!plan.env.contains_key("LIBGL_NAME"));
    }

    #[test]
    fn renderer_metadata_applies_env_library_and_checks_platform() {
        let metadata = RendererMetadata {
            library: Some("libcustom.so".to_string()),
            env: BTreeMap::from([("CUSTOM_FLAG".to_string(), "yes".to_string())]),
            abis: vec!["arm64-v8a".to_string()],
            min_api: Some(31),
            max_api: Some(36),
            min_lwjgl: Some("3.3".to_string()),
            max_lwjgl: Some("3.4.2".to_string()),
        };
        assert!(metadata
            .incompatibility(Some("x86_64"), Some(34), Some("3.4.3"))
            .is_some());
        assert!(metadata
            .incompatibility(Some("arm64-v8a"), Some(30), Some("3.4.3"))
            .is_some());
        assert!(metadata
            .incompatibility(Some("arm64-v8a"), Some(34), Some("3.4.3"))
            .is_some());
        assert!(metadata
            .incompatibility(Some("arm64-v8a"), Some(34), Some("3.4"))
            .is_none());
        let series_bound = RendererMetadata {
            max_lwjgl: Some("3.4".to_string()),
            ..metadata.clone()
        };
        assert!(series_bound
            .incompatibility(Some("arm64-v8a"), Some(34), Some("3.4.3"))
            .is_none());
        assert!(series_bound
            .incompatibility(Some("arm64-v8a"), Some(34), Some("3.5.0"))
            .is_some());

        let merged = metadata.merged_with(&RendererMetadata {
            library: Some("libhost.so".to_string()),
            env: BTreeMap::from([("HOST_FLAG".to_string(), "1".to_string())]),
            ..RendererMetadata::default()
        });
        assert_eq!(merged.library.as_deref(), Some("libhost.so"));
        assert_eq!(
            merged.env.get("CUSTOM_FLAG").map(String::as_str),
            Some("yes")
        );
        assert_eq!(merged.env.get("HOST_FLAG").map(String::as_str), Some("1"));
        assert_eq!(merged.abis, vec!["arm64-v8a".to_string()]);

        let mut inputs = sample_inputs();
        apply_android_runtime_overlay(
            &mut inputs,
            &AndroidRuntimeOverlay {
                renderer: Some("mygles".to_string()),
                renderer_lib: Some("libcustom.so".to_string()),
                renderer_env: BTreeMap::from([("CUSTOM_FLAG".to_string(), "yes".to_string())]),
                ..AndroidRuntimeOverlay::default()
            },
        );
        let plan = compile_launch_plan(&inputs).unwrap();
        assert_eq!(
            plan.env.get("LIBGL_NAME").map(String::as_str),
            Some("libcustom.so")
        );
        assert_eq!(plan.env.get("CUSTOM_FLAG").map(String::as_str), Some("yes"));
        assert!(plan
            .jvm_args
            .iter()
            .any(|arg| arg == "-Dorg.lwjgl.opengl.libname=libcustom.so"));
        assert!(plan
            .jvm_args
            .iter()
            .any(|arg| arg == "-Dorg.lwjgl.sdl.libname=opencore_sdl"));
    }

    #[test]
    fn matches_golden_launch_plan() {
        const GOLDEN_PATH: &str = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/golden/launch_plan_mc1201_fabric.json"
        );
        let plan = compile_launch_plan(&sample_inputs()).unwrap();
        let actual = format!("{}\n", serde_json::to_string_pretty(&plan).unwrap());
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            std::fs::write(GOLDEN_PATH, &actual).unwrap();
            return;
        }
        let expected = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/golden/launch_plan_mc1201_fabric.json"
        ));
        assert_eq!(actual, expected);
    }
}
