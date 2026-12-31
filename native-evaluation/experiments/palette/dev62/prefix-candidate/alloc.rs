//! Single-thread fixture only. Track requested sizes, not allocator arenas or process RSS.
//! A successful realloc replaces its old logical allocation; possible internal copy peak
//! and allocator metadata are deliberately not counted.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
pub struct Meter;
static ON: AtomicBool = AtomicBool::new(false);
static CALLS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
fn add(old: usize, new: usize) {
    if !ON.load(Relaxed) {
        return;
    }
    CALLS.fetch_add(1, Relaxed);
    BYTES.fetch_add(new, Relaxed);
    LIVE.fetch_sub(old, Relaxed);
    let now = LIVE.fetch_add(new, Relaxed) + new;
    PEAK.fetch_max(now, Relaxed);
}
// SAFETY: forward every call and layout unchanged. Accounting allocates nothing.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            add(0, layout.size());
        }
        p
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(layout) };
        if !p.is_null() {
            add(0, layout.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        if ON.load(Relaxed) {
            LIVE.fetch_sub(layout.size(), Relaxed);
        }
        unsafe { System.dealloc(p, layout) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let r = unsafe { System.realloc(p, l, n) };
        if !r.is_null() {
            add(l.size(), n);
        }
        r
    }
}
pub fn measure<F: FnOnce()>(f: F) -> (usize, usize, usize) {
    for a in [&CALLS, &BYTES, &LIVE, &PEAK] {
        a.store(0, Relaxed);
    }
    ON.store(true, Relaxed);
    f();
    ON.store(false, Relaxed);
    assert_eq!(
        LIVE.load(Relaxed),
        0,
        "TLS must be primed before measurement"
    );
    (CALLS.load(Relaxed), BYTES.load(Relaxed), PEAK.load(Relaxed))
}
