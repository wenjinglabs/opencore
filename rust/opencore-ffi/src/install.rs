//! Installer and processor JNI entry points.

use std::path::Path;

use jni::objects::{JObject, JString};
use jni::sys::{jobjectArray, jstring};
use jni::JNIEnv;
use opencore_engine::{
    finalize_forge_processors, install_mrpack, resolve_and_install,
    resolve_and_install_mrpack_prepare, resolve_and_install_prepare, ExtractOptions,
    RemoteInstallRequest,
};

use crate::encode::encode_prepared_install;
use crate::jni_util::{jstring_arg, run_async, shared_downloader, to_string_array};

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
