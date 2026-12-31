# Exact float mesh rebuild optimization

This is the existing finite original Rust game's normal float mesh, not the
experimental packed/greedy renderer. The revised method scans the exact
same dense block array in Y/Z/X order, checks six bounded direct neighbors,
enumerates the low face bits in original order, reads precomputed original
palette × brightness, and appends the six triangle vertices together.
An all-air fast path returns the empty output. The original mesh path is
retained for nonstandard caller-provided capacity (nonpower-of-two or below
four). Seed four slots on the first bulk append to match existing Vec
growth; an earlier unseeded bulk candidate retained 50% more capacity
and was rejected. No unsafe code, gameplay/storage/renderer API, revision
policy, save format, quality or GPU upload policy changed.

Original source pin: upstream sprint commit
`2558e68429e42c42e8bc8653d5b9e2fc4327544b`,
`native-evaluation/voxel-opt/native/world.rs`, file SHA-256
`5e5e9e3f9bc85cfd4fffa81fd7ebfcc79952ee575b520354c9f96d2a1ac264af`.
The runner requires that exact source; strips only inner doc comment syntax
for Rust include compatibility. Production and baseline are linked
together only for host tests, not the APK.

## Correctness, capacity and scope

- Exploratory exact comparison: 900 meshes, 100,638,636 ordered vertex
  bit tuples plus 105 arbitrary-capacity transitions. Direct neighbor
  scan without bulk had sparse/checker/empty regressions; not adopted.
- Actual production comparison: 896 mixed grow/shrink/edit meshes,
  86,012,928 exact ordered f32 vertices, identical capacity and VXL1 bytes
  across ordinary and arbitrary initial capacities, including invalid
  geometry boundaries. Independent manual face/color oracle 937 meshes,
  73,514,952 vertices, separate capacity 31 × 63 transitions; original
  fallback remains exact.
- Actual shared unchanged renderer with software Mesa llvmpipe GLES3.2,
  surfaceless 160×120 pbuffer: 24 paired frames, 460,800 exact RGBA
  pixels (normal scenes, boundary edits, checkerboard, empty, single).
  No physical Android display/power or throughput measurement.
- Both paths own the same retained output capacity. 7×6×3 f32 constant
  color table (504 logical bytes) replaces repeated multiplication.
  Normal seed retains 32,768 vertices or 786,432 logical capacity bytes
  in each path; checkerboard 524,288 or 12,582,912 B each. Not RSS/GPU.
- Actual AArch64 object emitted using Rust1.97 Android target, including
  revised public World::mesh; no actual ARM execution.

## Three balanced host runs

Pinned Linux x86_64 CPU5/8/8 repeat, Rust1.97 `-O -C codegen-units=1`.
Each run 12 AB/BA pairs per fixture (six each), warmed output reused,
180 mesh calls per terrain/empty/solid/sparse sample, 40 for checker/dense.
Edit workloads time the identical deterministic sequence of edits and full
mesh rebuild, not controller or GL. Thread CPU uses CLOCK_THREAD_CPUTIME_ID,
wall separately, all final vertices/save bytes/capacity exact. The table
shows paired median thread CPU change B/A; 12 sample P95 is the maximum,
not frame-time P99.

| Fixture | CPU5 | CPU8 | CPU8 repeat |
|---|---:|---:|---:|
| Terrain | -53.85% | -55.05% | -60.08% |
| Empty | -78.86% | -73.73% | -69.54% |
| Solid | -61.27% | -62.48% | -59.48% |
| Checkerboard | -26.51% | -15.77% | -17.90% |
| Sparse | -21.13% | -30.16% | -30.42% |
| Dense | -38.55% | -31.68% | -39.13% |
| Terrain edit+rebuild | -51.86% | -50.79% | -54.47% |
| Checker edit+rebuild | -20.94% | -29.89% | -28.63% |

All medians improved; individual pairs and scheduling tails vary. CPU8
checker sample 10 regressed (wall ~49% paired, CPU ~11%; its wall max
+37.43% across samples) and sample 6 approximately flat; repeating on
same CPU had 11/12 wins and max wall lower. Do not infer a P99 or
whole-game FPS guarantee. Mesh rebuild is not the stable no-edit frame
hot path, which already uses revision-based skipping. Real phone and
thermal performance still need testing. Adopt exact optimization for
this bounded original float path after three host repetitions and parity,
not for generalized imported/typed meshes.

Raw [CPU5](results/production-cpu5.csv), [CPU8](results/production-cpu8.csv),
[CPU8 repeat](results/production-cpu8-repeat.csv), candidate
[exploration final](results/candidate-cpu8.csv),
[summary](results/summary.json). Summary recomputable via
`python3 -B summarize.py`. No executable or game data committed.

Run with `BASELINE_WORLD=... OUT=... RUSTC=... CPU=... bash run.sh`.
Linux host EGL/GLES libraries and installed Android Rust target required.

## End-to-end-ish software renderer check (negative/mixed result)

`egl_perf.rs` separately measures actual unchanged software GLES3 renderer
through 40 frames per sample. Both worlds use identical camera matrices,
and both render using the same renderer code, compiled for the equivalent
old/new Vertex types (only module import differs, avoiding a timed
vertex conversion). No-edit workload skips rebuild and is a deliberately
identical-code control. Edit workload does one deterministic changed cell,
full mesh rebuild, VBO upload, draw, and `glFinish` each frame. Final
saved world bytes and RGBA readback agree after every paired sample.
CPU5 and CPU8, 12 AB/BA pairs each, single llvmpipe worker, surfaceless
160×120. This is software host timing, not actual Android FPS or display.

| Workload | CPU5 paired wall / thread CPU | CPU8 paired wall / thread CPU |
|---|---:|---:|
| Steady draw+finish (identical control) | +6.36% / +2.54% | +9.66% / +8.71% |
| Edit+rebuild+draw+finish | -7.04% / -9.63% | +6.40% / +6.01% |

The identical control itself is noisy; edit result mixed across CPUs
(9/12 wall wins CPU5 vs 4/12 CPU8). No reliable end-to-end host gain
established. Keep the isolated mesh improvement because exact parity,
same capacity and repeated kernel gains were verified; do not convert
them to FPS or steady frame claims. Raw
[CPU5](results/egl-perf-cpu5.csv) / [CPU8](results/egl-perf-cpu8.csv).
`RUN_EGL_TIMING=1` optionally runs this longer test in run.sh.
