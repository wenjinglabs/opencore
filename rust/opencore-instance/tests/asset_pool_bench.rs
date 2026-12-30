//! Dedicated host benchmark for the real public asset_pool() function.
//! Fixture generation is external; the allocator measures only each API call.
use opencore_instance::asset_pool;
use std::alloc::{GlobalAlloc, Layout, System};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

struct CountingAllocator;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn add(size: usize) {
    let now = LIVE.fetch_add(size, Ordering::SeqCst) + size;
    PEAK.fetch_max(now, Ordering::SeqCst);
}

fn subtract(size: usize) {
    LIVE.fetch_sub(size, Ordering::SeqCst);
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            add(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            add(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
        subtract(layout.size());
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_ptr = unsafe { System.realloc(ptr, layout, new_size) };
        if !new_ptr.is_null() {
            if new_size >= layout.size() {
                add(new_size - layout.size());
            } else {
                subtract(layout.size() - new_size);
            }
        }
        new_ptr
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
#[ignore = "run via scripts/benchmark_asset_pool.py; external fixture and allocator instrumentation"]
fn asset_pool_index_benchmark() {
    let root = PathBuf::from(std::env::var_os("OPENCORE_ASSET_BENCH_ROOT").expect("fixture root"));
    let name = std::env::var("OPENCORE_ASSET_BENCH_NAME").expect("fixture name");
    let size: usize = std::env::var("OPENCORE_ASSET_BENCH_SIZE")
        .unwrap()
        .parse()
        .unwrap();
    let expect_equal = std::env::var("OPENCORE_ASSET_BENCH_EQUAL").unwrap() == "1";
    let reps: usize = std::env::var("OPENCORE_ASSET_BENCH_REPS")
        .unwrap()
        .parse()
        .unwrap();
    assert!(reps >= 12);
    let instance = root.join("instances/one");
    let pool = root.join("opencore/asset-pools").join("b".repeat(64));

    let call = || {
        // Logical live requested heap bytes, not allocator reserve/RSS.
        // All setup/result assertions remain outside this measured segment.
        let before = LIVE.load(Ordering::SeqCst);
        PEAK.store(before, Ordering::SeqCst);
        let start = Instant::now();
        let result = asset_pool(&root, &instance, "5");
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        let heap_delta = PEAK.load(Ordering::SeqCst).saturating_sub(before);
        if expect_equal {
            assert_eq!(result.unwrap().as_deref(), Some(pool.as_path()));
        } else {
            assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::InvalidData);
        }
        (ms, heap_delta)
    };

    // First call after process startup; external fixture writes may already
    // have warmed the page cache. No cold-disk claim.
    let (first_ms, first_heap) = call();
    for _ in 0..3 {
        call();
    }
    let mut elapsed = Vec::with_capacity(reps);
    let mut heap = Vec::with_capacity(reps);
    for _ in 0..reps {
        let (t, b) = call();
        elapsed.push(t);
        heap.push(b);
    }
    elapsed.sort_by(f64::total_cmp);
    heap.sort_unstable();
    let median = (elapsed[(reps - 1) / 2] + elapsed[reps / 2]) / 2.0;
    let p90 = elapsed[(reps * 9).div_ceil(10) - 1];
    let heap_median = (heap[(reps - 1) / 2] + heap[reps / 2]) / 2;
    println!(
        "ASSET_POOL_BENCH name={name} bytes={size} equal={} reps={reps} first_ms={first_ms:.6} median_ms={median:.6} p90_ms={p90:.6} min_ms={:.6} max_ms={:.6} first_heap_bytes={first_heap} median_heap_bytes={heap_median} max_heap_bytes={}",
        u8::from(expect_equal), elapsed[0], elapsed[reps - 1], heap[reps - 1]
    );
}
