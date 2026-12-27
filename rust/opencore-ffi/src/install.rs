//! Installer and processor JNI entry points.

use jni::objects::JValue;
use opencore_engine::{
    download::{BatchStage, BatchTracker},
    orchestrator::{
        ensure_android_processor_java, resolve_and_install_mrpack_prepare_with_options,
    },
    DownloadError, OrchestratorError, RuntimeError, SourceFailureKind,
};
use std::path::Path;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};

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

// Run on the original JNI caller thread. No JNIEnv or local reference is
// shared with the Tokio pool. Dropping the future also drops in-flight HTTP work.
pub(crate) async fn observe<T>(
    work: impl std::future::Future<Output = T>,
    mut active: impl FnMut() -> bool,
) -> Option<T> {
    tokio::pin!(work);
    loop {
        if !active() {
            return None;
        }
        tokio::select! {
            result = &mut work => return active().then_some(result),
            _ = tokio::time::sleep(std::time::Duration::from_millis(100)) => {}
        }
    }
}

fn retryable(error: &OrchestratorError) -> bool {
    let download = match error {
        OrchestratorError::Download(error)
        | OrchestratorError::Runtime(RuntimeError::Download(error)) => error,
        _ => return false,
    };
    let DownloadError::AllSourcesFailed { failures } = download else {
        return false;
    };
    failures.iter().any(|failure| {
        matches!(
            failure.kind,
            SourceFailureKind::Transport(_)
                | SourceFailureKind::Http {
                    status: 408 | 429 | 500..=599
                }
        )
    })
}

/// Unified Android install entry point. Keep the original low-level prepare
/// functions for callers that manage the processor runtime themselves.
#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativePrepareSession<'local>(
    env: JNIEnv<'local>,
    _this: JObject<'local>,
    root: JString<'local>,
    request: JString<'local>,
    archive: JString<'local>,
    sources: JString<'local>,
    progress: JObject<'local>,
) -> jobjectArray {
    prepare_session(env, root, request, archive, sources, progress, false)
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativePrepareTracked<'local>(
    env: JNIEnv<'local>,
    _this: JObject<'local>,
    root: JString<'local>,
    request: JString<'local>,
    archive: JString<'local>,
    sources: JString<'local>,
    progress: JObject<'local>,
) -> jobjectArray {
    prepare_session(env, root, request, archive, sources, progress, true)
}

fn prepare_session<'local>(
    mut env: JNIEnv<'local>,
    root: JString<'local>,
    request: JString<'local>,
    archive: JString<'local>,
    sources: JString<'local>,
    progress: JObject<'local>,
    tracked: bool,
) -> jobjectArray {
    let mut exception = "java/lang/RuntimeException";
    let result = (|| -> Result<Vec<String>, String> {
        let root = jstring_arg(&mut env, &root)?;
        let root = Path::new(&root);
        let request = jstring_arg(&mut env, &request)?;
        let archive = jstring_arg(&mut env, &archive)?;
        let sources: Vec<_> = jstring_arg(&mut env, &sources)?
            .lines()
            .map(str::to_owned)
            .collect();
        let bytes = Arc::new(AtomicU64::new(0));
        let tracker = Arc::new(BatchTracker::default());
        let mut downloader = shared_downloader()?
            .clone()
            .with_byte_counter(bytes.clone());
        if tracked {
            downloader = downloader.with_batch_tracker(tracker.clone());
        }
        let work = async {
            let mut prepared = if archive.is_empty() {
                let mut parsed: RemoteInstallRequest = serde_json::from_str(&request)?;
                parsed.root = root.to_string_lossy().into_owned();
                resolve_and_install_prepare(&parsed, &downloader).await?
            } else {
                // Archive sessions use the optional payload for the host's instance ID.
                resolve_and_install_mrpack_prepare_with_options(
                    Path::new(&archive),
                    root,
                    &downloader,
                    None,
                    (!request.is_empty()).then_some(request.as_str()),
                )
                .await?
            };
            if !prepared.pending_processors.is_empty() {
                downloader.set_stage(BatchStage::Runtime);
            }
            ensure_android_processor_java(&mut prepared, root, &sources, &downloader).await?;
            Ok::<_, OrchestratorError>(prepared)
        };
        let done = run_async(observe(work, || {
            let count = bytes.load(Ordering::Relaxed) as i64;
            if tracked {
                let s = tracker.snapshot();
                let stage = match s.stage {
                    BatchStage::Checking => "CHECKING",
                    BatchStage::Game => "GAME",
                    BatchStage::Pack => "PACK",
                    BatchStage::Extracting => "EXTRACTING",
                    BatchStage::Runtime => "RUNTIME",
                };
                let record = format!(
                    "{count}\t{stage}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    s.completed,
                    s.files,
                    s.ready_bytes,
                    s.total_bytes.unwrap_or(0),
                    s.active,
                    s.file_bytes,
                    s.file_total,
                    s.current_file
                );
                let Ok(text) = env.new_string(record) else {
                    return false;
                };
                let value = env.auto_local(text);
                return env
                    .call_method(
                        &progress,
                        "test",
                        "(Ljava/lang/Object;)Z",
                        &[JValue::Object(&value)],
                    )
                    .and_then(|v| v.z())
                    .unwrap_or(false);
            }
            env.call_method(&progress, "test", "(J)Z", &[JValue::Long(count)])
                .and_then(|v| v.z())
                .unwrap_or(false)
        }))?;
        match done {
            Some(Ok(prepared)) => Ok(encode_prepared_install(&prepared)),
            Some(Err(error)) => {
                if retryable(&error) {
                    exception = "java/io/IOException";
                }
                Err(error.to_string())
            }
            None => {
                exception = "java/util/concurrent/CancellationException";
                Err("installation cancelled".into())
            }
        }
    })();
    match result {
        Ok(values) => to_string_array(&mut env, &values),
        Err(message) => {
            if !env.exception_check().unwrap_or(true) {
                let _ = env.throw_new(exception, message);
            }
            std::ptr::null_mut()
        }
    }
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn cancelled_install_drops_inflight_work() {
        let mut calls = 0;
        let work = async {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            1
        };
        let result = super::observe(work, || {
            calls += 1;
            calls < 2
        })
        .await;
        assert_eq!(result, None);
        assert_eq!(calls, 2);
    }
}
