# CPU face-bucket run emission (evaluation only)

**Do not enable by default.** On the shared x86-64 host this candidate reduced the isolated CPU cost of emitting draw ranges for a mixed-material, single-pass synthetic mesh, but the ungrouped, material-filtered fallback regressed. No game, driver, GPU draw, phone power, sustained frame time, or total memory measurement is included. This patch is not in a production engine or an APK.

## Scope and provenance

- Starling MIT pin: `97dd36553a67cbd7af3038603464f7725b9efaa0`.
- Source: `crates/horizon-client-render/src/mesher/sides.rs`, Git blob `42e0954715625405fcb201252fd9b0f1c1a3a147`, SHA-256 `1415d250ec0fe35fee75de7bd3cae14907a9670088db3fe8710f2192d3a38d39`.
- Patch SHA-256: `1a72af99be79f5541246d2de691a04a08da99be1e187a122d398c42bf5fe6178`.
- Copyright (c) 2026 Ludovic Marie and the Horizon contributors. The MIT license and upstream third-party notices at this revision accompany this evaluation in the same repository (phone-bench-v2/native). No game assets or runtime dependencies are copied.

For ungrouped layouts in which both materials are requested (or the materials were never split), the opaque and cutout parts of one face bucket are adjacent and always agree on visibility. Instead of decoding 14 material slots, visit seven concrete bucket indices. This lets the compiler select the fixed eye axis, sign and plane of each bucket. Check both endpoints before treating a bucket as empty: an empty invisible bucket must not split a run. Emit exactly the same ordered `(first_quad, count)` callbacks. Eye/low/water-mirror comparisons and their strict inequality at the margin are unchanged. Grouped and individually filtered meshes keep their original slot traversal. No mesh format change, no change to AO, shaders, draw coverage, sorting, or mod geometry; no new persistent field, allocation, or per-section scratch buffer. This only concerns the CPU submitting solid-section ranges; translucent geometry and GPU culling are not benchmarked or changed.

## Reproduce

Supply the fixed source from the named checkout. No repository-wide build or source download is needed by the harness. `prepare.py` checks SHA-256 and Git blob identity, verifies the patch applies, extracts identical function/type ranges, and removes only the optional serde derives. Benchmark wrappers construct real Sides and call the extracted upstream and patched functions; the separate specification coalesces selected slots by contiguous quad indices. Build and run:

```sh
python3 prepare.py /path/to/pinned/crates/horizon-client-render/src/mesher/sides.rs harness.rs
rustc --edition 2024 -C opt-level=3 -C codegen-units=1 harness.rs -o sides-bench
./sides-bench oracle
# Pick an available CPU. Use the same bitness/compiler/options for A and B.
taskset -c 5 ./sides-bench bench 128 24 > host.csv
rustc --edition 2024 -C opt-level=3 -C codegen-units=1 --target aarch64-linux-android --emit=obj harness.rs -o sides-android.o
```

The Rust toolchain used for the recorded run is 1.97.0 `2d8144b78`, LLVM 22.1.6, x86_64 GNU Linux (Intel Xeon Platinum 8573C). The final harness also emitted an AArch64 Android relocatable object; this is a compile check only. No Android executable was linked or run.

## Checks and CPU measurements

The oracle checked **2,315,264** input triples against arbitrary visibility masks and **98,304** full visibility/every-mode triples: all 16,384 empty/nonempty patterns and 128 bucket masks on the target path; all parts/layouts; u32::MAX singles, margin boundaries, signed zero, infinity, NaN, and lowered mirror eye. Checks compare the exact ordered runs, not just total quad counts. See `oracle.txt`. The global app’s correctness is not demonstrated by an isolated oracle.

`host.csv`: 24 alternating pairs (12 AB + 12 BA), 1,024 generated mesh/camera records x 128 cycles per timed batch; thread CPU clock; exact ordered-draw checksum compared per pair. Old/new columns below are medians ns/query; change is the median of *paired* relative CPU times, not the ratio of medians. Results are noisy and the cases intentionally have **no implied gameplay weights**.

| Synthetic case | Old | New | Paired time | Faster pairs |
|---|---:|---:|---:|---:|
| Ungrouped all, both materials dense | 133.97 | 26.92 | -79.64% | 24/24 |
| Ungrouped all, only opaque slots occupied | 82.04 | 24.09 | -74.44% | 24/24 |
| Ungrouped all, sparse slots | 37.91 | 14.19 | -64.54% | 23/24 |
| Unsplit, one nonempty bucket | 26.49 | 13.91 | -61.34% | 21/24 |
| Empty | 26.19 | 6.90 | -72.86% | 20/24 |
| **Ungrouped split, one material wanted (fallback)** | **97.64** | **107.98** | **+11.96%** | **7/24** |
| Grouped all (fallback) | 225.90 | 209.23 | -1.48% | 13/24 |
| Grouped one material (fallback) | 147.61 | 129.81 | -6.58% | 15/24 |

Two earlier loop-based variants gave mixed target/fallback outcomes and were discarded; merely reducing loop iterations was not sufficient. The fixed-index candidate passes correctness, but **fails a no-collateral-regression gate**. Before adoption, isolate the unchanged fallback without increasing code-layout cost, instrument which paths the actual renderer uses, and measure mixed sections on physical ARM64 at equal settings, with sustained frame timings. If GPU culling bypasses this path, it cannot contribute the measured CPU savings.
