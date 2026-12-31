# Greedy chunk mask scan: exact-output row-specialization candidate

## Scope / what changed
Baseline is the exact OpenCore 7dc8ed2 `native-evaluation/voxel-opt/native/mesh.rs`
(saved as baseline.rs). `mesh-scan.patch` only changes mesh.rs and world.rs.
Voxel state/save format, chunk dirty generations, greedy rectangle selection,
vertex byte format and order, exposed-face ownership at chunk borders, palette,
GL submission and game/controller are unchanged.

The baseline recomputes three world-coordinate bounds/index checks twice for
each mask cell in each of three axis sweeps. The candidate borrows one immutable
fixed-size dense world array, derives each row's linear storage offsets once, and
separates true world edges, chunk seams and interior plane ownership outside
the per-cell loop. Contiguous x rows use safe zipped slices, allowing compiler
vectorization; strided rows use ordinary checked indexing. No unsafe loads,
new heap allocations, world copy, or added persistent cache are introduced.
The mesh scratch mask remains 384 bytes. Output Vec sizes/capacities are exact.

## Reproduce
Rust 1.97.0, LLVM22.1.6, Linux x86_64 Xeon Platinum8573C in shared Dot cloud;
opt-level=3, codegen-units=1, same binary and flags for both variants. No CPU
frequency fixed. Baseline and candidate warm their own output Vec off-clock.

```sh
rustc --edition=2024 -Awarnings -Copt-level=3 -Ccodegen-units=1 -Cdebuginfo=0 paired.rs -o /tmp/paired
taskset -c 4 /tmp/paired 24 64 > paired.csv
taskset -c 2 /tmp/paired 16 48 > paired-core2.csv
taskset -c 6 /tmp/paired 32 64 > paired-core6.csv
python3 summarize.py paired.csv
```

Affinity examples use available logical CPUs; change as needed. Eight synthetic
workloads: six full builds of all four chunks (terrain/empty/solid/sparse/noisy/
checkerboard) plus 1–3-chunk edit traces (interior/seam). For each pair, identical
world bytes and deterministic operation trace, order alternating AB/BA.
Measured CPU is CLOCK_THREAD_CPUTIME_ID, wall is Instant. Every single operation's
timing is captured in the raw CSV (no hidden filtered samples), aggregate pair
ratios are median of B/A CPU sums; reported P99 is the nearest-rank pooled
per-operation quantile for each separately recorded run. Inputs, warm-up and
post-timing output checks/digest are excluded. Edit timing includes the edit,
revision lookup and dirty mesh rebuild, not rendering/upload. No FPS claim.

## Results
All 24 scenario/run paired-CPU median ratios were faster; 72 pairs per scenario
across runs, 34,816 recorded operations per arm across all scenarios. Negative %
means less time. No capacity difference. P99 is sample-run-specific; two
regressions occurred in the core2 repeat despite lower median and P95. All P99
counts are retained, not discarded as outliers. A real ARM64 device test is
required before broad claims about frame-time, battery or thermal behavior.

| Scenario | CPU paired median % core4 / core2 / core6 | CPU P99 % core4 / core2 / core6 |
| --- | --- | --- |
| terrain | -34.25 / -28.86 / -33.34 | -30.18 / -16.89 / -27.73 |
| empty | -31.96 / -34.70 / -27.23 | -32.22 / -30.55 / -35.50 |
| solid | -32.64 / -33.79 / -32.94 | -33.07 / -25.33 / -19.53 |
| sparse | -24.82 / -25.96 / -25.44 | -3.00 / -19.96 / -16.39 |
| noisy | -15.74 / -17.37 / -15.61 | -9.14 / **+23.65** / -14.56 |
| checkerboard | -3.85 / -5.67 / -11.23 | -4.50 / -34.39 / -3.67 |
| interior edit | -32.02 / -30.43 / -46.59 | -37.14 / **+6.52** / -66.51 |
| seam edit | -31.86 / -27.84 / -36.52 | -17.70 / -19.97 / -37.43 |

The same source passed 14 existing core unit tests plus exact ordered packed
output and identical current save bytes against the baseline across 64 seed/
scenario combinations, with per-edit equality. Independently reviewed 6,528
chunk rebuild pairs and 140,757,660 packed vertices were byte identical
(adversarial/seeded/reload/seam cases). Host real Mesa ES3.2 llvmpipe smoke
passed with the same pre-existing two one-pixel face-color boundary
attributions vs original unit-face baseline (zero terrain coverage change).
Cross-link with verified Rust Android std and official NDK r27c succeeds,
4/4 PT_LOAD 16KiB. This is an AArch64 build result, not a device benchmark.

Source-level optimization enables baseline AArch64 compiler SIMD without
introducing platform-specific unsafe code: the separate arm64 object generated
from paired.rs (generic Android target) has explicit 16-byte NEON compare-to-zero
instructions in the candidate inlined build loop. Static instruction presence
is not measured CPU cycles or a guarantee on a particular phone.
