//! Host-only Core preflight for a trusted, installed test fixture. No game,
//! Java, mod class or processor is executed, and no downloader is created.
use opencore_install::health;
use serde_json::{json, Value};
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::Instant;

// Host example only. Measure peak additional requested live heap relative to
// the beginning of one call, not RSS, allocator reserves or Android memory.
struct MeasuringAllocator;
static TRACK: AtomicBool = AtomicBool::new(false);
static LIVE: AtomicIsize = AtomicIsize::new(0);
static PEAK: AtomicIsize = AtomicIsize::new(0);

fn change(delta: isize) {
    if TRACK.load(Ordering::Relaxed) {
        let live = LIVE.fetch_add(delta, Ordering::Relaxed) + delta;
        PEAK.fetch_max(live, Ordering::Relaxed);
    }
}

// Delegate allocations unchanged to System; only account successful requests.
unsafe impl GlobalAlloc for MeasuringAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            change(layout.size() as isize);
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            change(layout.size() as isize);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
        change(-(layout.size() as isize));
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let ptr = unsafe { System.realloc(ptr, layout, size) };
        if !ptr.is_null() {
            change(size as isize - layout.size() as isize);
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: MeasuringAllocator = MeasuringAllocator;

fn measure<T>(track_heap: bool, call: impl FnOnce() -> T) -> (T, f64, Option<usize>) {
    LIVE.store(0, Ordering::Relaxed);
    PEAK.store(0, Ordering::Relaxed);
    TRACK.store(track_heap, Ordering::Relaxed);
    let started = Instant::now();
    let value = call();
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    TRACK.store(false, Ordering::Relaxed);
    (
        value,
        elapsed_ms,
        track_heap.then(|| PEAK.load(Ordering::Relaxed) as usize),
    )
}

struct Args {
    fixture: PathBuf,
    instance: String,
    prewarm: usize,
    prewarm_first: bool,
    strict: bool,
    timing_only: bool,
}

const USAGE: &str =
    "headless_modpack --fixture DIR --instance ID [--prewarm 0..20] [--prewarm-first] [--strict] [--timing-only]";

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id.as_bytes()[0].is_ascii_alphanumeric()
        && !id.contains("..")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn parse_args(args: impl Iterator<Item = OsString>) -> Result<Args, &'static str> {
    let mut args = args;
    let mut fixture = None;
    let mut instance = None;
    let mut prewarm = None;
    let mut prewarm_first = false;
    let mut strict = false;
    let mut timing_only = false;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--fixture") if fixture.is_none() => {
                fixture = Some(PathBuf::from(args.next().ok_or("missing fixture")?));
            }
            Some("--instance") if instance.is_none() => {
                let id = args
                    .next()
                    .and_then(|os| os.into_string().ok())
                    .filter(|id| valid_id(id))
                    .ok_or("invalid instance ID")?;
                instance = Some(id);
            }
            Some("--prewarm") if prewarm.is_none() => {
                prewarm = Some(
                    args.next()
                        .and_then(|os| os.to_str()?.parse::<usize>().ok())
                        .filter(|&count| count <= 20)
                        .ok_or("prewarm count must be 0..20")?,
                );
            }
            Some("--prewarm-first") if !prewarm_first => prewarm_first = true,
            Some("--strict") if !strict => strict = true,
            Some("--timing-only") if !timing_only => timing_only = true,
            _ => return Err("unknown or duplicate argument"),
        }
    }
    if prewarm_first && prewarm.unwrap_or(0) == 0 {
        return Err("--prewarm-first requires a nonzero --prewarm count");
    }
    Ok(Args {
        fixture: fixture.ok_or("missing fixture")?,
        instance: instance.ok_or("missing instance ID")?,
        prewarm: prewarm.unwrap_or(0),
        prewarm_first,
        strict,
        timing_only,
    })
}

