//! Isolated, asset-free constructor A/B on deterministic data; fixed source pin.
#![allow(dead_code)]
#[cfg(count_alloc)]
mod alloc;
#[path = "paletted.rs.orig"]
mod base;
#[path = "paletted.rs"]
mod cand;
#[cfg(not(count_alloc))]
mod cpu_clock;
#[path = "storage.rs.orig"]
mod storage;
#[cfg(count_alloc)]
#[global_allocator]
static METER: alloc::Meter = alloc::Meter;
use std::hint::black_box;

const NAMES: &[&str] = &[
    "uniform",
    "checker2",
    "local32",
    "local256",
    "dense257",
    "dense4096",
    "late257",
    "sparse512",
    "biomes8",
    "biomes9",
    "biomes9late",
    "mixed",
];
struct Input {
    biomes: bool,
    val: Vec<u32>,
}
fn fixtures() -> Vec<Input> {
    (0..11)
        .map(|k| {
            let b = k >= 8;
            let n = if b { 64 } else { 4096 };
            let val = (0..n)
                .map(|i| match k {
                    0 => 7,
                    1 => i % 2,
                    2 => (i * 13) % 32,
                    3 => (i * 17) % 256,
                    4 => (i * 13) % 257,
                    5 => (i * 757) % 4096,
                    6 => {
                        if i == n - 1 {
                            256
                        } else {
                            i % 256
                        }
                    }
                    7 => 70000 + ((i * 17) % 512) * 23,
                    8 => i % 8,
                    9 => i % 9,
                    10 => {
                        if i == n - 1 {
                            8
                        } else {
                            i % 8
                        }
                    }
                    _ => unreachable!(),
                })
                .collect();
            Input { biomes: b, val }
        })
        .collect()
}
#[inline(never)]
fn run<const PATCH: bool>(f: &[Input], k: usize, reps: usize) -> u64 {
    let mut sum = 0;
    for i in 0..reps {
        let x = black_box(&f[if k == 11 { i % 11 } else { k }]);
        let v = &x.val;
        let t = (i * 97) % v.len();
        sum += if PATCH {
            let s = if x.biomes {
                cand::Strategy::biomes(12)
            } else {
                cand::Strategy::blocks(17)
            };
            let v = black_box(cand::PalettedContainer::from_values(s, v));
            u64::from(v.bits()) + u64::from(v.get(t))
        } else {
            let s = if x.biomes {
                base::Strategy::biomes(12)
            } else {
                base::Strategy::blocks(17)
            };
            let v = black_box(base::PalettedContainer::from_values(s, v));
            u64::from(v.bits()) + u64::from(v.get(t))
        };
    }
    sum
}
#[cfg(not(count_alloc))]
fn time<const PATCH: bool>(f: &[Input], k: usize, n: usize) -> (u64, u128, u128) {
    let wall = std::time::Instant::now();
    let cpu = cpu_clock::now();
    let check = run::<PATCH>(f, k, n);
    (check, cpu_clock::now() - cpu, wall.elapsed().as_nanos())
}
fn main() {
    let f = fixtures();
    for (k, name) in NAMES.iter().enumerate() {
        assert_eq!(run::<false>(&f, k, 22), run::<true>(&f, k, 22));
        #[cfg(count_alloc)]
        {
            let n = if k == 11 { 11 } else { 1 };
            let a = alloc::measure(|| {
                black_box(run::<false>(&f, k, n));
            });
            let b = alloc::measure(|| {
                black_box(run::<true>(&f, k, n));
            });
            println!("{name},{n},{},{},{},{},{},{}", a.0, a.1, a.2, b.0, b.1, b.2);
        }
        #[cfg(not(count_alloc))]
        {
            let reps = if (8..11).contains(&k) { 8192 } else { 264 };
            for pair in 0..15 {
                let (a, b) = if pair % 2 == 0 {
                    (time::<false>(&f, k, reps), time::<true>(&f, k, reps))
                } else {
                    let b = time::<true>(&f, k, reps);
                    (time::<false>(&f, k, reps), b)
                };
                assert_eq!(a.0, b.0);
                println!("{name},{pair},{reps},{},{},{},{}", a.1, b.1, a.2, b.2);
            }
        }
    }
}
