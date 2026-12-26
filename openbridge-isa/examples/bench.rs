// SPDX-License-Identifier: Apache-2.0
//! Host-side translation cost only. No translated bytes are executed.
use openbridge_isa::{translate_into, Isa, MAX_OUTPUT};
use std::hint::black_box;
use std::time::Instant;

fn measure(name: &str, isa: Isa, input: &[u8]) {
    let mut buf = [0; MAX_OUTPUT];
    let size = translate_into(isa, input, &mut buf).unwrap();
    let iterations = 1_000_000 / input.len();
    let mut samples = [0.0_f64; 9];
    for sample in &mut samples {
        let now = Instant::now();
        for _ in 0..iterations {
            let n = translate_into(black_box(isa), black_box(input), black_box(&mut buf)).unwrap();
            black_box(&buf[..n]);
        }
        *sample = now.elapsed().as_secs_f64() * 1e9 / iterations as f64;
    }
    samples.sort_by(f64::total_cmp);
    println!(
        "{name:12} {isa:?} {} -> {size} bytes, median {:.1} ns/function",
        input.len(),
        samples[4]
    );
}

fn pair(name: &str, body: &[u8]) {
    let input = [&[0x48, 0x89, 0xf8], body, &[0xc3]].concat();
    let mut arm = [0; MAX_OUTPUT];
    let n = translate_into(Isa::X64, &input, &mut arm).unwrap();
    measure(name, Isa::X64, &input);
    measure(name, Isa::Arm64, &arm[..n]);
}

fn main() {
    let ops = [
        0x48, 0x01, 0xf0, 0x48, 0x31, 0xf0, 0x48, 0x0f, 0xaf, 0xc6, 0x48, 0xc1, 0xc8, 17,
    ];
    pair("arithmetic", &ops);
    pair("long", &ops.repeat(64));
    if !std::env::args().any(|s| s == "--straight-only") {
        // For each block, skip its arithmetic when x is unsigned-below y.
        let block = [&[0x48, 0x39, 0xf0, 0x72, ops.len() as u8][..], &ops].concat();
        pair("conditional", &block);
        pair("64 branches", &block.repeat(64));
    }
}
