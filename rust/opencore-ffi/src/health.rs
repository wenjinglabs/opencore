//! Fixed-width diagnostic triples. Never pass an account or launch arguments to preflight.
use crate::jni_util::{jstring_arg, run_async, shared_downloader, to_string_array};
use jni::objects::{JObject, JString};
use jni::sys::{jboolean, jobjectArray};
use jni::JNIEnv;
use opencore_engine::orchestrator::health::{diagnose, diagnose_last, inspect, Issue};
use std::path::Path;

fn encode(issues: impl IntoIterator<Item = Issue>) -> Vec<String> {
    issues
        .into_iter()
        .flat_map(|i| [i.level.to_owned(), i.code.to_owned(), i.detail])
        .collect()
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeCheckGame<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    root: JString<'local>,
    id: JString<'local>,
    game: JString<'local>,
    sources: JString<'local>,
    repair: jboolean,
) -> jobjectArray {
    let result = (|| -> Result<Vec<String>, String> {
        let root = jstring_arg(&mut env, &root)?;
        let id = jstring_arg(&mut env, &id)?;
        let game = jstring_arg(&mut env, &game)?;
        let sources: Vec<_> = jstring_arg(&mut env, &sources)?
            .lines()
            .map(str::to_owned)
            .collect();
        let client = if repair != 0 {
            Some(shared_downloader()?)
        } else {
            None
        };
        let issues = run_async(inspect(
            Path::new(&root),
            &id,
            (!game.is_empty()).then(|| Path::new(&game)),
            &sources,
            client,
        ))?;
        Ok(encode(issues))
    })();
    reply(&mut env, result)
}

fn reply(env: &mut JNIEnv, result: Result<Vec<String>, String>) -> jobjectArray {
    match result {
        Ok(rows) => to_string_array(env, &rows),
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalStateException", message);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeDiagnose<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    log: JString<'local>,
) -> jobjectArray {
    match jstring_arg(&mut env, &log) {
        Ok(text) => to_string_array(&mut env, &encode(diagnose(&text))),
        Err(message) => {
            let _ = env.throw_new("java/lang/IllegalArgumentException", message);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeDiagnoseLast<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    root: JString<'local>,
    id: JString<'local>,
    game: JString<'local>,
) -> jobjectArray {
    let result = (|| {
        let root = jstring_arg(&mut env, &root)?;
        let id = jstring_arg(&mut env, &id)?;
        let game = jstring_arg(&mut env, &game)?;
        Ok(encode(diagnose_last(
            Path::new(&root),
            &id,
            (!game.is_empty()).then(|| Path::new(&game)),
        )))
    })();
    reply(&mut env, result)
}
