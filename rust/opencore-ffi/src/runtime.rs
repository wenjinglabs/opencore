//! Runtime pack JNI entry points.

use std::path::Path;

use jni::objects::{JObject, JString};
use jni::sys::jstring;
use jni::JNIEnv;
use opencore_engine::{ensure_runtime_pack_from_sources, ensure_runtime_packs_from_sources};

use crate::jni_util::{jstring_arg, run_async, shared_downloader};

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
