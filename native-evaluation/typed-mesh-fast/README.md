# Typed creative slot float mesh: direct validated dense scan

Exact candidate for 0.12 typed-only original float cube renderer. It uses the
actual fixed approved typed material catalog and actual existing runtime mesh
loop as the reference. No different quality/geometry, game asset, shape,
transparency, packed-typed renderer, codec, save or world editing change. No
whole-frame FPS, power or phone performance claim.

## Implementation

- One bounded eight-entry face-color table (612 bytes including policy ID, air
  raw code and count) prepared from immutable Catalog. Current approved IDs
  are 7 original names (air + 6 solids) and original fictional amber tile.
  Full registry code is not a UI ID, material token or low nibble. Raw index
  is checked against explicit extension base and table count. Every accepted
  material resolved via original catalog bind/material methods with exact
  policy fingerprint. Air only non-solid; all colors finite. Same exact f32
  multiply and original per-face brightness and vertex corners.
- More than 8 approved materials returns None to select the reference path,
  never truncates or guesses unsupported palette. Each optimized rebuild
  checks exact world policy fingerprint, material count and cached air ID; a
  mismatched table errors rather than rendering another policy's colors.
  Direct immutable borrow of exact u16[24576] storage; no mutable/raw write,
  no downcast or validator bypass. All coordinates guarded before neighbors,
  finite out-of-bounds is air, safe indexed array. Exact y,z,x traversal;
  lowest set face bit matches original face order, original triangle winding
  and float positions. Empty array fast check and six-vertex bulk append.
- Match Vec growth for normal empty/power-of-two retained buffers by reserving
  seed4 on first quad. Unusual externally preallocated capacity (<4 or
  not power of two) returns fallback before modifying output. Exact original
  loop handles fallback, with no extra whole-world mesh or allocation.
  Table retained only for an explicitly active typed world, not legacy
  default. Structural bytes are not total process memory/PSS.

## Correctness gates

verify.rs constructs the real 0.12 typed runtime Active via validated durable
temporary synthetic fixture; baseline was original Active.mesh; after integration its exact loop is
retained byte-for-byte as Active.mesh_reference and is used for reproducible
reference/fallback checks. Published timings were measured before dispatch
change. 8 seeds across terrain/migrated original, empty, solid, checker,
sparse, dense, mixed and boundary; apply six directed interior/seam/boundary
edits and repeat retained mesh. 512 rebuilds, 52,495,932 exact ordered vertex
position/color bit patterns, exact capacity, world save and revision
unchanged by drawing. 11 unusual-cap fallback cases, policy-mismatch reject
and clear, valid larger catalog (>8) reference-only. All 7 solid materials
including approved amber exercised. See verify.txt.

Actual host software Mesa llvmpipe GLES3 existing Renderer using pbuffer
RGBA8 and sampled highp depth quantized to 24bits (not raw driver storage):
80 frame comparisons across 2 seeds/8 fixtures, top/side/actual controller
camera, edits and repeated stable upload; 1,536,000 color and quantized depth
pixels bit-identical, nonempty views produce actual depth, empty clears.
See render.txt. Does not establish physical ARM GPU behavior or FPS.

## Paired host measurements

Actual baseline method vs retained FaceTable candidate, release Rust1.97
opt3/codegen-units1 on x86_64 cloud, CPU6 and CPU7 affinity separately.
16 alternating AB/BA pairs each case, warmed exact capacities, repeated full
rebuilds; edit case toggles actual validated single material and rebuilds
(even count restores exact old world) and includes edit cost. No I/O, table
construction or digest in timed loop. After every sample digest/count/
capacity/identical serialized world checked. Table construction separate
10,000 builds, ~242ns (CPU6)/293ns (CPU7) average host thread CPU once per
typed activation, not phone timing.

Paired median change in batch CPU time (negative is faster):

| Typed scene | CPU6 | CPU7 |
|---|---:|---:|
| Migrated terrain | -62.8% | -64.4% |
| Empty | -72.2% | -77.8% |
| Solid all occupied, varied colors | -65.3% | -69.2% |
| Checkerboard | -30.5% | -35.8% |
| Sparse | -19.9% | -37.6% |
| Dense | -51.6% | -44.2% |
| Mixed | -36.3% | -46.5% |
| Shell/boundary | -36.6% | -37.1% |
| Edit+terrain rebuild | -65.6% | -69.7% |

All nine medians improved on both affinities; batch nearest-rank P95
improved for each. CPU6 checker/sparse less consistent (11/16 wins);
CPU7 at least 14/16 wins each. Short shared-host batches, not P95 individual
game-frame latency; wall also recorded. Capacity identical, retained table
612 B, no total RSS/energy claim. Raw CSVs, table setup log, source hashes
and summary included.

Reproduce with verified Rust1.97:
    RUSTC=/path/to/rustc ./run-verify.sh /tmp/typed-verify
    RUSTC=/path/to/rustc CPU=6 ./run-bench.sh /tmp/typed-bench
    RUSTC=/path/to/rustc ./run-render.sh /tmp/typed-render
    python3 summarize.py host-cpu6.csv host-cpu7.csv

## Narrow production integration

Independent reviewer separate manual oracle passed 128 rebuilds/12,762,384
exact ordered typed vertices using literal original palette and independent
face ordering, plus reran all 512 rebuilds and EGL comparison gates.
Active::load builds one optional FaceTable from the exact immutable loaded
world policy; Active::mesh uses it and calls the unchanged original
mesh_reference on fallback. No allocation in default legacy path, no new
retained duplicate mesh. Re-run checks both direct candidate and actual
integrated cache dispatch; actual production cached table mismatched policy
fails/clears, malformed repaired-CRC unknown raw cannot construct playable
world. Actual integrated EGL comparison uses Active.mesh vs mesh_reference.
Host Active struct 368→984 B (+616 including 612 B table + Option/padding).
Final ARM64 API29 original stripped preview621,104→623,760 B (+2,656 B/+0.43%).
Same 22 JNI-only exports, four PT_LOAD 16KiB, no additional DSO. Core bundle
source allowlist includes typed-mesh-fast/ (reusable candidate exact source).
Standalone typed C ABI source set unchanged.


Full actual engine Rust/JDK/EGL regression after integration passes all 36
Rust tests and previous typed inspector/viewer, NMOD1, creative palette and
durable typed slot/JNI lifecycle (actual amber pixel/save, CAS/reload, old
legacy VXL/packed, stale GL generations). See host-jni.txt. No UI/JNI/storage
format or policy change.
