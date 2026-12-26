//! JNI conversion and async-runtime helpers shared by the FFI modules.

use std::sync::OnceLock;

use jni::objects::{JObject, JObjectArray, JString};
use jni::sys::jobjectArray;
use jni::JNIEnv;
use opencore_engine::Downloader;

pub(crate) fn to_string_array<'local>(env: &mut JNIEnv<'local>, values: &[String]) -> jobjectArray {
    let result = (|| -> jni::errors::Result<JObjectArray<'local>> {
        let class = env.find_class("java/lang/String")?;
        let array = env.new_object_array(values.len() as i32, &class, JObject::null())?;
        for (index, value) in values.iter().enumerate() {
            let string = env.new_string(value)?;
            env.set_object_array_element(&array, index as i32, &string)?;
            env.delete_local_ref(string)?;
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

pub(crate) fn jstring_arg(env: &mut JNIEnv, value: &JString) -> Result<String, String> {
    env.get_string(value)
        .map(Into::into)
        .map_err(|err| err.to_string())
}

pub(crate) fn run_async<F: std::future::Future>(future: F) -> Result<F::Output, String> {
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
pub(crate) fn shared_downloader() -> Result<&'static Downloader, String> {
    static DOWNLOADER: OnceLock<Result<Downloader, String>> = OnceLock::new();
    DOWNLOADER
        .get_or_init(|| Downloader::with_default_config().map_err(|err| err.to_string()))
        .as_ref()
        .map_err(Clone::clone)
}
