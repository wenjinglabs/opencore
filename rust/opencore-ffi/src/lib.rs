//! opencore-ffi — JNI boundary for the opencore Kotlin shell and C ABI handshake.
//!
//! Builds to `libopencore.so`. Kotlin calls the JNI methods exposed by
//! `io.opencore.core.Native`; engine work stays in `opencore-engine`.

use std::ffi::c_char;
use std::path::Path;
use std::sync::OnceLock;

use jni::objects::{JObject, JObjectArray, JString};
use jni::sys::{jobjectArray, jstring};
use jni::JNIEnv;
use opencore_engine::{
    compile_launch_plan, ensure_runtime_pack_from_sources, ensure_runtime_packs_from_sources,
    finalize_forge_processors, install_mrpack, prepare_launch, resolve_and_install,
    resolve_and_install_mrpack_prepare, resolve_and_install_prepare, Downloader, ExtractOptions,
    InstanceScanner, InstanceSummary, LaunchInputs, LaunchPlan, LaunchPrepareRequest,
    PreparedInstall, RemoteInstallRequest,
};

const VERSION_NUL: &str = concat!(env!("CARGO_PKG_VERSION"), "\0");
const ENGINE_NAME_NUL: &str = "opencore-engine\0";

/// Returns the FFI crate version as a NUL-terminated static C string.
#[no_mangle]
pub extern "C" fn opencore_ffi_version() -> *const c_char {
    VERSION_NUL.as_ptr().cast::<c_char>()
}

/// Returns the engine name as a NUL-terminated static C string.
#[no_mangle]
pub extern "C" fn opencore_ffi_engine_name() -> *const c_char {
    ENGINE_NAME_NUL.as_ptr().cast::<c_char>()
}

/// Encodes a [`LaunchPlan`] as a flat string array decoded by the Kotlin shell.
pub fn encode_plan(plan: &LaunchPlan) -> Vec<String> {
    let mut out = vec![
        plan.java_binary.clone(),
        plan.main_class.clone(),
        plan.classpath_arg.clone(),
        plan.game_directory.clone(),
        plan.jvm_args.len().to_string(),
    ];
    out.extend(plan.jvm_args.iter().cloned());
    out.push(plan.game_args.len().to_string());
    out.extend(plan.game_args.iter().cloned());
    out.push(plan.env.len().to_string());
    for (key, value) in &plan.env {
        out.push(format!("{key}={value}"));
    }
    out
}

/// Encodes a [`PreparedInstall`] as a flat string array decoded by the Kotlin shell.
pub fn encode_prepared_install(prepared: &PreparedInstall) -> Vec<String> {
    let mut out = vec![
        prepared.version_id.clone(),
        prepared.instance_dir.clone(),
        prepared.java_binary.clone(),
        prepared.working_dir.clone(),
        prepared.pending_processors.len().to_string(),
    ];
    for proc in &prepared.pending_processors {
        out.push(proc.main_class.clone());
        out.push(proc.classpath.len().to_string());
        for cp in &proc.classpath {
            out.push(cp.to_string_lossy().into_owned());
        }
        out.push(proc.args.len().to_string());
        out.extend(proc.args.iter().cloned());
    }
    out
}

/// Encodes an [`InstanceSummary`] as a unit-separator delimited record.
pub fn encode_instance(summary: &InstanceSummary) -> String {
    format!(
        "{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}",
        summary.id,
        summary.name,
        summary.mc_version,
        summary.loader.clone().unwrap_or_default(),
        summary.loader_version.clone().unwrap_or_default(),
        summary.directory
    )
}

