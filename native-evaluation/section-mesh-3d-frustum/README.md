# Experimental actual 3D local-min conservative frustum draw culling

**Isolated source study, no production default or APK change.** The exact
committed `WindowSession.scene_view` (QA's original controller, checked
budgeted Owner3D and local minimum anchor under one immutable lease) is used,
not a generated global camera or a different game engine. `prepare.py` pins
and recursively checks that scene generator, scene view and budget sources,
previous complete 3D mesh/cache and earlier reviewed 2D frustum proof.
No world/owner/dirty/cache/admission edits, no geometry/quality reduction or
protected game assets. Independent draw-only new methods in generated copies
for original float diagnostic and full float/packed cache; original methods
unchanged. Selective cache from separate study not modified or combined.

## Conservative exact scope

- Original shader `M * vec4(position + section_offset,1)`. Full closed local
  section cube `[0,16]^3` includes every possible face vertex, even boundaries.
  Current exact min anchor matches committed Frame and actual GPU offset:
  X/Z full extent up to112, Y up to128. Each section offset derived from
  checked signed integer differences relative to minimum Key; each small
  GPU position+offset is exactly representable f32, no global float subtraction.
  The exact current column-major f32 matrix from `SceneView.matrix()` is the
  one passed to shader and support test. No stale caller-provided camera.
- Homogeneous clipping inside `w±x/y/z >= 0`. For each affine plane,
  support-point max over axis-aligned box equals max over all eight corners;
  choose low/high coordinate by coefficient sign, coefficients f64 from exact
  stored f32 matrix. Cull only if that max is **strictly negative beyond**
  conservative margin for one left/right/bottom/top/far plane. Every triangle
  inside the full closed box then lies entirely outside that same half-space.
  No potentially clipped visible primitive is omitted under exact affine math.
- Deliberately keep any box touching/crossing/behind `w=0` or near (`w+z=0`);
  min must be strictly positive beyond margin. Thus camera/near uncertainty
  retained even if an outside side plane could classify it. No near-plane
  culling, including entirely behind camera. Nonfinite/high magnitude
  (>1,048,576) matrix, stale/foreign or midpoint anchor, invalid key disable
  culling/fail open (original renderer's own invalid view/policy precheck
  still correctly rejects instead of rendering). Actual scene uses minimum.
- Margin = `(abs_term_sum(w)+abs_term_sum(row))/1024 + 1/1048576` for the
  selected half-space, analogous W guard, using worst full local extents and
  absolute terms **before** cancellation. This wide guard exceeds ordinary
  IEEE f32 dot rounding in bounded local highp shader math; no arbitrary GPU
  driver conformance/physical execution proof from CPU math. All supported
  cells/materials unchanged, unknown stays deferred.
- Generator clones exact frozen original `draw` methods and only adds
  optional Frustum3 + counters, test after original complete per-section
  signature/geometry build or cache lookup; retains the original offset
  validation even for nonempty culled sections. Both paths perform same
  full checked mesh generation/GL upload or exact cache admission/eviction,
  stats including omitted draws; **only glUniform3f(section_offset) and
  glDrawArrays skipped**. Diagnostic still retains/clears same final logical
  buffer (clear only no actual geometry uploaded, not no draws after cull).
  No cache hit shortcuts, no stale signatures or hidden delay. Original
  sorted draws retained in same order. Frustum3 fixed named local 320B,
  additional bounded counters and local temporary arithmetic/Option (not total
  stack estimate); no extra persistent heap, mesh entries or VBO. Context/
  lifetime/error handling unchanged. A failed render must not be presented.

