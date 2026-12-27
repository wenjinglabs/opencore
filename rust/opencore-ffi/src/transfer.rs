//! Single-resource transfers. All Java callbacks stay on the JNI caller.
use crate::install::observe;
use crate::jni_util::{jstring_arg, run_async, shared_downloader};
use jni::objects::{JObject, JString, JValue};
use jni::sys::jlong;
use jni::JNIEnv;
use opencore_engine::{
    DownloadError, DownloadProgress, DownloadRequest, Downloader, SourceFailureKind,
};
use std::sync::OnceLock;

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeConfigureDownloadMirrors<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    rules: JString<'local>,
) {
    let result = jstring_arg(&mut env, &rules).and_then(|rules| {
        shared_downloader()?
            .configure_mirrors(&rules)
            .map_err(str::to_owned)
    });
    if let Err(message) = result {
        if !env.exception_check().unwrap_or(true) {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeDownloadBudget(
    _env: JNIEnv<'_>,
    _this: JObject<'_>,
) -> jni::sys::jint {
    shared_downloader().map_or(1, |client| client.request_budget() as jni::sys::jint)
}

fn resource_client() -> Result<&'static Downloader, String> {
    static CLIENT: OnceLock<Result<Downloader, String>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            shared_downloader()?
                .for_resources()
                .map_err(|err| err.to_string())
        })
        .as_ref()
        .map_err(Clone::clone)
}

fn describe(error: DownloadError) -> String {
    // Do not echo signed URLs, paths or digests into host notifications.
    let DownloadError::AllSourcesFailed { failures } = error else {
        return "Unable to start download".into();
    };
    match failures.first().map(|failure| &failure.kind) {
        Some(SourceFailureKind::Http { status }) => format!("HTTP {status}"),
        Some(SourceFailureKind::ChecksumMismatch { .. }) => "Checksum mismatch".into(),
        Some(SourceFailureKind::SizeMismatch { .. }) => "Incomplete download".into(),
        Some(SourceFailureKind::LocalIo(_)) => "Cannot write file".into(),
        Some(SourceFailureKind::Protocol(message)) => message.clone(),
        _ => "Download interrupted".into(),
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeDownloadFile<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    url: JString<'local>,
    destination: JString<'local>,
    size: jlong,
    digest: JString<'local>,
    limit: jlong,
    callback: JObject<'local>,
) {
    let mut exception = "java/lang/IllegalArgumentException";
    let result = (|| -> Result<(), String> {
        let url = jstring_arg(&mut env, &url)?;
        let destination = jstring_arg(&mut env, &destination)?;
        let digest = jstring_arg(&mut env, &digest)?;
        if limit <= 0 || size < 0 || size > limit || destination.is_empty() || callback.is_null() {
            return Err("Invalid download parameters".into());
        }
        if !digest.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("Invalid digest".into());
        }
        let request = DownloadRequest::new(destination, [url]);
        let mut request = match digest.len() {
            0 => request,
            40 => request.with_sha1(digest),
            64 => request.with_sha256(digest),
            128 => request.with_sha512(digest),
            _ => return Err("Invalid digest length".into()),
        };
        if size > 0 {
            request = request.with_expected_size(size as u64);
        }
        exception = "java/io/IOException";
        let progress = DownloadProgress::default();
        let max = if size > 0 { size } else { limit };
        let work = resource_client()?.download_limited(request, max as u64, &progress);
        let result = run_async(observe(work, || {
            let (done, total, lanes) = progress.snapshot();
            env.call_method(
                &callback,
                "update",
                "(JJI)Z",
                &[
                    JValue::Long(done as jlong),
                    JValue::Long(total as jlong),
                    JValue::Int(lanes as i32),
                ],
            )
            .and_then(|v| v.z())
            .unwrap_or(false)
        }))?;
        match result {
            Some(Ok(_)) => Ok(()),
            Some(Err(error)) => Err(describe(error)),
            None => {
                exception = "java/util/concurrent/CancellationException";
                Err("download cancelled".into())
            }
        }
    })();
    if let Err(message) = result {
        if !env.exception_check().unwrap_or(true) {
            let _ = env.throw_new(exception, message);
        }
    }
}

/// Optional startup class lookup. Missing mappings must never fail the game launch.
#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeClassMappings<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    root: JString<'local>,
    id: JString<'local>,
    mode: jni::sys::jint,
) -> jni::sys::jbyteArray {
    let result = (|| -> Result<Vec<u8>, String> {
        let root = jstring_arg(&mut env, &root)?;
        let id = jstring_arg(&mut env, &id)?;
        let client = match mode {
            1 | 2 => Some(resource_client()?),
            _ => None,
        };
        run_async(opencore_engine::orchestrator::health::yarn::resolve(
            std::path::Path::new(&root),
            &id,
            client,
            mode == 2,
        ))
    })();
    result
        .ok()
        .and_then(|data| env.byte_array_from_slice(&data).ok())
        .map(|array| array.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
