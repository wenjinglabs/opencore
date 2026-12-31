# Three-arm synthetic draw-range query trace benchmark

**Evaluation only.** This compares three immutable source versions, not a new production optimization. It asks whether the all-layout bitset implementation trades too much single-pass performance for removal of the prior material-filtered regression.

## Arms and exact provenance

Source Starling MIT revision `97dd36553a67cbd7af3038603464f7725b9efaa0`, `crates/horizon-client-render/src/mesher/sides.rs`; Git blob `42e0954715625405fcb201252fd9b0f1c1a3a147`, SHA256 `1415d250ec0fe35fee75de7bd3cae14907a9670088db3fe8710f2192d3a38d39`.

- A: exact original.
- B: previous seven fixed-index bucket pass, selected only for ungrouped all-material/unsplit meshes; original per-slot fallback remains. Existing patch `experiments/mesher/sides/sides.patch`, SHA256 `1a72af99be79f5541246d2de691a04a08da99be1e187a122d398c42bf5fe6178`.
- C: bitset path all layouts, including zero/one occupied shortcuts. Existing `experiments/mesher-refinement/sides/sides.patch`, SHA256 `af192f62ef63000142f69484dac0d7198a354dd372472143bbae63e6a897e037`.

Copyright (c) 2026 Ludovic Marie and the Horizon contributors. See pinned license and third-party notices alongside the native evaluation. Both patches previously passed independent tests; this evaluation changes neither patch and ships no upstream game assets, executable or full renderer source.

## Reproduce

The generator verifies the Git blob, SHA-256 of the source and both patches, applies each patch independently, extracts exact source ranges of the Sides type and functions (removing only serde derives), then adds the same test bridge to each module.

From this directory, supply pinned upstream `sides.rs` and the two existing patches (paths below assume this directory is a sibling experiment under the native-evaluation experiments tree):

```sh
python3 prepare.py /path/to/pinned/crates/horizon-client-render/src/mesher/sides.rs \
  ../../mesher/sides/sides.patch ../../mesher-refinement/sides/sides.patch harness.rs
rustc --edition 2024 -C opt-level=3 -C codegen-units=1 harness.rs -o three-arm
./three-arm oracle
taskset -c 7 ./three-arm bench 256 24 > host.csv
python3 summarize.py host.csv > summary.csv
rustc --edition 2024 -C opt-level=3 -C codegen-units=1 --target aarch64-linux-android --emit=obj harness.rs -o three-arm.o
```

Choose a CPU available to the process. Rust 1.97.0 `2d8144b78`, LLVM22.1.6, x86_64 Linux cloud (Intel Xeon Platinum 8573C), CPU affinity 7. One thread's CPU clock, not wall time. All arms built together with identical options. AArch64 relocatable compilation is only a build check, not execution.

Equivalence: independent slot coverage/coalescing oracle compares the *exact ordered* draw callback sequence for all three arms, 2,315,264 mask triples, 98,304 geometry/every triples (including edge values, mirror height, and all layouts) plus 14,000 generated mixed records. Each profile is checked outside the timed interval; each timed arm additionally accumulates the identical ordered draw digest without heap allocations in the callback. Per-cycle fixture checksums and callback counts are in the raw CSV.

## Synthetic workload definitions

Each scenario has exactly 2,000 records, deterministic distribution as percentages below. Each record's size and plane values are generated with a fixed-seed PRNG; all versions get identical values. No recorded in-game trace or claimed typical device distribution. Mode weights are *queries*, not time weights.

| Scenario | Dense | Opaque only | Sparse | Unsorted | Empty | Ungrouped part | Grouped all | Grouped part | Every-mode |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| single_pass_only | 50 | 35 | 15 | 0 | 0 | 0 | 0 | 0 | 0 |
| mostly_single_pass | 35 | 30 | 10 | 5 | 5 | 5 | 5 | 5 | 10 |
| mixed_uniform | 13 | 13 | 13 | 13 | 12 | 12 | 12 | 12 | 15 |
| grouped_material_heavy | 5 | 5 | 5 | 5 | 5 | 15 | 20 | 40 | 10 |
| sparse_empty_heavy | 5 | 5 | 30 | 20 | 30 | 5 | 2 | 3 | 25 |
| coherent_mixed | 20 | 20 | 15 | 10 | 5 | 10 | 10 | 10 | 20 |
| every_heavy | 20 | 15 | 10 | 10 | 5 | 10 | 15 | 15 | 90 |

All except coherent use shuffled mode order with random eye/low positions. Coherent mode groups records by query type and changes the camera slowly every 64 records; every-mode flags have a separate deterministic contiguous distribution. "Every-mode" means the original `Sides::every` interface, drawing both-facing ranges of the requested material, without geometric visibility comparisons; the remainder calls `visible_from` and includes a possibly lowered mirror eye. These are deliberately varied stress cases, not actual renderer scheduling.

The old isolated workloads used 131,072 queries per timed batch. Here each arm executes 512,000 (2,000 x 256); 24 matched triplets per case, each of the six order permutations exactly four times, each six-round block shuffled with fixed seed. All three are warmed. No sample discarded. Raw thread times, checksums and ordering are retained in `host.csv`.

## Results: the bitset candidate is mixed-load robust, not universally faster

The table shows median thread ns/query for A/B/C; percentage changes are the median of paired relative duration ratios within the same triplet. Wins count strict improvements over 24 triplets. All 168 triplets completed; all checksums match.

| Scenario | A ns | B ns | C ns | C versus A | C versus B | C faster than B |
|---|---:|---:|---:|---:|---:|---:|
| single_pass_only | 186.16 | 56.91 | 69.55 | -62.85% | **+22.63%** | 3/24 |
| mostly_single_pass | 273.98 | 113.16 | 89.41 | -68.79% | -19.66% | 21/24 |
| mixed_uniform | 307.25 | 232.81 | 94.65 | -71.36% | -61.22% | 23/24 |
| grouped_material_heavy | 432.17 | 351.72 | 87.47 | -78.23% | -75.52% | 24/24 |
| sparse_empty_heavy | 134.88 | 81.29 | 51.67 | -59.65% | -41.78% | 23/24 |
| coherent_mixed | 122.52 | 74.87 | 47.72 | -55.79% | -26.86% | 19/24 |
| every_heavy | 63.36 | 39.84 | 24.67 | -60.66% | -39.93% | 23/24 |

C beats exact upstream A in every median (24/24 except coherent, 23/24), and improves against B for all six invented mixed distributions. The deliberate counterexample is the first row: C is slower than B for an ungrouped, all-material-only trace. The earlier bitset correction is therefore not a universal speedup over the first experiment. Do not compute a weighted "overall" speedup or choose a runtime switching threshold from these seven subjective profiles. Preserving B as a distinct comparator is useful for physical ARM64 testing; a future dispatch decision would require measured eligible workload frequencies, dispatch overhead and sustained mixed-route results, rather than assigning an arbitrary profile to real users.

Shared-host CPU times vary significantly, so the matched relative durations and win counts are more informative than absolute ns. Neither compiler output nor this CPU-only emitter workload measures GPU draw performance, real frame times, energy, driver behavior or whole-game RAM. No release, runtime/package integration, or phone measurements are part of this test.