Primary references: [Khronos GLES 3.0.6 primitive clipping specification](https://registry.khronos.org/OpenGL/specs/es/3.0/es_spec_3.0.withchanges.pdf)
and [GLSL ES 3.00 specification, precision qualifiers](https://registry.khronos.org/OpenGL/specs/es/3.0/GLSL_ES_Specification_3.00.pdf).
Original 2D project study `streaming-frustum-study/frustum.rs` is pinned; here
actual 3D min anchor/height, real scene controller and exact new gates, no
external implementation copied. Driver/power claims require real hardware.

## Verification

- `verify-math.rs`: **547,064** actual Frame boxes over all 32 shapes (r0..3,
  h1..8), signed Y extremes/±30M X/Z, varied matrix scales/cancellation,
  independent explicit eight-corner clipping vs support-point. 131,862
  classified conservative outside (40,218 left, 37,124 right, 19,951 bottom,
  17,504 top,17,065 far), 415,202 kept. Every classified box's eight corners
  also checked under sequential f32 and fused multiply-add computations,
  selected plane strictly negative and W/near positive. Margin/exact border,
  behind/crossing W/near, invalid/nonfinite/high matrix, midpoint/foreign
  anchor and invalid/extreme key fail open. 320B Frustum3 named table.
- `verify-frustum.rs`: actual surfaceless GLES3 Mesa llvmpipe LLVM 19.1.7,
  160×120 RGBA8 and original quantized D24 readback. **69 frames, 1,324,800
  exact pixels per path**, six render paths (float diagnostic uncull/cull,
  float full cache uncull/cull, packed full cache uncull/cull). 48 nonempty
  frames; exact independent global block exposure and all-eight support
  oracle, identical stats, full uncull/cull retained logical GPU/scratch/
  cache signatures/hits/build/uploads/metadata. 3,329 boxes classified out;
  2,743 / 13,229 original nonempty draws omitted (20.73%), 11,830,488 expanded
  vertices not submitted, **all 1,570,157,568 diagnostic uploaded bytes
  identical** over verification sequence. Real max392 WindowSession,
  actual camera turns and checked body moves/teleport to near edges; section
  containing camera is asserted retained. Signed min rebase/pending old
  view and committed actual far teleport, actual near/behind/edge finite
  stress matrices via same owner, invalid/high matrix fail open, stale and
  foreign policy/context, low caps. No physical driver/ARM proof.
- Actual Android ARM64 API29 cross-link, original checked 3D WindowSession
  and culling diagnostic/packed cache, Rust1.97 + NDK r27c, four PT_LOAD
  p_align0x4000, real EGL/GLES buffer/attrib/draw imports, one private compile
  probe symbol. SHA256
  `b04bb6d0b14d70e1df98a1f8b31c353340c8bd146284feae7a403149edc46c10`.
  No device execution or packaged APK.

## Paired actual Mesa performance (not mobile FPS)

Same shared Dot x86_64 host, Rust opt3/codegen-units1, Mesa software rendering
with two workers inheriting pinned logical CPU6 then CPU7. Four balanced
Williams orders per case/affinity, each arm every ordinal once/pairwise order
balanced: **56 quartets, 224 raw arm samples**. A original float diagnostic,
B only draw-culling same float diagnostic; C original packed full cache, D
only draw-culling same packed cache. Paired comparison B/A and D/C, not a
cross-path claim. Actual controller SceneView min-anchor route, full
radius3,height8 most cases, distinct camera turns and checked teleports to
edge/section boundaries, actual committed shift route radius2,height4 and
checker radius3,height1. Same actual geometry and all full output pixels.
`glFinish` inside measured region, actual RGBA8+D24 checked after each
arm outside time. 152 sampled frame comparisons per arm (2,918,400 exact
pixels/path) plus warmups. Actual owner data preparation, controller
movement/shift/pose creation and shader setup outside time equally; cold
case foreign owner switch in existing renderer, not app cold launch. Warm
cases after complete warm draw; every diagnostic still re-meshes/reuploads
regardless of culling. Current thread CPU, not total Mesa workers, and
completed wall. Shared host loads vary substantially between groups and
logical CPUs; paired medians and ranges only, four pairs per affinity,
no actual P99, physical GPU duration or per-watt claim.

| scene | baseline draws → kept | expanded submitted verts omitted | B/A completed wall CPU6/7 | D/C completed wall CPU6/7 |
|---|---:|---:|---:|---:|
| cold max392 | 392→313 | 279,324 | -14.8 / -1.9% | +3.0 / -5.1% |
| warm max392 | 1,176→939 | 837,972 | -9.7 / -3.1% | -4.9 / -10.0% |
| rotate max392 | 1,568→1,307 | 936,366 | +1.4 / -11.9% | -8.4 / +7.6% |
| edge max392 | 1,176→797 | 1,436,700 | -6.2 / +0.8% | -18.0 / -13.1% |
| signed shift 100×3 | 300→247 | 226,350 | -13.3 / +1.7% | -14.7 / +15.6% |
| checker 49×2 | 98→90 | 364,800 | +8.9 / +12.9% | -8.0 / -0.2% |
| empty max392 | 0→0 | 0 | -3.0 / +3.5% | +3.7 / -3.6% |

Same route work both CPUs, per group across cases 1,017/4,710 nonempty draws
omitted (21.59%). Largest in this route near edge 379/1,176 (32.23%), warm
full 237/1,176 (20.15%). Full static max392 diagnostic uploads **103,786,704B
per three-frame group** both A/B, cached both C/D upload zero (warm, same
1,176 exact signature hits, no rebuild). Cold max both diagnostics upload
34,595,568B, both packed caches 5,765,928B. Shift diagnostics upload
29,057,904B, both packed caches 4,732,992B; same cache 12 hits/288 rebuilds,
exact logical memory. Actual geometry/culling doesn't save CPU meshing/upload
or resident cache memory in this draw-only study; vertices omitted are logical
`glDrawArrays` submitted counts, not hardware shader invocation estimates.
All paired scratch/metadata/named CPU/cache logical GPU and cache peak old
+incoming equal; diagnostic logical VBO final equal (its peak isn't measured
by cache scope). Additional local Frustum3 320B table + counters, no new heap.

Warm max D/C current-thread CPU **-11.0/-11.3%**, completed wall -4.9/-10.0%,
6/8 wall paired wins. Edge max D/C CPU -21.8/-9.9%, wall -18.0/-13.1%,
7/8 wall wins; rotate and shifts mixed, checker float diagnostic regressed
both, empty only math overhead/no draws saved. Significant absolute/noisy
individual pair tails remain (shift cached CPU7 +36.75% wall worst, empty
cached CPU7 +189.08%); negative medians do not prove universal win.

Separate `math-bench.rs`: actual WindowSession/min anchor 14 camera matrices,
256 sweeps per sample, 12 samples per shape/affinity (96 raw); each sweep
constructs table and classifies every actual key. No GLES calls, no mesh or
upload. Median current-thread CPU per full classification pass:

| sections | CPU6 | CPU7 |
|---:|---:|---:|
| 1 | 0.861µs | 0.664µs |
| 18 | 2.476µs | 1.836µs |
| 98 | 10.771µs | 9.848µs |
| 392 | 41.673µs | 43.567µs |

Math route separate from rendered route (14 actual orientations; 1,227/5,488
max boxes classified out); do not reuse its theoretical counts as real draws
or assume negligible cost on tiny empty cached frames. Full absolute times,
actual draw/upload/work and memory parity retained under results/.

**Decision:** deterministic conservative draw reduction validated on real
integrated original 3D SceneView, useful warm/edge packed-cache candidate,
not global automatic performance default; mixed host CPU/driver timing and
physical target shader/latency/thermal still unverified. Don't skip mesh or
upload, change visibility quality, combine with selective admission or modify
QA scene service without separate proof. No production source/APK changes.

Reproduce in fresh directories:

```sh
RUSTC=/path/to/rustc CPU=6 ./run.sh /tmp/new-frustum6
RUSTC=/path/to/rustc CPU=7 ./run.sh /tmp/new-frustum7
# Copy host.csv and math-host.csv to matching results/{host,math}-cpu{6,7}.csv.
python3 summarize.py results > results/summary.csv
python3 summarize-math.py results > results/math-summary.csv
RUSTC=/path/to/rustc NDK_LLVM=/path/to/ndk/llvm/bin ./run-arm.sh /tmp/new-arm
```
