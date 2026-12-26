//! Fixed-width diagnostic triples. Never pass an account or launch arguments to preflight.
use crate::jni_util::{jstring_arg, run_async, shared_downloader, to_string_array};
use jni::objects::{JObject, JString};
use jni::sys::{jboolean, jobjectArray};
use jni::JNIEnv;
use opencore_engine::orchestrator::health::{
    diagnose, diagnose_last, inspect, inspect_launch, prewarm, Issue, StartupStats,
};
use std::path::Path;
use std::time::Instant;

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
        let root = Path::new(&root);
        let game = (!game.is_empty()).then(|| Path::new(&game));
        let issues = if repair != 0 {
            let start = Instant::now();
            let mut stats = StartupStats::default();
            let result = run_async(inspect_launch(
                root,
                &id,
                game,
                &sources,
                shared_downloader()?,
                &mut stats,
            ))?;
            trace_startup(&mut env, "launch", start, &stats);
            result
        } else {
            run_async(inspect(root, &id, game, &sources, None))?
        };
        Ok(encode(issues))
    })();
    reply(&mut env, result)
}

// Only aggregate counters are emitted. No instance, file names or arguments.
fn trace_startup(env: &mut JNIEnv, phase: &str, time: Instant, stats: &StartupStats) {
    let message = format!(
        "{phase} ms={} jars_hit={} jars_open={} mods_hit={} mods_open={} dependencies_hit={} published={} runtime_verified={}",
        time.elapsed().as_millis(),stats.jars_reused,stats.jars_checked,stats.mods_reused,stats.mods_opened,
        stats.graph_reused,stats.published,stats.runtime_verified,
    );
    if let (Ok(tag), Ok(msg)) = (env.new_string("OpenCoreStartup"), env.new_string(message)) {
        let _ = env.call_static_method(
            "android/util/Log",
            "d",
            "(Ljava/lang/String;Ljava/lang/String;)I",
            &[(&tag).into(), (&msg).into()],
        );
    }
}

#[no_mangle]
pub extern "system" fn Java_io_opencore_core_Native_nativeWarmGame<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    root: JString<'local>,
    id: JString<'local>,
) {
    let (Ok(root), Ok(id)) = (jstring_arg(&mut env, &root), jstring_arg(&mut env, &id)) else {
        return;
    };
    let start = Instant::now();
    if let Ok(stats) = run_async(prewarm(Path::new(&root), &id)) {
        trace_startup(&mut env, "warm", start, &stats);
    }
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
