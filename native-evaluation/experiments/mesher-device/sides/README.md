# Layout-based draw-run dispatch: rejected experiment

Both prior candidates improve the isolated original Sides CPU path. Their relative ordering depends on the workload: the seven-fixed-bucket implementation B is faster on the pure single-pass trace, while the bitset C is faster on mixed/grouped/material-filtered traces. This experiment checks whether a cheap, stateless layout branch can obtain both wins. **No default is enabled.**

## Exact sources

Starling MIT revision `97dd36553a67cbd7af3038603464f7725b9efaa0`, file `crates/horizon-client-render/src/mesher/sides.rs`. Git blob `42e0954715625405fcb201252fd9b0f1c1a3a147`, SHA256 `1415d250ec0fe35fee75de7bd3cae14907a9670088db3fe8710f2192d3a38d39`.

A is exact upstream. B is existing `mesher/sides/sides.patch`, SHA256 `1a72af99be79f5541246d2de691a04a08da99be1e187a122d398c42bf5fe6178`. C is existing `mesher-refinement/sides/sides.patch`, SHA256 `af192f62ef63000142f69484dac0d7198a354dd372472143bbae63e6a897e037`. D1 is `adaptive.patch`, SHA256 `0b99d33ce2d12fc75c3811125fc2acb7b72eb504be6874162680cc9d2c714566`.

D1 chooses B exactly for the ungrouped layout with either all materials requested or no material split. Otherwise it calls C's bitset body in an explicitly non-inlined helper. This is a deterministic rule based on existing metadata, not a timer-based runtime profiler or an inferred hardware classifier. No new persistent fields, allocations, counters, timers or per-mesh/renderer policy state. Both algorithms preserve the exact ordered draw callbacks. D3 is the secondary attempt: same rule, explicitly inline-marked bitset helper and direct routing of `every` queries into that helper. Neither candidate changes mesh format, material order, draw coverage, geometry, sorting, lighting, or GPU culling.

Actual pinned renderer evidence: `gfx.rs` chooses the split-solid path on Metal or Adreno Vulkan and sets grouped mesh ordering accordingly; some flat and GPU-culling paths may bypass this CPU emitter. Synthetic profile weights cannot be mapped to actual phone models or performance. No game assets or full renderer sources are distributed here. Copyright (c) 2026 Ludovic Marie and the Horizon contributors. Existing evaluation contains exact upstream MIT and third-party notices.

## Reproduce

From final experiment directory `experiments/<topic>/sides`, run with the pinned upstream file and existing B/C patches:

```sh
python3 prepare.py /path/to/pinned/sides.rs ../../mesher/sides/sides.patch \
  ../../mesher-refinement/sides/sides.patch adaptive.patch harness.rs
rustc --edition 2024 -C opt-level=3 -C codegen-units=1 harness.rs -o four-arm
./four-arm oracle
taskset -c 7 ./four-arm bench 128 24 > host.csv
python3 summarize.py host.csv > summary.csv
rustc --edition 2024 -C opt-level=3 -C codegen-units=1 --target aarch64-linux-android --emit=obj harness.rs -o four-arm.o
```

Use any available isolated CPU. Recorded x86_64 cloud Intel Xeon Platinum 8573C, CPU affinity 7, Rust 1.97.0 `2d8144b78`, LLVM22.1.6. Generator checks pin hashes, verifies exact independent patch application, extracts the same source ranges and removes only optional serde derives. All four versions are compiled together with same flags. Source-only harness uses an independent spec for ordered draw ranges, not dummy implementation. Oracle: 2,315,264 explicit-mask tests; 98,304 actual camera/mirror/every tests; 30,000 synthetic records across all scenarios; equality across all four arms. Independently reviewed exact D1: 26,214,400 arbitrary-endpoint ordered callback comparisons with release wrapping semantics. This is not a full renderer nor arbitrary serialized-cache validity proof.

## Measurements

Seven previous synthetic profiles (see `mesher-followup/sides/README.md`) plus eight pure layout cases: dense-only, opaque-only, sparse-only, unsorted-only, empty-only, ungrouped filtered, grouped all and grouped filtered. There are 2,000 records in a trace, 128 repetitions and thus 256,000 queries per timed arm, 24 matched rounds (every permutation of four arms appears once, order shuffled). Exact output check before timing, identical ordered trace checksums in every timing sample. CPU affinity fixed; metric is thread CPU, not wall clock. All input distributions are devised stress workloads; no measured game weights. No discarded samples.

D1 against original A improved paired median in all 15 cases, but that is insufficient: compared with the best earlier path, D1 regressed pure single-pass sparse +34.68% (vs B), unsorted +31.35% (vs B), opaque-only +6.64% (vs B), empty +80.62% (vs C), ungrouped material-filtered +27.63% (vs C), grouped all +18.87% (vs C), grouped filtered +17.96% (vs C), and every-heavy +22.59% (vs C). It improved the other mixed profiles relative to the former C. The source combines two prior algorithms but code-layout/call overhead and branch effects can erase benefits. The explicit non-inlining choice was an experiment, not a guaranteed optimization. See full matched values and win counts, including counterexamples, in `host.csv` and `summary.csv`.

The alternative D3 (`adaptive-inlined.patch`, SHA256 `6229d148b7efa46188c9481985bc04ae07f668bfd67e099d40c9a60d2f971ede`) changes helper inlining and directs all `every` queries directly to C. Reproduce it with the same command substituting `adaptive-inlined.patch`. Separate complete output: `host-inlined.csv`, `summary-inlined.csv`, `oracle-inlined.txt`. Result versus the selected earlier comparator, paired median:

| Stress case | Compare to | D1 change | D3 change |
|---|---|---:|---:|
| Single-pass-only | B | -10.54% | +0.88% |
| Mostly single-pass | C | -22.87% | -33.17% |
| Mixed uniform | C | -17.84% | -16.38% |
| Grouped material-heavy | C | -5.67% | +17.79% |
| Sparse/empty-heavy | C | -5.66% | -3.48% |
| Coherent mixed | C | -30.53% | -17.09% |
| Every-heavy | C | +22.59% | +19.06% |
| Dense-only | B | -5.90% | -13.55% |
| Opaque-only | B | +6.64% | -17.86% |
| Sparse-only | B | +34.68% | -4.99% |
| Unsorted-only | B | +31.35% | +4.59% |
| Empty-only | C | +80.62% | +43.75% |
| Ungrouped filtered | C | +27.63% | +13.76% |
| Grouped all | C | +18.87% | +4.23% |
| Grouped filtered | C | +17.96% | +1.87% |

These are two separate matched experiments, not direct D1-vs-D3 timings; the shared host's clock/performance conditions vary. D3 substantially addresses several pure-hot-path regressions, but the remaining nontrivial losses (notably empty, grouped-heavy, every-heavy, ungrouped filtered) fail the no-material-regression gate. Do not choose one variant per synthetic trace after seeing the results. No new dispatch should be made default. Preserve the separate B and C candidates and move the comparison to representative device and route data. If a profile-level selector is revisited, keep it out of per-query instrumentation and measure the integrated path selection overhead.

Independent QA for each of D1 and D3 passed 25,559,040 masked cases, 574,992 camera/mirror cases, 504 convenience calls, and 147,456 adversarial nonmonotone release tables. Both exact-source harnesses emitted AArch64 Android ELF relocatable objects. There is no native ARM execution, actual FCL comparison, game FPS, memory footprint, energy or sustained phone measurement. These tests only identify an isolated CPU tradeoff.
