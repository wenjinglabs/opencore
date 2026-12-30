//! Real public no-receipt launch preflight & prewarm; externally built fixtures.
//! Timing disables allocator bookkeeping; logical live heap measured separately.
use opencore_download::Downloader;
use opencore_install::health::{self, Issue, StartupStats};
use std::alloc::{GlobalAlloc, Layout, System};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::Instant;
use tokio::runtime::Builder;

struct CountingAllocator;
static TRACK: AtomicBool = AtomicBool::new(false);
static LIVE_DELTA: AtomicIsize = AtomicIsize::new(0);
static PEAK_DELTA: AtomicIsize = AtomicIsize::new(0);

fn change(amount: isize) {
    if TRACK.load(Ordering::Relaxed) {
        let live = LIVE_DELTA.fetch_add(amount, Ordering::Relaxed) + amount;
        PEAK_DELTA.fetch_max(live, Ordering::Relaxed);
    }
}
unsafe impl GlobalAlloc for CountingAllocator {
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
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_ptr = unsafe { System.realloc(ptr, layout, new_size) };
        if !new_ptr.is_null() {
            change(new_size as isize - layout.size() as isize);
        }
        new_ptr
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn check_issues(issues: &[Issue], expected: bool) {
    if expected {
        assert!(issues.is_empty(), "{issues:?}");
    } else {
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(
            (issues[0].level, issues[0].code),
            ("ERROR", "ASSET_INDEX_INVALID")
        );
        assert_eq!(issues[0].detail, ".minecraft/assets/indexes/5.json");
    }
}

#[test]
#[ignore = "run through scripts/benchmark_asset_index.py"]
fn asset_index_health_benchmark() {
    let root = PathBuf::from(std::env::var_os("OC_INDEX_BENCH_ROOT").expect("fixture root"));
    let name = std::env::var("OC_INDEX_BENCH_NAME").unwrap();
    let mode = std::env::var("OC_INDEX_BENCH_MODE").unwrap();
    let valid = std::env::var("OC_INDEX_BENCH_VALID").unwrap() == "1";
    let reps: usize = std::env::var("OC_INDEX_BENCH_REPS")
        .unwrap()
        .parse()
        .unwrap();
    assert!(reps >= 8);
    let bytes = std::fs::metadata(root.join("instances/1.20.1/.minecraft/assets/indexes/5.json"))
        .unwrap()
        .len();
    let runtime = Builder::new_current_thread().enable_all().build().unwrap();
    let client = {
        let _guard = runtime.enter();
        Downloader::with_default_config().unwrap()
    };
    let id = "1.20.1";
    // Both modes have the same semantic oracle. Prewarm's public API reports
    // only stats; inspect_launch exposes the actual structural error.
    check_issues(
        &runtime.block_on(health::inspect(&root, id, None, &[], None)),
        valid,
    );

    let call = |measure_heap: bool| {
        LIVE_DELTA.store(0, Ordering::Relaxed);
        PEAK_DELTA.store(0, Ordering::Relaxed);
        TRACK.store(measure_heap, Ordering::Relaxed);
        let start = Instant::now();
        let (issues, stats) = match mode.as_str() {
            "launch" => {
                let mut stats = StartupStats::default();
                let issues = runtime.block_on(health::inspect_launch(
                    &root,
                    id,
                    None,
                    &[],
                    &client,
                    &mut stats,
                ));
                (Some(issues), stats)
            }
            "prewarm" => (None, runtime.block_on(health::prewarm(&root, id))),
            _ => panic!("unknown mode"),
        };
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        TRACK.store(false, Ordering::Relaxed);
        let heap = PEAK_DELTA.load(Ordering::Relaxed);
        assert!(heap >= 0);
        if let Some(issues) = issues {
            check_issues(&issues, valid);
        }
        assert_eq!(stats.jars_checked + stats.jars_reused, 1, "{stats:?}");
        assert_eq!(stats.runtime_verified, 0);
        (elapsed, heap as usize)
    };

    for _ in 0..3 {
        call(false);
    }
    let mut elapsed = Vec::with_capacity(reps);
    for _ in 0..reps {
        elapsed.push(call(false).0);
    }
    // Do not mix allocator tracking overhead into elapsed measurements.
    let mut heap = (0..5).map(|_| call(true).1).collect::<Vec<_>>();
    elapsed.sort_by(f64::total_cmp);
    heap.sort_unstable();
    let median = (elapsed[(reps - 1) / 2] + elapsed[reps / 2]) / 2.0;
    let p90 = elapsed[(reps * 9).div_ceil(10) - 1];
    println!(
        "ASSET_INDEX_BENCH name={name} mode={mode} bytes={bytes} valid={} reps={reps} median_ms={median:.6} p90_ms={p90:.6} min_ms={:.6} max_ms={:.6} median_heap_bytes={} max_heap_bytes={}",
        u8::from(valid), elapsed[0], elapsed[reps - 1], heap[2], heap[4]
    );
}
