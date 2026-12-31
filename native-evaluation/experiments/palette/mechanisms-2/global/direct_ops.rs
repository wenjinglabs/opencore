//! Guardrail only: operations that reuse the saved (unbounded) id builder.
#![allow(dead_code)]
#[path = "paletted.rs.orig"]
mod base;
#[path = "paletted.rs"]
mod cand;
mod cpu_clock;
#[path = "storage.rs.orig"]
mod storage;
use std::hint::black_box;
fn main() {
    let fixtures: Vec<(String, Vec<u32>)> = [1, 2, 16, 32, 256, 257, 512, 4096]
        .into_iter()
        .map(|n| {
            (
                format!("pack{n}"),
                (0..4096).map(|i| (i * 13) % n).collect(),
            )
        })
        .collect();
    for (name, values) in fixtures {
        let a = base::PalettedContainer::from_values(base::Strategy::blocks(17), &values);
        let b = cand::PalettedContainer::from_values(cand::Strategy::blocks(17), &values);
        let x = a.pack();
        let y = b.pack();
        assert_eq!((x.bits, x.palette, x.data), (y.bits, y.palette, y.data));
        let ua = || {
            let mut z = 0;
            for _ in 0..264 {
                let p = black_box(black_box(&a).pack());
                z += p.palette.len();
            }
            z
        };
        let ub = || {
            let mut z = 0;
            for _ in 0..264 {
                let p = black_box(black_box(&b).pack());
                z += p.palette.len();
            }
            z
        };
        for i in 0..15 {
            let time = |f: &dyn Fn() -> usize| {
                let w = std::time::Instant::now();
                let t = cpu_clock::now();
                let x = f();
                (cpu_clock::now() - t, w.elapsed().as_nanos(), x)
            };
            let (x, y) = if i % 2 == 0 {
                (time(&ua), time(&ub))
            } else {
                let y = time(&ub);
                (time(&ua), y)
            };
            assert_eq!(x.2, y.2);
            println!("{name},{i},264,{},{},{},{}", x.0, y.0, x.1, y.1);
        }
    }
}
