//! Synthetic section-rotation workload using actual palette code, not a game tick or FPS test.
use std::{hint::black_box, time::Instant};
const CELLS: usize = 4096;
const SECTIONS: usize = 128;
const RESIDENT: usize = 32;
const ROUNDS: usize = 8;
const PAIRS: usize = 13;
const PROFILES: [&str; 3] = ["terrain", "modded_mixed", "sparse_and_late"];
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
    // Linux CLOCK_THREAD_CPUTIME_ID, this benchmark runs on x86_64 Linux.
    assert_eq!(unsafe { clock_gettime(3, &mut t) }, 0);
    t.sec as u64 * 1_000_000_000 + t.nsec as u64
}
fn mix(x: u32) -> u32 {
    let x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
    let x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}
// Explicit artificial distributions, no claim these match any actual world or modpack.
fn fill(profile: usize, serial: usize, i: usize) -> u32 {
    let case = match profile {
        0 => {
            if serial % 8 < 5 {
                0
            } else if serial % 8 < 7 {
                1
            } else {
                2
            }
        }
        1 => [0, 1, 2, 3, 4, 5, 6, 7][serial % 8],
        2 => [2, 3, 4, 5, 7, 8, 9, 10][serial % 8],
        _ => unreachable!(),
    };
    let x = mix((serial * CELLS + i) as u32);
    match case {
        0 => (serial % 4) as u32,
        1 => ((i / 256 + serial) % 4) as u32,
        2 => 65000 + (x % 32),
        3 => x % 512,
        4 => (x % 32) * 2001,
        5 => {
            if i < CELLS - 300 {
                7
            } else {
                ((i - (CELLS - 300)) + 33000) as u32
            }
        }
        6 => {
            if i < CELLS - 1 {
                7
            } else {
                180
            }
        }
        7 => ((x % 4096) + 20000) as u32,
        8 => 60000 + (x % 32),
        9 => x % 32,
        10 => 65500 + (x % 35),
        _ => unreachable!(),
    }
}
fn inputs(profile: usize) -> Vec<Vec<u32>> {
    (0..SECTIONS)
        .map(|s| (0..CELLS).map(|i| fill(profile, s, i)).collect())
        .collect()
}
trait Store: Sized {
    fn build(v: &[u32]) -> Self;
    fn set(&mut self, index: usize, v: u32) -> u32;
    fn get(&self, i: usize) -> u32;
    fn heap_bytes(&self) -> usize;
}
impl Store for base::paletted::PalettedContainer {
    fn build(v: &[u32]) -> Self {
        Self::from_values(base::paletted::Strategy::blocks(16), v)
    }
    fn set(&mut self, index: usize, v: u32) -> u32 {
        self.set(index, v)
    }
    fn get(&self, i: usize) -> u32 {
        self.get(i)
    }
    fn heap_bytes(&self) -> usize {
        self.heap_bytes()
    }
}
impl Store for trial::paletted::PalettedContainer {
    fn build(v: &[u32]) -> Self {
        Self::from_values(trial::paletted::Strategy::blocks(16), v)
    }
    fn set(&mut self, index: usize, v: u32) -> u32 {
        self.set(index, v)
    }
    fn get(&self, i: usize) -> u32 {
        self.get(i)
    }
    fn heap_bytes(&self) -> usize {
        self.heap_bytes()
    }
}
fn validate(inp: &[Vec<u32>]) {
    for (s, v) in inp.iter().enumerate() {
        let mut b =
            base::paletted::PalettedContainer::from_values(base::paletted::Strategy::blocks(16), v);
        let mut c = trial::paletted::PalettedContainer::from_values(
            trial::paletted::Strategy::blocks(16),
            v,
        );
        assert_eq!(b.to_wire(), c.to_wire());
        let at = s * 97 % CELLS;
        let val = (s % 5 + 40000) as u32;
        assert_eq!(b.set(at, val), c.set(at, val));
        assert_eq!(b.to_wire(), c.to_wire());
        for (i, &value) in v.iter().enumerate() {
            let expected = if i == at { val } else { value };
            assert_eq!(b.get(i), expected);
            assert_eq!(c.get(i), expected)
        }
        let (x, y) = (b.pack(), c.pack());
        assert_eq!((x.palette, x.bits, x.data), (y.palette, y.bits, y.data));
    }
}
fn work<T: Store>(inp: &[Vec<u32>]) -> (u64, usize) {
    let mut checksum = 0u64;
    let mut slots: Vec<T> = Vec::with_capacity(RESIDENT);
    for s in 0..SECTIONS * ROUNDS {
        let mut a = T::build(black_box(&inp[s % SECTIONS]));
        if s % 3 != 0 {
            let at = s * 97 % CELLS;
            checksum += u64::from(a.set(at, (s % 5 + 40000) as u32));
        }
        checksum += u64::from(a.get((s * 67) % CELLS));
        if slots.len() < RESIDENT {
            slots.push(a)
        } else {
            slots[s % RESIDENT] = a;
        }
    }
    let last = slots.iter().map(Store::heap_bytes).sum();
    black_box(&slots);
    (checksum, last)
}
fn timed<T: Store>(inp: &[Vec<u32>]) -> (u128, u64, u64, usize) {
    let c = cpu_ns();
    let t = Instant::now();
    let (sum, bytes) = work::<T>(inp);
    let wall = t.elapsed().as_nanos();
    let cpu = cpu_ns() - c;
    (wall, cpu, sum, bytes)
}
fn main() {
    for (p, name) in PROFILES.iter().enumerate() {
        let inp = inputs(p);
        validate(&inp);
        let a = work::<base::paletted::PalettedContainer>(&inp);
        let b = work::<trial::paletted::PalettedContainer>(&inp);
        assert_eq!(a.0, b.0);
        for round in 0..PAIRS {
            let (a, b) = if round % 2 == 0 {
                (
                    timed::<base::paletted::PalettedContainer>(&inp),
                    timed::<trial::paletted::PalettedContainer>(&inp),
                )
            } else {
                let b = timed::<trial::paletted::PalettedContainer>(&inp);
                let a = timed::<base::paletted::PalettedContainer>(&inp);
                (a, b)
            };
            assert_eq!(a.2, b.2);
            println!(
                "pair,{name},{round},{},{},{},{},{},{},{}",
                a.0, b.0, a.1, b.1, a.2, a.3, b.3
            );
        }
    }
}
