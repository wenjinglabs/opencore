//! Save-path regression: actual PalettedContainer::pack, inputs already resident.
use std::{hint::black_box, time::Instant};
#[repr(C)]
struct Timespec {
    sec: i64,
    nsec: i64,
}
unsafe extern "C" {
    fn clock_gettime(clock: i32, tp: *mut Timespec) -> i32;
}
fn cpu_ns() -> u64 {
    let mut t = Timespec { sec: 0, nsec: 0 };
    assert_eq!(unsafe { clock_gettime(3, &mut t) }, 0);
    t.sec as u64 * 1_000_000_000 + t.nsec as u64
}
const N: usize = 4096;
const CASES: [&str; 8] = [
    "uniform",
    "checker2",
    "low32",
    "high32",
    "broad32",
    "dense512",
    "late257",
    "unique4096",
];
fn values(kind: usize) -> Vec<u32> {
    (0..N)
        .map(|i| match kind {
            0 => 7,
            1 => (i % 2) as u32,
            2 => (i % 32) as u32,
            3 => 65000 + (i % 32) as u32,
            4 => (i % 32 * 2001) as u32,
            5 => (i * 37 % 512) as u32,
            6 => {
                if i < N - 257 {
                    9
                } else {
                    33000 + (i - (N - 257)) as u32
                }
            }
            7 => (i * 733 % 4096) as u32,
            _ => unreachable!(),
        })
        .collect()
}
fn b_run(s: &base::paletted::PalettedContainer) -> (u128, u64, u64) {
    let cpu = cpu_ns();
    let t = Instant::now();
    let mut chk = 0;
    for _ in 0..1024 {
        let p = black_box(black_box(s).pack());
        chk += p.palette.len() as u64 + u64::from(p.bits);
    }
    (t.elapsed().as_nanos(), cpu_ns() - cpu, chk)
}
fn c_run(s: &trial::paletted::PalettedContainer) -> (u128, u64, u64) {
    let cpu = cpu_ns();
    let t = Instant::now();
    let mut chk = 0;
    for _ in 0..1024 {
        let p = black_box(black_box(s).pack());
        chk += p.palette.len() as u64 + u64::from(p.bits);
    }
    (t.elapsed().as_nanos(), cpu_ns() - cpu, chk)
}
fn main() {
    for (i, name) in CASES.iter().enumerate() {
        let v = values(i);
        let b = base::paletted::PalettedContainer::from_values(
            base::paletted::Strategy::blocks(16),
            &v,
        );
        let c = trial::paletted::PalettedContainer::from_values(
            trial::paletted::Strategy::blocks(16),
            &v,
        );
        let (x, y) = (b.pack(), c.pack());
        assert_eq!((x.palette, x.bits, x.data), (y.palette, y.bits, y.data));
        assert_eq!(b_run(&b).2, c_run(&c).2); // primed lookup/TLS before samples
        for k in 0..13 {
            let (a, b) = if k % 2 == 0 {
                (b_run(&b), c_run(&c))
            } else {
                let b1 = c_run(&c);
                let a1 = b_run(&b);
                (a1, b1)
            };
            assert_eq!(a.2, b.2);
            println!("pair,{name},{k},{},{},{},{},{}", a.0, b.0, a.1, b.1, a.2);
        }
    }
}