fn to_string_array<'local>(env: &mut JNIEnv<'local>, values: &[String]) -> jobjectArray {
    let result = (|| -> jni::errors::Result<JObjectArray<'local>> {
        let class = env.find_class("java/lang/String")?;
        let array = env.new_object_array(values.len() as i32, &class, JObject::null())?;
        for (index, value) in values.iter().enumerate() {
            let string = env.new_string(value)?;
            env.set_object_array_element(&array, index as i32, &string)?;
        }
        Ok(array)
    })();
    match result {
        Ok(array) => array.into_raw(),
        Err(err) => {
            let _ = env.throw_new("java/lang/RuntimeException", err.to_string());
            std::ptr::null_mut()
        }
    }
}

fn jstring_arg(env: &mut JNIEnv, value: &JString) -> Result<String, String> {
    env.get_string(value)
        .map(Into::into)
        .map_err(|err| err.to_string())
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeVersion<'local>(
    env: JNIEnv<'local>,
    _this: JObject<'local>,
) -> jstring {
    let version = format!(
        "{} {}",
        opencore_engine::ENGINE_NAME,
        opencore_engine::ENGINE_VERSION
    );
    match env.new_string(version) {
        Ok(value) => value.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeCompileLaunchPlan<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    input_json: JString<'local>,
) -> jobjectArray {
    let input = match jstring_arg(&mut env, &input_json) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let result: Result<Vec<String>, String> = (|| {
        let inputs: LaunchInputs = serde_json::from_str(&input).map_err(|err| err.to_string())?;
        let plan = compile_launch_plan(&inputs).map_err(|err| err.to_string())?;
        Ok(encode_plan(&plan))
    })();
    match result {
        Ok(values) => to_string_array(&mut env, &values),
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeScanInstances<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    root: JString<'local>,
) -> jobjectArray {
    let root = match jstring_arg(&mut env, &root) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let scanner = InstanceScanner::new(root);
    match scanner.scan() {
        Ok(instances) => {
            let values: Vec<String> = instances.iter().map(encode_instance).collect();
            to_string_array(&mut env, &values)
        }
        Err(err) => {
            let _ = env.throw_new("java/lang/RuntimeException", err.to_string());
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeInstanceJars<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    instance_dir: JString<'local>,
) -> jobjectArray {
    let instance_dir = match jstring_arg(&mut env, &instance_dir) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let scanner = InstanceScanner::new(Path::new(&instance_dir));
    let values = scanner.scan_instance_jars(&instance_dir);
    to_string_array(&mut env, &values)
}

fn run_async<F: std::future::Future>(future: F) -> Result<F::Output, String> {
    static RUNTIME: OnceLock<Result<tokio::runtime::Runtime, String>> = OnceLock::new();
    let runtime = RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("opencore-rt")
            .enable_all()
            .build()
            .map_err(|err| err.to_string())
    });
    match runtime.as_ref() {
        Ok(runtime) => Ok(runtime.block_on(future)),
        Err(err) => Err(err.clone()),
    }
}

/// Reuse one TLS/HTTP connection pool across JNI calls (prefetching several
/// runtime packs or installer phases no longer rebuilds the client each time).
fn shared_downloader() -> Result<&'static Downloader, String> {
    static DOWNLOADER: OnceLock<Result<Downloader, String>> = OnceLock::new();
    DOWNLOADER
        .get_or_init(|| Downloader::with_default_config().map_err(|err| err.to_string()))
        .as_ref()
        .map_err(Clone::clone)
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeInstall<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    request_json: JString<'local>,
) -> jstring {
    let input = match jstring_arg(&mut env, &request_json) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let result = (|| -> Result<String, String> {
        let request: RemoteInstallRequest =
            serde_json::from_str(&input).map_err(|err| err.to_string())?;
        let downloader = shared_downloader()?.clone();
        let report = run_async(resolve_and_install(&request, &downloader))?
            .map_err(|err| err.to_string())?;
        Ok(report.id)
    })();
    match result {
        Ok(id) => env
            .new_string(id)
            .map(|value| value.into_raw())
            .unwrap_or(std::ptr::null_mut()),
        Err(message) => {
            let _ = env.throw_new("java/lang/RuntimeException", message);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativePrepareInstall<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    request_json: JString<'local>,
) -> jobjectArray {
    let input = match jstring_arg(&mut env, &request_json) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let result = (|| -> Result<Vec<String>, String> {
        let request: RemoteInstallRequest =
            serde_json::from_str(&input).map_err(|err| err.to_string())?;
        let downloader = shared_downloader()?.clone();
        let prepared = run_async(resolve_and_install_prepare(&request, &downloader))?
            .map_err(|err| err.to_string())?;
        Ok(encode_prepared_install(&prepared))
    })();
    match result {
        Ok(values) => to_string_array(&mut env, &values),
        Err(message) => {
            let _ = env.throw_new("java/lang/RuntimeException", message);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeFinalizeInstall<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    instance_dir: JString<'local>,
) {
    let dir = match jstring_arg(&mut env, &instance_dir) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return;
        }
    };
    if let Err(err) = finalize_forge_processors(Path::new(&dir)) {
        let _ = env.throw_new("java/lang/RuntimeException", err.to_string());
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeInstallMrpack<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    archive_path: JString<'local>,
    root: JString<'local>,
) -> jstring {
    let archive_path = match jstring_arg(&mut env, &archive_path) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let root = match jstring_arg(&mut env, &root) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let result = (|| -> Result<String, String> {
        let downloader = shared_downloader()?.clone();
        let options = ExtractOptions::default();
        let report = run_async(install_mrpack(
            Path::new(&archive_path),
            Path::new(&root),
            &downloader,
            &options,
        ))?
        .map_err(|err| err.to_string())?;
        Ok(report.id)
    })();
    match result {
        Ok(id) => env
            .new_string(id)
            .map(|value| value.into_raw())
            .unwrap_or(std::ptr::null_mut()),
        Err(message) => {
            let _ = env.throw_new("java/lang/RuntimeException", message);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativePrepareMrpackInstall<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    archive_path: JString<'local>,
    root: JString<'local>,
) -> jobjectArray {
    let archive_path = match jstring_arg(&mut env, &archive_path) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let root = match jstring_arg(&mut env, &root) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let result = (|| -> Result<Vec<String>, String> {
        let downloader = shared_downloader()?.clone();
        let prepared = run_async(resolve_and_install_mrpack_prepare(
            Path::new(&archive_path),
            Path::new(&root),
            &downloader,
        ))?
        .map_err(|err| err.to_string())?;
        Ok(encode_prepared_install(&prepared))
    })();
    match result {
        Ok(values) => to_string_array(&mut env, &values),
        Err(message) => {
            let _ = env.throw_new("java/lang/RuntimeException", message);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativePrepareLaunch<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    request_json: JString<'local>,
) -> jobjectArray {
    let input = match jstring_arg(&mut env, &request_json) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let result = (|| -> Result<Vec<String>, String> {
        let request: LaunchPrepareRequest =
            serde_json::from_str(&input).map_err(|err| err.to_string())?;
        let plan = prepare_launch(&request).map_err(|err| err.to_string())?;
        Ok(encode_plan(&plan))
    })();
    match result {
        Ok(values) => to_string_array(&mut env, &values),
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeEnsureRuntimePack<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    runtime_root: JString<'local>,
    pack_key: JString<'local>,
    manifest_path: JString<'local>,
    sources_lines: JString<'local>,
) -> jstring {
    let runtime_root = match jstring_arg(&mut env, &runtime_root) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let pack_key = match jstring_arg(&mut env, &pack_key) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let manifest_path = match jstring_arg(&mut env, &manifest_path) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let sources_raw = match jstring_arg(&mut env, &sources_lines) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let sources: Vec<String> = sources_raw
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    let local_fallback = if manifest_path.is_empty() {
        None
    } else {
        Some(Path::new(&manifest_path))
    };
    let result = (|| -> Result<String, String> {
        let downloader = shared_downloader()?.clone();
        let ensured = run_async(ensure_runtime_pack_from_sources(
            Path::new(&runtime_root),
            &pack_key,
            &sources,
            local_fallback,
            &downloader,
        ))?
        .map_err(|err| err.to_string())?;
        let report = ensured.report;
        Ok(format!(
            "{}|{}|{}|{}|{}",
            report.downloaded,
            report.reused,
            report.repaired_permissions,
            report.bytes_downloaded,
            ensured.extracted_dir.to_string_lossy()
        ))
    })();
    match result {
        Ok(status) => env
            .new_string(status)
            .map(|value| value.into_raw())
            .unwrap_or(std::ptr::null_mut()),
        Err(message) => {
            let _ = env.throw_new("java/lang/RuntimeException", message);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeEnsureRuntimePacks<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    runtime_root: JString<'local>,
    pack_keys: JString<'local>,
    manifest_path: JString<'local>,
    sources_lines: JString<'local>,
) -> jstring {
    let runtime_root = match jstring_arg(&mut env, &runtime_root) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let pack_keys_raw = match jstring_arg(&mut env, &pack_keys) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let manifest_path = match jstring_arg(&mut env, &manifest_path) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let sources_raw = match jstring_arg(&mut env, &sources_lines) {
        Ok(value) => value,
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            return std::ptr::null_mut();
        }
    };
    let keys: Vec<String> = pack_keys_raw
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    let sources: Vec<String> = sources_raw
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    let local_fallback = if manifest_path.is_empty() {
        None
    } else {
        Some(Path::new(&manifest_path))
    };
    let result = (|| -> Result<String, String> {
        if keys.is_empty() {
            return Ok(String::new());
        }
        let downloader = shared_downloader()?.clone();
        let outcomes = run_async(ensure_runtime_packs_from_sources(
            Path::new(&runtime_root),
            &keys,
            &sources,
            local_fallback,
            &downloader,
        ))?
        .map_err(|err| err.to_string())?;
        let mut lines = Vec::with_capacity(keys.len());
        for (key, outcome) in keys.iter().zip(outcomes) {
            match outcome {
                Ok(ensured) => {
                    let report = ensured.report;
                    lines.push(format!(
                        "{key}|ok|{}|{}|{}|{}|{}",
                        report.downloaded,
                        report.reused,
                        report.repaired_permissions,
                        report.bytes_downloaded,
                        ensured.extracted_dir.to_string_lossy()
                    ));
                }
                Err(message) => {
                    let cleaned = message.replace(['\r', '\n'], " ");
                    lines.push(format!("{key}|err|{cleaned}"));
                }
            }
        }
        Ok(lines.join("\n"))
    })();
    match result {
        Ok(status) => env
            .new_string(status)
            .map(|value| value.into_raw())
            .unwrap_or(std::ptr::null_mut()),
        Err(message) => {
            let _ = env.throw_new("java/lang/RuntimeException", message);
            std::ptr::null_mut()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;
    use std::ptr::NonNull;

    fn read_static_c_string(ptr: *const c_char) -> &'static str {
        let ptr = NonNull::new(ptr.cast_mut()).expect("pointer must not be null");
        unsafe { CStr::from_ptr(ptr.as_ptr()) }
            .to_str()
            .expect("string must be utf-8")
    }

    #[test]
    fn version_handshake_matches_engine_version() {
        let version = read_static_c_string(opencore_ffi_version());
        assert_eq!(version, env!("CARGO_PKG_VERSION"));
        assert_eq!(version, opencore_engine::ENGINE_VERSION);
    }

    #[test]
    fn engine_name_handshake_matches_engine() {
        let name = read_static_c_string(opencore_ffi_engine_name());
        assert_eq!(name, opencore_engine::ENGINE_NAME);
    }

    #[test]
    fn encodes_launch_plan_flat_array_roundtrip_shape() {
        let plan = LaunchPlan {
            java_binary: "/jre/bin/java".to_string(),
            main_class: "Main".to_string(),
            classpath: vec!["a.jar".to_string(), "b.jar".to_string()],
            classpath_arg: "a.jar:b.jar".to_string(),
            game_directory: "/game".to_string(),
            jvm_args: vec!["-Xmx1g".to_string(), "-cp".to_string()],
            game_args: vec!["--demo".to_string()],
            env: std::collections::BTreeMap::from([(
                "LD_LIBRARY_PATH".to_string(),
                "/lib".to_string(),
            )]),
            ld_library_path: "/lib".to_string(),
        };
        let encoded = encode_plan(&plan);
        assert_eq!(encoded[0], "/jre/bin/java");
        assert_eq!(encoded[1], "Main");
        assert_eq!(encoded[2], "a.jar:b.jar");
        assert_eq!(encoded[3], "/game");
        assert_eq!(encoded[4], "2");
        assert_eq!(encoded[5], "-Xmx1g");
        assert_eq!(encoded[6], "-cp");
        assert_eq!(encoded[7], "1");
        assert_eq!(encoded[8], "--demo");
        assert_eq!(encoded[9], "1");
        assert_eq!(encoded[10], "LD_LIBRARY_PATH=/lib");
        assert_eq!(encoded.len(), 11);
    }

    #[test]
    fn encodes_instance_summary_with_unit_separator() {
        let summary = InstanceSummary {
            id: "1.20.1-fabric".to_string(),
            name: "Fabric".to_string(),
            mc_version: "1.20.1".to_string(),
            loader: Some("fabric".to_string()),
            loader_version: None,
            directory: "/data/instances/1.20.1-fabric".to_string(),
        };
        let encoded = encode_instance(&summary);
        let fields: Vec<&str> = encoded.split('\u{1f}').collect();
        assert_eq!(fields.len(), 6);
        assert_eq!(fields[0], "1.20.1-fabric");
        assert_eq!(fields[3], "fabric");
        assert_eq!(fields[4], "");
        assert_eq!(fields[5], "/data/instances/1.20.1-fabric");
    }

    #[test]
    fn encodes_prepared_install_flat_array_with_processors() {
        let prepared = PreparedInstall {
            version_id: "1.20.1-forge-47.4.32".to_string(),
            instance_dir: "/data/instances/1.20.1-forge-47.4.32".to_string(),
            java_binary: "/data/runtime/extracted/jre-17/bin/java".to_string(),
            working_dir: "/data/instances/1.20.1-forge-47.4.32/.minecraft".to_string(),
            pending_processors: vec![opencore_engine::ResolvedProcessor {
                jar: std::path::PathBuf::from("/libs/jarsplitter.jar"),
                main_class: "net.minecraftforge.jarsplitter.ConsoleTool".to_string(),
                classpath: vec![
                    std::path::PathBuf::from("/libs/jarsplitter.jar"),
                    std::path::PathBuf::from("/libs/srgutils.jar"),
                ],
                args: vec!["--input".to_string(), "client.jar".to_string()],
                outputs: std::collections::BTreeMap::new(),
            }],
        };
        let encoded = encode_prepared_install(&prepared);
        assert_eq!(encoded[0], "1.20.1-forge-47.4.32");
        assert_eq!(encoded[4], "1");
        assert_eq!(encoded[5], "net.minecraftforge.jarsplitter.ConsoleTool");
        assert_eq!(encoded[6], "2");
        assert_eq!(encoded[7], "/libs/jarsplitter.jar");
        assert_eq!(encoded[8], "/libs/srgutils.jar");
        assert_eq!(encoded[9], "2");
        assert_eq!(encoded[10], "--input");
        assert_eq!(encoded[11], "client.jar");
        assert_eq!(encoded.len(), 12);
    }
}
