//! Optional repeat on the Linux x86_64 bench host only: thread CPU time (not wall time).
#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
pub fn now() -> u128 {
    use std::ffi::{c_int, c_long};
    #[repr(C)]
    struct Timespec {
        sec: c_long,
        nsec: c_long,
    }
    unsafe extern "C" {
        fn clock_gettime(id: c_int, ts: *mut Timespec) -> c_int;
    }
    let mut ts = Timespec { sec: 0, nsec: 0 };
    // Linux CLOCK_THREAD_CPUTIME_ID = 3; valid uniquely borrowed timespec pointer.
    assert_eq!(unsafe { clock_gettime(3, &mut ts) }, 0);
    (ts.sec as u128) * 1_000_000_000 + ts.nsec as u128
}
#[cfg(not(all(target_os = "linux", target_pointer_width = "64")))]
compile_error!("Only the optional thread-cpu feature requires a 64-bit Linux host");
