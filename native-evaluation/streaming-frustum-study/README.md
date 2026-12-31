# Conservative section-local frustum draw-only experiment

**Isolated source study, not a production default.** Same original
signed-window owner/controller, exact float geometry, 9/25/49 section
cache, known/deferred/unsupported rules and GLES3 program as frozen
`streaming-playable-host`. No Minecraft assets, geometry reduction,
altered world, hidden load, additional engine or production APK/source
change. The experiment only omits a draw whose entire local bounding
box is conservatively outside one homogeneous clip plane.

## Exact test and conservative scope

- Current shader computes `M * vec4(position + section_offset,1)`.
  Geometry positions are exact local integers 0..16, anchor offsets
  exact bounded signed multiples16, local frame radius0..3. Thus
  position+offset exact f32 integers, not enormous global float
  subtraction. Full closed section bounding box [offset,offset+16]
  includes all existing possible vertices, including boundary faces.
- For column-major M, clip components x,y,z,w are affine in real
  position, with each inside half-space `w±x/y/z ≥ 0`. An affine
  function's support-point maximum on an axis-aligned box equals its
  maximum among **all eight corners**. Compute coefficients in f64
  from the exact current f32 matrix values; choose extrema based on
  coefficient signs. Cull only if maximum is **strictly** below the
  negative absolute error margin for one of left/right/bottom/top/far.
  This is sufficient, not necessary, for no visible primitive:
  every triangle lies inside the full box and remains outside that
  same clip plane. Does not approximate or omit partially visible
  geometry; draw order of retained sections unchanged.
- Deliberately retain any box touching/crossing/behind w=0 or the
  near clip plane (min distance must be strictly positive and beyond
  margin). No near-plane culling, including wholly behind camera.
  Nonfinite input, out-of-scope matrix magnitude/radius or invalid
  section offsets do not cause culling. Matrix invalid according to
  original renderer still errors as before. This conservative guard
  reduces potential draw savings; deliberate scope rather than
  risk near-camera/driver clipping artifacts.
- Error margin for plane row `r` is
  `(absolute_term_sum(w)+absolute_term_sum(r))/1024 + 1/1048576`.
  Term sums use worst local coordinate extents `[16*(radius+1),16,
  16*(radius+1),1]`, not cancelled clip values. W and near guards
  use analogous full absolute sums. This intentionally wide margin
  is far larger than ordinary IEEE binary32 operation rounding
  for this bounded local highp vertex shader; accommodates
  matrix-dot rounding/FMA ordering under tested assumptions, not
  a proof of arbitrary GPU driver conformance. f64 host support
  computation stays bounded; uncertain near margin never culls.
- Same cache signature lookup, view validity, mesh rebuild, GPU
  upload/admission/eviction, stats and transient buffer release even
  when culled. Same exact logical VBO bytes, metadata and scratch;
  no hidden delayed generation and no new dirty/cache behavior.
  Only the redundant per-draw section-offset uniform and
  `glDrawArrays` omitted when rejected. 288-byte fixed frustum
  table per frame (stack/local, not per section or retained cache)
  and local counters; no extra heap, persistent metadata or VBO.
  Same !Send EGL resource ownership; context loss still requires
  new renderer and no deletion into another generation.

