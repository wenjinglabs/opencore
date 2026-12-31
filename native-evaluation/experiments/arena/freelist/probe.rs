// Appended beneath either extracted FreeList; independent occupancy oracle and traces.
// Requests in grain units unless a test explicitly uses vertex units.
use std::{
    hint::black_box,
    sync::atomic::{AtomicU64, Ordering},
};
static VISITS: AtomicU64 = AtomicU64::new(0);
fn rand(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s
}
fn fold(s: u64, x: u64) -> u64 {
    s.rotate_left(9).wrapping_mul(0x517cc1b727220a95) ^ x
}
fn oracle(bits: &[bool], n: usize) -> Option<u64> {
    let mut k = 0;
    for (i, &b) in bits.iter().enumerate() {
        if !b {
            k += 1;
            if k == n {
                return Some((i + 1 - n) as u64);
            }
        } else {
            k = 0
        }
    }
    None
}
fn verify(f: &FreeList, bits: &[bool]) {
    let mut avail = vec![false; bits.len()];
    let mut prev = None;
    for (&p, &n) in &f.0 {
        assert!(n > 0);
        assert!(prev.is_none_or(|end| end < p));
        prev = Some(p + n);
        for i in p..p + n {
            assert!(!avail[i as usize]);
            avail[i as usize] = true;
        }
    }
    assert!(bits.iter().zip(avail).all(|(&used, free)| used != free));
}
fn qa() {
    let mut total = 0;
    let mut takes = 0;
    let mut batches = 0;
    let mut hash = 0u64;
    for seed in 1..=64u64 {
        let cap = 512u64;
        let mut f = FreeList::new(cap);
        let mut bits = vec![false; cap as usize];
        let mut live = vec![];
        let mut s = seed * 0x51f1;
        for i in 0..5000 {
            if i % 1000 == 0 {
                // Force the large (>=64) batch merge, in non-address order.
                let mut v = vec![];
                for _ in 0..cap {
                    if let Some(p) = f.take(1) {
                        bits[p as usize] = true;
                        live.push((p, 1));
                    } else {
                        break;
                    }
                }
                let k = live.len().min(150);
                for _ in 0..k {
                    let j = rand(&mut s) as usize % live.len();
                    let (p, n) = live.swap_remove(j);
                    bits[p as usize..(p + n) as usize].fill(false);
                    v.push((p, n));
                }
                if v.len() >= 64 {
                    batches += 1
                };
                f.give_all(v);
                verify(&f, &bits);
            }
            if live.is_empty() || rand(&mut s) % 100 < 63 {
                let n = match rand(&mut s) % 8 {
                    0 => 1,
                    1 => 1 + rand(&mut s) % 128,
                    _ => 1 + rand(&mut s) % 14,
                };
                let want = oracle(&bits, n as usize);
                let got = f.take(n);
                takes += 1;
                assert_eq!(got, want);
                hash = fold(hash, got.unwrap_or(u64::MAX));
                if let Some(p) = got {
                    live.push((p, n));
                    bits[p as usize..(p + n) as usize].fill(true);
                }
            } else {
                let j = rand(&mut s) as usize % live.len();
                let (p, n) = live.swap_remove(j);
                f.give(p, n);
                bits[p as usize..(p + n) as usize].fill(false);
            }
            total += 1;
            if i % 13 == 0 {
                verify(&f, &bits);
            }
        }
        for (p, n) in live {
            f.give(p, n)
        }
        assert_eq!(f, FreeList::new(cap));
    }
    println!("ops={total} take_checks={takes} forced_large_batches={batches} digest={hash:016x}");
}
#[test]
fn joined_neighbors_reopen_a_cached_miss() {
    let mut f = FreeList::new(8);
    assert_eq!(f.take(8), Some(0));
    f.give(1, 2);
    f.give(5, 2);
    assert_eq!(f.take(6), None);
    assert_eq!(f.take(5), None);
    f.give(3, 2);
    assert_eq!(f.take(6), Some(1));
    assert_eq!(f.take(0), None);
}
#[test]
fn batch_reopens_a_cached_miss() {
    let mut f = FreeList::new(512);
    assert_eq!(f.take(512), Some(0));
    for i in (0..256).step_by(2) {
        f.give(i, 1)
    }
    assert_eq!(f.take(2), None);
    f.give_all(
        (1u32..256)
            .step_by(2)
            .rev()
            .map(|i| (u64::from(i), 1))
            .collect(),
    );
    assert_eq!(f.take(256), Some(0));
}
#[test]
fn equality_ignores_miss_history() {
    let mut a = FreeList::new(32);
    let mut b = FreeList::new(32);
    for f in [&mut a, &mut b] {
        f.take(32);
        f.give(3, 1);
        f.give(15, 1);
    }
    assert_eq!(a.take(2), None);
    assert_eq!(a, b);
}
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
const NAMES: [&str; 6] = [
    "repeated_miss256",
    "last_fit256",
    "dense_first_fit",
    "stream_churn",
    "batch_and_descend",
    "empty_page_miss",
];
fn trace(n: usize) -> u64 {
    let mut sum = 0;
    let mut rng = 0x1239804;
    let mut f = FreeList::new(552);
    match n {
        0 | 1 => {
            f.take(552);
            for p in (0..512).step_by(2) {
                f.give(p, 1)
            }
            if n == 1 {
                f.give(520, 32);
            }
            for _ in 0..20_000 {
                let len = 2 + rand(&mut rng) % 10;
                let r = black_box(&mut f).take(black_box(len));
                sum = fold(sum, r.unwrap_or(999));
                if let Some(p) = r {
                    f.give(p, len);
                }
            }
        }
        2 => {
            for _ in 0..120_000 {
                let k = 1 + rand(&mut rng) % 24;
                let at = black_box(&mut f).take(k).unwrap();
                sum = fold(sum, at);
                f.give(at, k);
            }
        }
        3 => {
            let mut live = Vec::new();
            let mut fs: Vec<FreeList> = (0..20).map(|_| FreeList::new(512)).collect();
            for _ in 0..28_000 {
                if live.is_empty() || rand(&mut rng) % 100 < 58 {
                    let k = 1 + rand(&mut rng) % 48;
                    let r = fs
                        .iter_mut()
                        .enumerate()
                        .find_map(|(j, f)| f.take(k).map(|p| (j, p, k)));
                    sum = fold(sum, r.map_or(0xfffffff, |(j, p, _)| (j as u64) * 1024 + p));
                    if let Some(v) = r {
                        live.push(v);
                    }
                } else {
                    let i = rand(&mut rng) as usize % live.len();
                    let (j, p, k) = live.swap_remove(i);
                    fs[j].give(p, k);
                }
            }
        }
        4 => {
            for _ in 0..250 {
                let mut f = FreeList::new(512);
                f.take(512);
                f.give_all((0..512).step_by(2).map(|x| (x, 1)).collect());
                for k in (2..=64).rev() {
                    sum = fold(sum, black_box(&mut f).take(k).unwrap_or(999));
                }
            }
        }
        5 => {
            f.take(552);
            for _ in 0..300_000 {
                sum = fold(
                    sum,
                    black_box(&mut f)
                        .take(1 + rand(&mut rng) % 16)
                        .unwrap_or(999),
                );
            }
        }
        _ => unreachable!(),
    }
    sum
}
fn main() {
    let m = std::env::args().nth(1).unwrap();
    if m == "qa" {
        qa();
        return;
    }
    if m == "metrics" {
        println!("inline_size={}", std::mem::size_of::<FreeList>());
    }
    for (i, name) in NAMES.iter().enumerate() {
        if m == "metrics" {
            VISITS.store(0, Ordering::Relaxed);
            let d = trace(i);
            println!("{name},{},{d:016x}", VISITS.load(Ordering::Relaxed));
        } else {
            black_box(trace(i));
            let start = now();
            let mut d = 0;
            for _ in 0..3 {
                d = fold(d, black_box(trace(i)));
            }
            let elapsed = now() - start;
            println!("{name},{elapsed},{d:016x}");
        }
    }
}
