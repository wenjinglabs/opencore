# SectionView: immutable typed section scans and known/unknown face count

**Isolated, source-only SectionWorld extension. Not in the APK, no game
meshing implementation, no phone speed or complete Minecraft behavior
claim.** The only change outside this directory is a 4-line module hook in
section-world/world.rs after its prior immutable commit 11539ba. No mutation,
MCSR/MCSW serialization, budget or cache policy was changed.

## API and semantics

- SparseWorld::section_view(aligned_origin) performs a single bounded index
  lookup. Result is optional SectionView::Uniform(StateId) or
  SectionView::Dense(&[StateId;4096]); absent sections stay None. at/at_xyz
  validate bounds. visit and copy_to dispatch once, then scan contiguous
  x-fastest, z-next, y-last state IDs (real checked 72-state u8 registry).
- section_neighborhood adds up to 6 adjacent searches, FACE_DIRS order
  +X,-X,+Y,-Y,+Z,-Z. Center must exist; absent/outside persistent domain
  neighbors are unknown. sample accepts local coordinates 0..15 or exactly
  one outside face at -1/16, all other axes in range. Diagonal edge/corner and
  farther positions reject; no implicit air, fallback or clamp.
- Read-only lifetime ties views to the source world. The compile-fail
  fixture proves that even when a view is logically uniform, Rust forbids
  mutating the world while that view remains live. No clone of resident data,
  locking, unsafe aliasing or generation.
- A simple exact **opaque-cube exposure metric only**: IDs 0/1/2 (air variants)
  empty, other supported StateIds full opaque cubes for this experiment.
  Count each internal solid/air interface once. On outer faces, count
  known-air-adjacent own solid faces separately from own faces touching
  unknown neighbor sections. Uniform storage tag proves every interior
  pair is equal, so no scan is needed; boundary pairs combine analytic
  constant faces and direct dense scans. Arbitrary MC material opacity,
  collision shape, transparency, textures, light and AO are out of scope.
  Exposure counts aggregated inside one bounded 4096-section world fit u32
  (≤24,576 owned faces per section); use larger checked accumulators for
  external/unbounded collections, not Exposure::add arbitrarily.

## Correctness

7 source-coupled tests pass (4 view/neighborhood + 3 actual registry).
All 4,096 states copied/visited and indexed at a negative origin, six-face
seams with air/cave air/void air and edited mixed neighbors, missing vs
known air, invalid/diagonal/far halo coordinates, maximum domain boundaries,
deterministic mixed world independent naive per-cell/per-neighbor oracle,
and save/reload equality. Separate compile-fail test E0502 verifies borrow
lifetime; normal mutation succeeds after last use.

Independent reviewer: 737 neighborhoods (all 729 missing/air/solid six-face
combinations, including dense variants, plus 8 domain extremes);
14,952,256 exact center/halo/invalid checks, independent known/unknown
exposure oracle passed. ARM64 cross-compilation is ABI validation only,
not execution on an ARM phone.

## Fair equal-width host benchmark

Both arms use sorted Vec index lookup per section, not a repeated map
lookup per cell. For exposure, both borrow the center and six neighbors
once and call exactly the same exposure kernel; dense A represents every
resident section with a direct dense u8 array, sparse B uses actual
Uniform/Dense8 representation. Dense A does not have another maintained
uniform metadata flag; if such a flag is added it can also exploit uniform
shortcuts. Uniform gains derive from known representation/algorithm,
not an inherent superiority of sparse indexing.

Synthetic fixtures: 16×16 aligned section columns (256 candidate origins,
negative and positive coordinates). All uniform mixes air and solid;
mixed_holes contains 224 resident sections (160 uniform +64 dense rolling
terrain, 32 missing); all_dense has all 256 nonuniform synthetic terrain
sections. No Minecraft resources or private fixture. Exact full arrays and
both known/unknown face counts agree before measurement. All timed sample
digests, logical copy/visit count and exposure counts agree.

host.csv: rustc 1.97.0, opt-level=3, codegen-units=1, Linux x86_64 Intel Xeon
Platinum 8573C CPU4; 18 alternating AB/BA groups per case, 9 cases /162 pairs.
Setup outside timer. Copy 32 sweeps into the same caller-owned 4 KiB buffer
(black-box output); visit 2 complete row-major digest sweeps; exposure 4
complete sweeps with no GPU/triangle construction. Thread CPU/wall recorded;
unknown face counts retained separately. CPU measurements may be noisy.

| Fixture | A→B owned backing bytes | Median paired copy | Median paired visit | Median paired exposure |
| --- | ---: | ---: | ---: | ---: |
| All uniform | 1,054,720 → 8,192 | -54.7% | -1.8% | -97.7% |
| Mixed holes | 923,648 → 270,336 | -36.7% | -1.3% | -70.4% |
| All dense | 1,054,720 → 1,056,768 | +1.4% | +3.4% | -1.4% |

Positive = slower. Exposure uniform 18/18 wins, mixed 18/18:
median CPU 11.687→0.306 ms and 11.211→3.022 ms respectively (4 sweeps,
not individual game frames). Mixed copy wins 18/18. But dense cases are
not robust wins (copy 8/18, visit 8/18, exposure 9/18), dense paired p95
changes +32.6%, +15.0%, +6.6%, and mixed visit P95 +115.4%. **Retain as
an independent API/candidate, no automatic mode selection or production
speed claim**. Test real workloads and device tails before enabling.
Equal dense storage with a correctly maintained uniform flag could obtain
similar count fast paths, a separate future comparison.

Backing bytes = payload + metadata Vec capacity of selected representation
only, same accounting as section-world README; not process RSS, allocator
overhead, borrowed view size, caller buffer, temporary fixture import,
physical bytes transferred, GPU memory or whole game. Both worlds coexist
during harness setup; no real device power/FPS. Logical scan bytes are
produced cells, not measured bandwidth. Uniform tags avoid arrays, not
all object overhead.

Reproduce:

    RUSTC=/absolute/path/to/rustc CPU=4 ./run.sh
    python3 summarize.py host.csv

Primary context: [Android's memory locality guide](https://developer.android.com/topic/performance/memory/guide/locality)
motivates contiguous access rather than per-cell index queries; the tested
data is synthetic and independent of all external code/assets. See the
section-world and section-storage READMEs for storage reasoning and limits.

Independent oracle source: compile with `rustc --edition=2024 -O
-C overflow-checks=yes independent_oracle.rs -o /tmp/section-view-independent`
then run. Root repeated all 737 neighborhood cases and 14,952,256 cell
checks against the frozen source.
