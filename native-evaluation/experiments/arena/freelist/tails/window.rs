// Independent replay of percentiles over 32-operation CPU windows; no graphics, queue or energy model.
use std::hint::black_box;
use std::sync::atomic::{Ordering, fence};
#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}
unsafe extern "C" {
    fn clock_gettime(id: i32, t: *mut Timespec) -> i32;
}
fn now() -> u64 {
    let mut t = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    assert_eq!(unsafe { clock_gettime(3, &mut t) }, 0);
    t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
}
fn rand(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s
}
fn main() {
    let mut seed = 3450719u64;
    let mut fs = (0..20).map(|_| FreeList::new(512)).collect::<Vec<_>>();
    let mut live: Vec<(usize, u64, u64)> = Vec::new();
    let mut dur = Vec::with_capacity(2048);
    let mut check = 1u64;
    for w in 0..2304 {
        let b = now();
        fence(Ordering::SeqCst);
        for _ in 0..32 {
            let h = if live.is_empty() || rand(&mut seed) % 100 < 58 {
                let n = 1 + rand(&mut seed) % 48;
                if let Some((j, start)) = fs
                    .iter_mut()
                    .enumerate()
                    .find_map(|(j, f)| f.take(n).map(|s| (j, s)))
                {
                    live.push((j, start, n));
                    j as u64 * 1024 + start
                } else {
                    u64::MAX
                }
            } else {
                let idx = rand(&mut seed) as usize % live.len();
                let (j, s, n) = live.swap_remove(idx);
                fs[j].give(s, n);
                j as u64 * 1024 + s
            };
            check = check.wrapping_mul(0x9e3779b97f4a7c15).wrapping_add(h);
        }
        black_box(check);
        fence(Ordering::SeqCst);
        let elapsed = now() - b;
        if w >= 256 {
            dur.push(elapsed);
        }
    }
    dur.sort_unstable();
    // Nearest rank, n=2048, after 256 untimed-report/warmup windows.
    println!(
        "{},{},{},{},{:016x}",
        dur[1023], dur[1945], dur[2027], dur[2047], check
    );
}
