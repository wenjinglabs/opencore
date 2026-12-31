//! Asset-free whole-construction experiment; two distinct upstream modules in one executable.
use dense_probe::paletted as cand;
use section_probe::paletted as base;
use std::hint::black_box;
#[cfg(feature = "count-allocs")]
mod alloc;
#[cfg(feature = "count-allocs")]
#[global_allocator]
static ALLOC: alloc::Meter = alloc::Meter;

const N: usize = 4096;
const NAMES: [&str; 9] = [
    "uniform",
    "checker2",
    "low32",
    "high32",
    "broad32",
    "hash32",
    "dense512",
    "mix",
    "late_flash",
];
fn fixtures() -> Vec<Vec<u32>> {
    let mut f: Vec<Vec<u32>> = (0..9).map(|_| vec![7; N]).collect();
    for i in 0..N {
        f[1][i] = (i % 2) as u32;
        f[2][i] = (i % 32) as u32;
        f[3][i] = 65000 + (i % 32) as u32;
        f[4][i] = ((i % 32) * 2101) as u32;
        f[5][i] = 70000 + (i % 32) as u32;
        f[6][i] = ((i * 37) % 512) as u32;
        f[8][i] = if i < N - 64 { 7 } else { (i % 64) as u32 };
    }
    f
}
fn base_build(input: &[u32]) -> base::PalettedContainer {
    base::PalettedContainer::from_values(base::Strategy::blocks(16), input)
}
fn cand_build(input: &[u32]) -> cand::PalettedContainer {
    cand::PalettedContainer::from_values(cand::Strategy::blocks(16), input)
}
fn idx(cohort: usize, j: usize) -> usize {
    if cohort == 7 {
        [0, 1, 2, 3, 4, 5, 6, 8][j % 8]
    } else {
        cohort
    }
}
fn run<const PATCH: bool>(f: &[Vec<u32>], kind: usize, rounds: usize) -> u64 {
    let mut sum = 0;
    for j in 0..rounds {
        let a = black_box(f[idx(kind, j)].as_slice());
        let i = (j * 97) % N;
        sum += if PATCH {
            let s = black_box(cand_build(a));
            u64::from(s.get(i)) + u64::from(s.bits())
        } else {
            let s = black_box(base_build(a));
            u64::from(s.get(i)) + u64::from(s.bits())
        };
    }
    sum
}
fn validate(f: &[Vec<u32>]) {
    for x in f {
        let a = base_build(x);
        let b = cand_build(x);
        assert_eq!(a.to_wire(), b.to_wire());
        let p = a.pack();
        let q = b.pack();
        assert_eq!((p.palette, p.bits, p.data), (q.palette, q.bits, q.data));
        for (i, &v) in x.iter().enumerate() {
            assert_eq!(a.get(i), v);
            assert_eq!(b.get(i), v);
        }
    }
}
#[cfg(feature = "thread-cpu")]
#[path = "../cpu_clock.rs"]
mod cpu_clock;
#[cfg(not(feature = "count-allocs"))]
fn time<const PATCH: bool>(f: &[Vec<u32>], k: usize) -> (u128, u64) {
    #[cfg(not(feature = "thread-cpu"))]
    let t = std::time::Instant::now();
    #[cfg(feature = "thread-cpu")]
    let t = cpu_clock::now();
    let checksum = run::<PATCH>(f, k, 256);
    #[cfg(not(feature = "thread-cpu"))]
    let elapsed = t.elapsed().as_nanos();
    #[cfg(feature = "thread-cpu")]
    let elapsed = cpu_clock::now() - t;
    (elapsed, checksum)
}
fn main() {
    let f = fixtures();
    validate(&f);
    println!("Exact wire/saved struct/cell parity passed on all input patterns.");
    for (k, name) in NAMES.iter().enumerate() {
        assert_eq!(run::<true>(&f, k, 16), run::<false>(&f, k, 16)); // prime per-module TLS
        #[cfg(not(feature = "count-allocs"))]
        {
            for n in 0..11 {
                let (a, b) = if n % 2 == 0 {
                    let a = time::<false>(&f, k);
                    let b = time::<true>(&f, k);
                    (a, b)
                } else {
                    let b = time::<true>(&f, k);
                    let a = time::<false>(&f, k);
                    (a, b)
                };
                assert_eq!(a.1, b.1);
                println!("time,{name},{n},{},{}", a.0, b.0);
            }
        }
        #[cfg(feature = "count-allocs")]
        {
            let reps = if k == 7 { 8 } else { 1 };
            let a = alloc::measure(|| {
                black_box(run::<false>(&f, k, reps));
            });
            let b = alloc::measure(|| {
                black_box(run::<true>(&f, k, reps));
            });
            println!(
                "alloc,{name},builds={reps},base(calls;total_requested_B;peak_requested_B)={a:?},candidate={b:?}"
            );
        }
    }
}
