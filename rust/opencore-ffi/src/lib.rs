//! opencore-ffi — JNI boundary for the opencore Kotlin shell and C ABI handshake.
//!
//! Builds to `libopencore.so`. Kotlin calls the JNI methods exposed by
//! `io.opencore.core.Native`; engine work stays in `opencore-engine`.

mod encode;
mod health;
mod install;
mod jni_util;
mod launch;
mod mod_config;
mod runtime;
mod transfer;

pub use encode::{encode_instance, encode_plan, encode_prepared_install};

use std::ffi::c_char;

use jni::objects::JObject;
use jni::JNIEnv;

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

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeVersion<'local>(
    env: JNIEnv<'local>,
    _this: JObject<'local>,
) -> jni::sys::jstring {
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
        let plan = opencore_engine::LaunchPlan {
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
        let summary = opencore_engine::InstanceSummary {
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
        let prepared = opencore_engine::PreparedInstall {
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