// Reject symlinked structural directories before handing a trusted fixture
// to Core. Core's own path checks, scan limits and receipt rules still apply.
// Missing directories are left for the normal preflight diagnostics.
fn check_fixture(root: &Path, id: &str, prewarm: bool) -> Result<(), &'static str> {
    if !fs::symlink_metadata(root).is_ok_and(|m| m.is_dir()) {
        return Err("fixture must be an existing directory, not a symlink");
    }
    let instance = root.join("instances").join(id);
    let game = instance.join(".minecraft");
    for dir in [
        root.join("instances"),
        instance,
        game.clone(),
        game.join("mods"),
        root.join("runtime"),
        root.join("opencore"),
    ] {
        match fs::symlink_metadata(dir) {
            Ok(meta) if meta.is_dir() => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            _ => return Err("fixture structural path is not a real directory"),
        }
    }
    if prewarm {
        // These are the only existing hint/runtime subdirectories that Core's
        // prewarm may use. Fail closed rather than silently warming a linked
        // cache path. The normal Core publication checks remain in force.
        for dir in [
            root.join("opencore/startup"),
            root.join("runtime/verify-cache"),
            root.join("runtime/blobs"),
            root.join("runtime/extracted"),
        ] {
            match fs::symlink_metadata(dir) {
                Ok(meta) if meta.is_dir() => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                _ => return Err("prewarm cache path is not a real directory"),
            }
        }
        let hint = root.join("opencore/startup").join(format!("{id}.json"));
        match fs::symlink_metadata(hint) {
            Ok(meta) if meta.is_file() => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            _ => return Err("prewarm startup hint is not a regular file"),
        }
    }
    Ok(())
}

fn run_prewarms(args: &Args, rt: &tokio::runtime::Runtime) -> Vec<Value> {
    // Only explicit opt-in on a disposable fixture. Actual prewarm may write
    // its existing advisory startup/runtime verification hints; it skips the
    // managed receipt scan and does not expose an issue list. Do not confuse
    // its first observation with cold disk or its result with launch success.
    let mut prewarm = Vec::with_capacity(args.prewarm);
    for _ in 0..args.prewarm {
        let (stats, elapsed_ms, peak_heap_bytes) = measure(!args.timing_only, || {
            rt.block_on(health::prewarm(&args.fixture, &args.instance))
        });
        prewarm.push(json!({
            "elapsed_ms": elapsed_ms,
            "peak_heap_bytes": peak_heap_bytes,
            "runtime_verified": stats.runtime_verified,
            "jars_reused": stats.jars_reused,
            "jars_checked": stats.jars_checked,
            "mods_reused": stats.mods_reused,
            "mods_opened": stats.mods_opened,
            "graph_reused": stats.graph_reused,
            "published": stats.published,
        }));
    }
    prewarm
}

fn report(args: &Args) -> Result<Value, &'static str> {
    check_fixture(&args.fixture, &args.instance, args.prewarm != 0)?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "could not initialize local Core runtime")?;
    // Optional first operation for no-hint measurements before reading mod ZIPs.
    let first_prewarms = if args.prewarm_first {
        run_prewarms(args, &rt)
    } else {
        Vec::new()
    };
    // The read-only check never creates a Downloader or a startup cache, and
    // returns the actual Core issue codes. Do not print Issue.detail, paths,
    // account data, launch arguments or mod-defined identifiers.
    let (issues, elapsed_ms, peak_heap_bytes) = measure(!args.timing_only, || {
        rt.block_on(health::inspect(
            &args.fixture,
            &args.instance,
            None,
            &[],
            None,
        ))
    });
    let mut issue_counts = BTreeMap::<&str, BTreeMap<&str, usize>>::new();
    for issue in &issues {
        *issue_counts
            .entry(issue.level)
            .or_default()
            .entry(issue.code)
            .or_default() += 1;
    }
    let passed = !issues
        .iter()
        .any(|issue| issue.level == "ERROR" || (args.strict && issue.level == "WARNING"));
    let readonly = json!({
        "elapsed_ms": elapsed_ms,
        "peak_heap_bytes": peak_heap_bytes,
        "issue_counts": issue_counts,
    });
    drop(issues);

    let prewarm = if args.prewarm_first {
        first_prewarms
    } else {
        run_prewarms(args, &rt)
    };
    Ok(json!({
        "schema": 1,
        "scope": "read-only Core health and optional advisory prewarm; no game or mod execution",
        "game_started": false,
        "graphics_tested": false,
        "network_enabled": false,
        "account_accessed": false,
        "prewarm_may_write_hints": args.prewarm != 0,
        "prewarm_first": args.prewarm_first,
        "timings_include_allocator_tracking": !args.timing_only,
        "strict": args.strict,
        "passed": passed,
        "readonly": readonly,
        "prewarm": prewarm,
    }))
}

fn main() -> ExitCode {
    if std::env::args_os().skip(1).eq([OsString::from("--help")]) {
        println!("{USAGE}\nUse --prewarm only on a trusted disposable fixture; it writes advisory hints.");
        return ExitCode::SUCCESS;
    }
    let result = parse_args(std::env::args_os().skip(1)).and_then(|args| report(&args));
    match result {
        Ok(report) => {
            println!("{report}");
            ExitCode::from(u8::from(report["passed"] != true))
        }
        Err(message) => {
            eprintln!("{message}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}
