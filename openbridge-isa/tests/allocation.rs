// SPDX-License-Identifier: Apache-2.0
//! Count allocation calls on the thread running the translation only.
use openbridge_isa::{translate_into, Isa, MAX_OUTPUT};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;

struct Counted;
thread_local! { static CALLS: Cell<usize> = const { Cell::new(0) }; }

#[global_allocator]
static ALLOCATOR: Counted = Counted;

// SAFETY: pass the original pointer and layout to the system allocator.
// The const-initialized counter does not allocate or need a destructor.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.with(|c| c.set(c.get().wrapping_add(1)));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[test]
fn translation_reuses_caller_storage() {
    let x64 = [0x48, 0x89, 0xf8, 0x48, 0x01, 0xf0, 0xc3];
    let arm64 = [0, 0, 1, 0x8b, 0xc0, 0x03, 0x5f, 0xd6];
    let mut out = [0; MAX_OUTPUT];
    let before = CALLS.with(Cell::get);
    for _ in 0..1000 {
        for (isa, bytes) in [(Isa::X64, &x64[..]), (Isa::Arm64, &arm64[..])] {
            assert!(translate_into(isa, black_box(bytes), black_box(&mut out)).is_ok());
            let truncated = &bytes[..bytes.len() - 1];
            assert!(translate_into(isa, black_box(truncated), black_box(&mut out)).is_err());
        }
    }
    assert_eq!(CALLS.with(Cell::get), before);
}
