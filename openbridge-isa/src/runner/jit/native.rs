// SPDX-License-Identifier: Apache-2.0
//! The only native execution boundary. Never accept code from an ELF, a
//! runtime cache file or a guest register. Both paths use the same emitters.
use super::ir::{Plan, SLOTS};

type Entry = unsafe extern "C" fn(*mut u64, *mut u8, usize, *const u8);

#[cfg(openbridge_aot)]
mod linked {
    include!(env!("OPENBRIDGE_AOT_SOURCE"));
}

#[cfg(openbridge_aot)]
use linked::ENTRIES;
#[cfg(not(openbridge_aot))]
const ENTRIES: &[(&[super::ir::Op], Entry)] = &[];

pub(super) fn available() -> bool {
    !ENTRIES.is_empty()
}

pub(super) struct Kernel {
    entry: Entry,
    reads: bool,
    indexed: bool,
    // Own the RX mapping for the entire lifetime of the function pointer.
    _page: Option<Page>,
}

impl Kernel {
    pub(super) fn compile(plan: &Plan, mode: super::Mode) -> Option<(Self, bool)> {
        if !plan.valid() {
            return None;
        }
        let reads = plan.input.is_some();
        let indexed = plan.table().is_some();
        if mode != super::Mode::Jit {
            if let Some(&(_, entry)) = ENTRIES.iter().find(|(ops, _)| *ops == plan.ops) {
                return Some((
                    Self {
                        entry,
                        reads,
                        indexed,
                        _page: None,
                    },
                    true,
                ));
            }
        }
        if !matches!(mode, super::Mode::Jit | super::Mode::Auto) {
            return None;
        }
        let bytes = super::emit(super::host()?, &plan.ops)?;
        let page = Page::map(&bytes)?;
        let entry = page.function();
        Some((
            Self {
                entry,
                reads,
                indexed,
                _page: Some(page),
            },
            false,
        ))
    }

    pub(super) fn run(
        &self,
        slots: &mut [u64; SLOTS],
        bytes: &mut [u8],
        count: usize,
        table: &[u8],
    ) {
        assert!(count > 0 && (!self.reads || bytes.len() >= count));
        assert!(!self.indexed || table.len() == 2048);
        // SAFETY: compile accepts only verified, fixed-address slot operations
        // and one forward byte load with optional in-place store per iteration.
        // The optional read-only table index is proven and masked to 8 bits.
        // Slices are disjoint and valid throughout. No external calls.
        unsafe {
            (self.entry)(
                slots.as_mut_ptr(),
                bytes.as_mut_ptr(),
                count,
                table.as_ptr(),
            )
        }
    }
}

use platform::Page;

#[cfg(not(all(
    any(target_os = "linux", target_os = "macos"),
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
mod platform {
    pub(super) enum Page {}
    impl Page {
        pub(super) fn map(_: &[u8]) -> Option<Self> {
            None
        }
        pub(super) fn function(&self) -> super::Entry {
            match *self {}
        }
    }
}

#[cfg(all(
    any(target_os = "linux", target_os = "macos"),
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod platform {
    use std::{ffi::c_void, ptr};
    unsafe extern "C" {
        fn mmap(
            addr: *mut c_void,
            len: usize,
            prot: i32,
            flags: i32,
            fd: i32,
            offset: i64,
        ) -> *mut c_void;
        fn mprotect(addr: *mut c_void, len: usize, prot: i32) -> i32;
        fn munmap(addr: *mut c_void, len: usize) -> i32;
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        fn sys_icache_invalidate(addr: *mut c_void, len: usize);
    }
    const READ: i32 = 1;
    const WRITE: i32 = 2;
    const EXEC: i32 = 4;
    const PRIVATE: i32 = 2;
    #[cfg(target_os = "linux")]
    const ANON: i32 = 0x20;
    #[cfg(target_os = "macos")]
    const ANON: i32 = 0x1000;

    pub(super) struct Page(*mut c_void, usize);
    impl Page {
        pub(super) fn map(code: &[u8]) -> Option<Self> {
            if code.is_empty() || code.len() > 4096 {
                return None;
            }
            // SAFETY: anonymous private memory, initially non-executable.
            // mmap/munmap round the length to the host's page granularity.
            unsafe {
                let ptr = mmap(
                    ptr::null_mut(),
                    code.len(),
                    READ | WRITE,
                    PRIVATE | ANON,
                    -1,
                    0,
                );
                if ptr as isize == -1 {
                    return None;
                }
                let page = Self(ptr, code.len());
                if ptr.is_null() {
                    return None;
                }
                ptr::copy_nonoverlapping(code.as_ptr(), ptr.cast(), code.len());
                if mprotect(ptr, code.len(), READ | EXEC) != 0 {
                    return None;
                }
                #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
                sys_icache_invalidate(ptr, code.len());
                #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
                flush(ptr as usize, code.len());
                Some(page)
            }
        }

        pub(super) fn function(&self) -> super::Entry {
            // SAFETY: the page is RX, contains a complete native leaf
            // function emitted for this ABI and remains owned by Kernel.
            unsafe { std::mem::transmute::<*mut c_void, super::Entry>(self.0) }
        }
    }
    impl Drop for Page {
        fn drop(&mut self) {
            // SAFETY: the mapping is uniquely owned and no entry escapes Kernel.
            unsafe {
                munmap(self.0, self.1);
            }
        }
    }

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    unsafe fn flush(start: usize, len: usize) {
        use std::arch::asm;
        // Clean D-cache to PoU, then invalidate I-cache. CTR_EL0 reports
        // log2(words per line) separately for I and D caches.
        let ctr: u64;
        unsafe {
            asm!("mrs {}, ctr_el0",out(reg) ctr);
            let d = 4usize << ((ctr >> 16) & 15);
            let i = 4usize << (ctr & 15);
            for p in ((start & !(d - 1))..start + len).step_by(d) {
                asm!("dc cvau, {}",in(reg) p);
            }
            asm!("dsb ish");
            for p in ((start & !(i - 1))..start + len).step_by(i) {
                asm!("ic ivau, {}",in(reg) p);
            }
            asm!("dsb ish", "isb");
        }
    }
}
