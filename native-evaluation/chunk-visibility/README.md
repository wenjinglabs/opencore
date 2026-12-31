# Conservative chunk visibility: isolated trial, NOT enabled by default

**Decision:** retain as an isolated candidate for larger streaming worlds and
real ARM64 A/B testing. It provably reduces logical submissions for the tested
camera routes, with a small CPU decision cost, but the current four-chunk
software-renderer timing results are noisy, including the no-op control.
No robust small-world FPS/P99/power improvement established. The current
gameplay APK renderer is unchanged.

## Conservative mechanism and primary source

[Khronos OpenGL ES 3.0.6, §2.18 Primitive Clipping](https://registry.khronos.org/OpenGL/specs/es/3.0/es_spec_3.0.pdf)
defines the homogeneous clip volume using ±w bounds for x/y/z.
The current packed vertex shader uses OpenGL column-major view-projection.
For each axis, construct the inward half-space (h(p)=(r_w\pm r_i)\cdot(x,y,z,1)).
It is linear across a world-space AABB. Its maximum occurs at the corner
selected by each coefficient's sign; if even that maximum is strictly
negative beyond a conservative margin, every vertex and primitive inside the
box lies outside that common clip plane, so the chunk can be skipped.
Otherwise draw. No perspective division, near-plane special approximation,
occlusion claim, or center-only test. A box intersecting a plane or touching
it is retained unless proven outside another entire half-space.

`frustum.rs` uses f64 CPU coefficients and row-dot support maximum. Form the
sum (S=\sum_j\max_r|M_{rj}|\max_{p\in box}|p_j|), with p4=1, before
cancelling rows. Any original row's absolute product contribution is ≤S;
any combined plane ≤2S. The guard is (0.002S+10^{-5}), i.e. 0.1% of that
upper bound plus an absolute floor, deliberately much larger than ordinary
highp dot-product rounding. This accommodates cancellation and near-zero
results conservatively. Inputs with a nonfinite matrix/bounds, inverted box,
or independent coefficient/coordinate magnitude or contribution scale >1e12
fail open. This avoids assuming shader overflow behavior. See
[Khronos GLSL ES 3.00, §4.5.1 Range and Precision](https://registry.khronos.org/OpenGL/specs/es/3.0/GLSL_ES_Specification_3.00.pdf).
The argument assumes a conforming shader evaluating the same transform and a
bound enclosing actual input vertices; not a proof about arbitrary shaders
or faulty drivers. Invalid chunk index returns invalid bounds (draw).

The finite-world chunks are inclusive 16×24×16 AABBs including shared seam
coordinates. `render_visible.rs` duplicates the current packed renderer
inside this experiment, uploads all dirty geometry exactly as before,
and skips **only** the draw itself when the bound is definitely outside.
All dirty uploaded vertices are checked for their assigned chunk x/z bounds;
globally valid but mislabeled data marks that chunk untrusted for its upload
generation and forces draw (never silently cull using the wrong AABB).
A failed upload does not mark the generation uploaded; hidden edits still
upload and appear correctly when revealed. No GL changes in the real APK.
The dynamic draw_mode toggle exists solely to measure exactly the same
compiled renderer/program/VBO state with the decision enabled/disabled.

## Reproduce
Dependencies pinned to existing OpenCore 6b057c2f3880fb90cc6e3d33777465700b458e15
voxel world, game, mesh and renderer source hashes in baseline-inputs.sha256.
Rust 1.97.0 LLVM22.1.6, same optimized binary and flags per A/B. Linux x86_64
Xeon Platinum 8573C shared cloud; no fixed CPU frequency.

```sh
export RUSTC=/verified/rustc
./build.sh host /tmp/visibility-exp
taskset -c 4 /tmp/visibility-exp/decision_probe > decision-core4.csv
taskset -c 2 /tmp/visibility-exp/decision_probe > decision-core2.csv
python3 summarize.py decision decision-core4.csv
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true \
  taskset -c 4,5,6 /tmp/visibility-exp/render_probe --mode-bench > render-mode.csv
python3 summarize.py render-mode render-mode.csv
NDK=/verified/android-ndk-r27c ./build.sh android /tmp/visibility-arm
```

Omit --mode-bench for real exact color/depth oracle only. --bench compares the
two separately built renderers; --mode-bench measures the same experimental
renderer with only the culling switch changed. Both are synthetic host tests.
No Android driver speed claims.

## CPU decision cost and submission accounting (final guard)

The route uses 128 predetermined camera transforms in the actual finite world:
four camera positions, 32 yaw angles per position, varied pitch. Not recorded
player telemetry or a claim about typical view durations. Baseline loops
known nonempty box counts; candidate extracts planes once per matrix and
tests every AABB, also totals the accepted submissions. Each run has 24
balanced AB/BA CPU-time batches per scenario, separate affinity core4/core2.
All rows validated, no filtering. Larger square grids have **synthetic
AABBs and vertex counts only** (not generated, loaded or rendered worlds).
They are useful to quantify scalable decision cost and logical draw reduction,
not GPU performance or memory.

| Boxes | Extra paired CPU time/frame (core4/core2) | Draws per 128 route frames A→B | Submitted vertices A→B |
|---|---:|---:|---:|
| actual 4 | 0.093 / 0.083 µs | 512→393 (-23.24%) | 798,720→612,828 (-23.27%) |
| synthetic 64 | 0.946 / 0.910 µs | 8,192→3,260 (-60.21%) | 19,021,824→7,612,884 (-59.98%) |
| synthetic 256 | 3.643 / 3.835 µs | 32,768→10,936 (-66.63%) | 78,274,560→26,254,278 (-66.46%) |
| synthetic 1,024 | 15.033 / 16.609 µs | 131,072→39,829 (-69.61%) | 313,688,064→95,263,272 (-69.63%) |

A lower submitted vertex count is not necessarily lower GPU shader invocation/
raster count (drivers may already clip efficiently), and does not change
logical retained/uploaded bytes in this draw-only experiment.

## Correctness and actual host renderer timing

Final CPU oracle: 200,512 random/real-route corner checks, 112,488 actual
rejections. Every rejection independently confirmed a common outside plane
by transformed eight corners in f64, ordinary f32, and a stress approximation
truncating f32 mantissa to 16 fraction bits at each operation. Direct boundary,
nonfinite, extreme coefficient/coordinate, degenerate and negative-w cases.
Independent reviewer also passed 1,250,000 boxes / 386,879 rejections checked
under f64 and multiple IEEE32/FMA evaluation orders.

Real Mesa llvmpipe ES3.2 EGL offscreen 160×120, 153 frame pairs / 2,937,600
pixels, exact baseline/candidate RGBA and exact sampled depth quantized to
24-bit output (not raw driver depth storage). Includes route, all-visible,
touching clip planes, near seam, negative-w, all-outside, hidden dirty
edit/reveal and mislabeled chunk forcing draw. Independent reviewer separately
verified 266 exact-color frames / 9,533,440 pixels with two independent
recreated contexts, 210 nonempty submissions skipped, validation and
revision/cache behavior. Final stricter fail-open source also reviewed/retested.

Actual renderer benchmark stable vertices: glFinish ensures completion (this
is software raster wall time on llvmpipe, plus submit-thread CPU, not hardware
GPU time). No per-frame readback in timing. Upload behavior remains unchanged;
extra dirty trust checks are not timed in this stable-render benchmark.
Measured median paired ratios B/A−1; separate pooled median wall values can
differ from a median of paired ratios. No outlier removal.

| Host trial | All-visible control wall % | Full route wall % | Route faster pairs |
|---|---:|---:|---:|
| Separate-renderer pilot (32-view subset) | -2.83 | -16.29 (subset) | 11/16 |
| Separate-renderer full route | -9.23 | -4.32 | 9/16 |
| Same-renderer pilot (pre final guard) | **+9.00** | -10.50 | 17/24 |
| Same-renderer final | -5.45 | -6.31 | 16/24 |

Final same-renderer route submit-thread CPU paired median -6.48%, all-visible
-1.60%. All-visible draws exactly unchanged, so its variable measured time
(including earlier regression and spurious apparent improvement) is a useful
noise/control warning. Final route uses all 128 camera matrices and includes
one prior dirty edit, draws 512→393, submitted vertices 803,328→616,392.
These results do **not** establish robust net frame speed for the current
four-chunk world. They motivate a real mobile test or a future larger streaming
path, but not enabling by default. No native phone frame P99, battery, heat,
or gameplay FPS measured. All pilot aggregates and final raw timings saved,
raw-local.sha256 lists local previous pilot files as well.

Final standalone AArch64 executable cross-linked with verified official NDK
r27c API29, libEGL/libGLESv3, 4/4 PT_LOAD 16KiB. No ARM64 execution.

Independent source oracles: compile `independent_oracle.rs` with
`--edition=2024 -O -C overflow-checks=yes` and run; compile
`independent_pixel.rs` with the same flags plus
`-Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1`,
run `EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 MESA_SHADER_CACHE_DISABLE=true`.
Root re-ran 1,250,000 independent clip-bound checks and 266 exact frames
against the final source. No physical GPU or production default claim.
