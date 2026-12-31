# Bitset CPU face-bucket run emission

**Evaluation only**. This replaces the previous partial one-pass optimization, which improved the dense path but regressed the material-filtered fallback. The exact pinned original is still the A baseline. It is not a comparison against a released engine.

## Provenance

- Starling, MIT, pin `97dd36553a67cbd7af3038603464f7725b9efaa0`.
- `crates/horizon-client-render/src/mesher/sides.rs` Git blob `42e0954715625405fcb201252fd9b0f1c1a3a147`, SHA-256 `1415d250ec0fe35fee75de7bd3cae14907a9670088db3fe8710f2192d3a38d39`.
- Candidate SHA-256 `af192f62ef63000142f69484dac0d7198a354dd372472143bbae63e6a897e037`.
- Copyright (c) 2026 Ludovic Marie and the Horizon contributors. See existing upstream MIT license and THIRD_PARTY_NOTICES in this repository's native evaluation. No copyrighted game assets or full renderer source are distributed.

## Algorithm

Use an occupancy bit per nonempty slot (the adjacent cumulative counts differ, including the first against zero). Empty and single nonempty meshes bypass the general mask-building path. Evaluate the pure visibility predicate at each of seven fixed bucket indices, allowing concrete eye axes and signs. Expand those bits to the grouped (seven opaque then seven cutout) or interleaved (two material slots per bucket) arrangement and filter against the requested material (both when unsplit).

Let `drawn = selected & occupied`, `hidden = occupied & !selected`. The first bit in `drawn` starts a run. The nearest set bit in `hidden` at or after that start terminates it, or the final endpoint if none exists. Clear processed bits and repeat. Empty hidden slots cannot break a run. The start/count calculation uses the same cumulative endpoints as upstream. All generated shift counts and endpoint indices are bounded. In particular, `drawn != 0` means `first < 14`, and `hidden` never contains the first drawn bit; `first < stop <= 14`. A malformed table is not accepted as a valid cache by this experiment, but the algorithm does not require new monotonicity assumptions to emit the same wrapping release-build range sequence.

The predicate passed to `runs` is private, currently pure (`visible_from`, `every`); the order/count of predicate evaluations changes, not the drawing callbacks. No float threshold operations, geometry, draw coverage, sorting, fog, lighting, GPU culling policy, or per-section format change. No persistent storage or heap allocation.

## Reproduce

The isolated exact-source harness checks Git blob and SHA-256, applies the patch, extracts real functions/types from both sources and removes only the optional serialization derives. It checks an independently specified ordered range oracle, all occupancy patterns and visibility masks on the original target path, other layers/grouping cases, margin signed zero/NaN/infinite values, water mirror, and u32 extremes. It is not a whole renderer test.

```sh
python3 prepare.py /path/to/pinned/crates/horizon-client-render/src/mesher/sides.rs harness.rs
rustc --edition 2024 -C opt-level=3 -C codegen-units=1 harness.rs -o sides-bench
./sides-bench oracle
taskset -c 7 ./sides-bench bench 128 24 > host.csv
rustc --edition 2024 -C opt-level=3 -C codegen-units=1 --target aarch64-linux-android --emit=obj harness.rs -o sides-android.o
```

Select an available CPU for isolated timing. Recorded toolchain Rust 1.97.0 `2d8144b78` LLVM22.1.6, shared Intel Xeon Platinum 8573C x86_64 cloud, CPU 7. Thread CPU time for equal A and B, ordered callback checksum verified for each batch. 24 alternating pairs with 1,024 deterministic records x 128 repeats; cases have no gameplay weights. Physical phone, GPU usage, power, memory footprint and sustained frame time have not been measured, and compiling the ARM64 relocatable object is not an ARM64 runtime test.

## Recorded results

`oracle.txt`: 2,315,264 explicit-mask triples and 98,304 geometry/every triples matched exactly. Independent QA on the frozen patch passed 2,490,368 masks, 574,992 camera/mirror, 504 every/visible cases and 147,456 adversarial nonmonotone release tables. The candidate compiled as an AArch64 Android ELF relocatable object.

`host.csv`: 24 balanced pairs. Old/new are median thread ns/query; paired percentage uses the median per-pair relative duration, not the ratio of those medians.

| Case | Old (ns) | New (ns) | Paired duration | Faster pairs |
|---|---:|---:|---:|---:|
| Dense ungrouped all | 72.36 | 27.55 | -60.93% | 24/24 |
| Opaque slots only | 46.12 | 24.71 | -44.64% | 22/24 |
| Sparse ungrouped all | 35.07 | 24.89 | -32.19% | 15/24 |
| Unsplit one bucket | 16.43 | 6.83 | -54.08% | 19/24 |
| Empty | 12.17 | 3.93 | -66.86% | 22/24 |
| Ungrouped material-filtered | 59.28 | 42.03 | -27.84% | 19/24 |
| Grouped all | 137.59 | 37.92 | -73.56% | 24/24 |
| Grouped material-filtered | 95.06 | 23.52 | -76.52% | 24/24 |

The earlier fallback regression is absent in this host run. The prior partial optimization is not the baseline of this table. Retain evaluation-only status until representative ARM64 execution validates correctness and performance; all cases are synthetic, host timing variability is considerable and an actual GPU-culling branch may bypass these functions entirely. Inlining, layout/compiler differences, camera patterns and draw callback work are relevant to integrated measurements.