Primary API references: [Khronos OpenGL ES 3.0.6 specification,
primitive clipping](https://registry.khronos.org/OpenGL/specs/es/3.0/es_spec_3.0.withchanges.pdf)
and [GLSL ES 3.00 specification, floating-point precision qualifiers](https://registry.khronos.org/OpenGL/specs/es/3.0/GLSL_ES_Specification_3.00.pdf).
They define homogeneous clipping and highp precision; actual target
driver validation is still required. No unsupported hardware claim.

## Verification

- Independent explicit eight-corner clip evaluator vs support maximum:
  420,009 cases, including all signed local radii0..3, randomized finite
  matrices across scales, each plane, exact boundaries and margins,
  near/behind w guards, nonfinite/invalid offsets/radius. 34,851 boxes
  classified outside; every culled box checked each corner also
  negative inside the selected plane under both sequential f32 and
  fused multiply-add test evaluation. 385,158 retained. These are
  mathematical tests, not a GPU compliance proof.
- Actual GLES3 Mesa llvmpipe, original 160×120 renderer with RGBA8
  and sampled quantized D24. **113 exact full frames, 2,169,600
  RGBA and quantized depth pixels**, candidate/current baseline
  alternating order, both also identical to independent flattened
  reference. Same original renderer/geometry, actual controller edit
  & remove, near signed seam walk, overlap rebase and near ±30M
  teleport, low/zero cache full upload semantics, foreign/reused EGL
  context and exact bounds failures. Plus 96 varied actual camera
  poses at radii0/1/2/3 including extreme angles and signed local
  near/far edges, same context. Metadata/hits/rebuilds/uploads,
  known/deferred/unsupported stats identical every frame. 2,441
  original nonempty draws, 155 omitted (6.35%) overall; random
  radius3 91/1,176 omitted, radius2 28/600, radius1 4/216,
  radius0 none. Both paths render exact full pixels/depth.
- ARM64 API29 cross-link of actual bounded renderer/controller/owner
  into isolated compile probe. Four PT_LOAD alignment0x4000, real
  EGL/GLESv3 symbols. Probe SHA256
  de3641fcdf0afc14ccd0122983a7785727e7d7ba063f8ec1184fab89e1c9d696.
  No ARM or Android execution.

## Paired host performance (not mobile FPS)

Same optimized Rust 1.97, 12 AB/BA groups per scene per affinity,
x86_64 shared VM logical CPU6 and CPU7. Eight actual EGL frames per
sample except four for shift; `glFinish` included, thread CPU and
wall separately. Same actual section-cache baseline, fixed camera/
edit/shift route, same final pixels/depth+owner/pose digest, exact
all work counts except omitted draws. Context, warm first draw and
readback oracle outside timing. No quality reduction. Median paired
B/A changes:

| Route | Original→culled draw events per sample | CPU6 thread CPU | CPU7 thread CPU | CPU6 wall | CPU7 wall |
|---|---:|---:|---:|---:|---:|
| Stable radius1 (9) | 72→64 | -4.5% | -16.8% | -1.4% | -13.2% |
| Stable radius2 (25) | 200→176 | -10.9% | +2.9% | -4.2% | +1.4% |
| Stable radius3 (49) | 392→328 | -12.3% | -14.2% | -14.1% | -9.2% |
| Turn radius2 | 200→195 | -4.9% | -12.1% | -9.6% | +7.8% |
| Edit radius2 | 200→176 | -7.6% | +7.4% | -5.6% | +9.8% |
| Seam radius2 | 200→190 | +1.8% | -8.6% | -5.8% | -12.5% |
| Shift radius2 | 100→92 | -0.5% | -12.8% | -2.5% | -10.0% |

Stable radius3 median thread CPU 2814→2464µs on CPU6 and
1668→1463µs CPU7 (10/12 wins each). Stable radius1, radius3 and
shift positive median both affinities; other routes mixed, including
edit/seam/stable radius2 regressions on one. Large noisy per-pair
tail reversals remain (edit CPU7 worst +182.9%). **No individual
frame P99 guarantee**. Raw 168 balanced pairs with all state/work
checks, absolute medians/wins/worst in results/summary.csv. No
physical GPU time, PSS, power or thermal proof.

Additional math-only CPU measurement (actual controller matrices,
36 camera orientations, all boxes, includes frustum construction):
median CPU6/CPU7 per frame radius0 55/59ns, radius1 200/232ns,
radius2 562/599ns, radius3 1050/1071ns. 96 raw samples. The 288 B
local table and roughly 1µs CPU for 49 boxes are not retained mesh
memory. Different camera orientations from rendered workload:
radius3 omitted 6.75% overall in this math route. Actual draw counts
are the more robust results than shared-host CPU timing.

**Decision:** keep conservative culling as an isolated measured
candidate; deterministic draw reduction and low local math overhead,
not broad CPU win. No cache/quality change, but no universal
performance default due to mixed end-to-end results and target
driver/pixel/latency/energy gates. A future explicit larger-window
test or admission policy would require new evidence, not inferred
additive improvements. Nothing integrated into production 0.17.

## Reproduce

```sh
export RUSTC=/path/to/verified/rustc
CPU=6 ./run.sh /tmp/frustum6
CPU=7 ./run.sh /tmp/frustum7
export NDK_LLVM=/path/to/ndk/r27c/toolchains/llvm/prebuilt/linux-x86_64/bin
./run-arm.sh /tmp/frustum-arm
python3 summarize.py results/host-cpu*.csv
```

Source pins and complete raw results retained under results/. No
binary, raw user world, private or protected gameplay assets.
