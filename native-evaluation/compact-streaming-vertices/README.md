# Exact compact section-local vertex experiment (source-only, no default)

Current streaming section renderer retains 24 B float XYZ/RGB per emitted
vertex. The approved original full cube policy has exactly local integer
XYZ coordinates 0..16 and eight materials, six fixed shaded face colors
each. This experiment generates one **4 B** vertex in the exact original
order: `[u8 x,u8 y,u8 z,u8 face_color]`, where `face_color=material*6+face`
and solid IDs are 1..7 (codes 6..47). No geometric/texture approximations,
quantization, face deletion, triangle reordering, alternate gameplay
engine, new DSO in app, external game code/assets, or production changes.

## Packed representation and bounded policy

- Candidate reuses frozen streaming-playable-host's exact cell order,
  signed section anchor, neighbor availability rules, known/deferred/
  unsupported stats, cache signatures and resident owner. Same private
  fixed original material policy, same registry fingerprint; unrelated
  states remain unsupported and their faces deferred, never rendered
  as air/approximate cubes. The candidate is not a universal vertex
  format for arbitrary mod models. Unknown/missing registry, insufficient
  capacity and foreign EGL errors fail closed. Caller must not present
  partial error frames.
- FACES source is the same original unit cube faces. Compile-time
  assertions reject any non-0/1 corner, including -0.0; all coordinates
  exact u8. v1 writes after f32-to-u8 casts in the hot loop.
  **v2** precomputes six ordered corner offset words, then adds one
  exact local coordinate/face-color word and emits little-endian bytes.
  Each x/y/z≤15 plus corner≤1 within its own lane, no carry/overflow
  between bytes; face-color≤47. No hardware NEON/GPU assumptions.
  Immutable palette RGB products use original f32 source exactly.
- GLES3 `glVertexAttribIPointer(0,4,GL_UNSIGNED_BYTE,4,NULL)` to
  `highp uvec4` in vertex shader; conversion to float is exact for
  0..16, same highp matrix/anchor math. One `highp vec3[48]` uniform
  table with exact original CPU f32 products, selected by integer
  face-color code. Same original mediump varying/fragment/color clamp
  and culling/depth/winding. Color table is installed once at renderer
  creation, renderer rechecks exact policy fingerprint on every draw
  before GL work. No untrusted packed input or unchecked index provided.
  GPU-side logical RGB uniform data 576 B once (driver packing may
  differ), extra 32-byte policy fingerprint field (padding not counted);
  palette storage exists in both formats. Shader/program overhead,
  allocator overhead, actual GL GPU memory/retired buffers/PSS unknown.
- Same cache entries and per-entry metadata (25 = 8,400 B on host).
  Comparisons scale candidate max_cached_bytes by 1/6 to hold exactly
  the same logical number of vertices, so gains cannot arise from
  admitting more sections. One scratch Vec with the same capacity in
  vertices; no inflate/copy of float mesh at build or upload.
  Reuse/eviction/rebuild/draw counts exact. Same context owner contract:
  !Send and explicit destruction; after actual context loss, abandon
  obsolete object and construct new. EGL handle comparison is not a
  generation/lifetime proof. No production integration.

Primary API/context sources:
- [Khronos OpenGL ES 3.0 specification, §2.8–2.9](https://registry.khronos.org/OpenGL/specs/es/3.0/es_spec_3.0.withchanges.pdf)
  integer attribute/shader input compatibility.
- [Android vertex data management](https://developer.android.com/games/optimize/vertex-data-management)
  bandwidth and compact processing motivation.
- [Arm Mali-G710 developer overview](https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/mali-g710-developer-overview)
  discusses separate tightly packed positions and non-position buffers
  for IDVS; our AoS4 representation is not necessarily the optimal
  layout on every GPU. Dynamic uniform indexing and vertex shader cost
  remain real device tradeoffs. These documents motivate experiments,
  not prove Android bandwidth/energy results.

## Correctness and exact resource counts (both v1 and v2)

- 252 synthetic sections, **3,439,494** ordered vertices, all full f32
  decoded position/RGB bits, original reference stats and signatures
  exact, same vertex capacity and no payload mutation. Known faces
  573,249, deferred130,115, unsupported159,341; max actual72,156
  vertices, cap131,072. All original colors and unknowns exercised
  including checker/sparse/dense, signed boundary, foreign policy and
  insufficient capacity rejection. Geometry oracle also compares
  independent original reference, not only another mechanically ported
  routine.
- Actual GLES3 llvmpipe 17 frames, **326,400 RGBA8 and quantized depth24
  pixels** exact, alternating float/compact drawing order; each also
  checked against independent flattened original reference. Gameplay
  camera, actual amber place/remove, crossing signed seams, retained
  cache and overlap/far shift, low/zero cache fallback, tiny bounds
  and context/foreign palette refusal. See results/gles-verify.txt.
- Same observed realistic first 25-vertex-buffer cache 949,968→158,328 B
  and same CPU scratch backing 49,152→8,192 B (both -83.33%).
  At far scene 1,152,000→192,000 logical cached VBO bytes. Low cache
  92,160→15,360 + transient46,080→7,680 B. Scratch checker cap
  131,072 ×24→×4 =3,145,728→524,288 B. Theoretical hard max
  147,456 ×24→×4 =3,538,944→589,824 B. Same geometry count/quality.
  Additional logical uniform table 576 B and fixed policy field as
  per above; not total process memory, physical GPU allocation or RSS.
- Initial 25 section upload 949,968→158,328 B; eight edits
  1,519,488→253,248 B; four overlap shifts 2,277,216→379,536 B.
  Both stable/seam movement upload zero. Identical per-frame cache hit,
  rebuild and draw counts, final exact pixel/owner/pose digest.
  Uniform setup excluded from per-frame upload (once).
- ARM API29 crosslinked all actual owner/controller/renderer source
  to an isolated probe, real GLESv3 glVertexAttribIPointer/glUniform3fv
  dependencies, 4 PT_LOAD align0x4000. No device execution.

## Paired host performance and gate

Rust 1.97 optimized codegen-units=1, pinned logical CPU6 and CPU7
(x86_64 shared VM). Direct mesher 18 AB/BA groups per case per affinity,
same reused Vec capacity in vertices and no decode in timed path;
pre/post strict oracle. Render 12 AB/BA groups per case per affinity,
eight actual frames/sample (four for shift), same actual local cache
not flattened baseline. Shader/context/warm first draw/fixture setup
not timed. `glFinish` included, thread CPU and elapsed wall separately.
Actual RGBA/depth readback digest outside timed frames; complete 17-frame
independent comparisons above. Thread CPU not GPU time and not FPS/
power/thermal claim. Raw timings preserve all pairs, including noisy
reversals, and are independent logical affinities, not distinct verified
physical cores. V1 data kept in results/v1; exact source compact_mesh_v1.rs.

Median **paired** B/A CPU deltas (v2 against unchanged 24 B baseline),
all direct mesher samples normalized per section:

| Shape | CPU6 A→B µs | CPU6 paired | CPU7 A→B µs | CPU7 paired |
|---|---:|---:|---:|---:|
| Terrain | 31.99→28.57 | -8.2% | 59.86→55.75 | -7.9% |
| Empty | 15.11→15.54 | -2.8% | 36.58→36.06 | +16.8% |
| Solid | 166.67→172.91 | +7.6% | 497.89→589.86 | +8.6% |
| Checker | 205.79→76.98 | **-65.3%** | 732.03→329.92 | **-56.7%** |
| Sparse | 20.25→20.01 | -5.3% | 88.09→61.42 | -32.9% |
| Mixed | 281.73→278.11 | -4.5% | 635.27→591.33 | -3.8% |

Checker wins 18/18 on each affinity; terrain 9/18 and 10/18,
solid 5/18 and 5/18. First v1 dynamic coordinate cast sparse regression
was +43.4% and +47.5%; precomputed v2 resolves that tested median
counterexample and helps emission-heavy checker, but empty/solid and
other per-pair tails are not uniformly improved. The two variants are
separate benchmark runs against their own exact float references; their
absolute times cannot be compared directly.

Actual GLES3 batch mean frames, median paired deltas (v2):

| Route | CPU6 thread CPU | CPU7 thread CPU | CPU6 wall | CPU7 wall |
|---|---:|---:|---:|---:|
| Stable | +0.0% | +5.6% | +0.4% | +7.6% |
| Edit | -12.1% | +13.1% | -4.3% | -0.3% |
| Seam | -17.9% | +16.4% | +4.8% | +1.2% |
| Shift | -0.2% | -4.4% | -2.5% | -8.8% |

Raw data v1+v2: each 216 mesh pairs and 96 GLES pairs; 624 total.
Full summary.csv shows medians, wins and worst observed paired CPU
ratios; no individual frame P99 measured. Host timing variation is
substantial, and CPU6/CPU7 results diverge. GPU dynamic uniform indexing
might negate vertex transport savings on particular drivers.

**Decision:** v2 is a valid **isolated memory-focused candidate** with
deterministic sixfold reduction in geometry payload and upload bytes,
and substantial direct high-emission checker speedup. Reject as a
universal performance default: host end-to-end stable/edit/seam CPU
and solid/empty direct counterexamples remain. Pinned current 24 B
renderer and production APK unchanged. Keep as possible explicit
low-memory path only after independent review plus physical Android
device tests of exact pixels, GPU/CPU frame time, driver resource
lifetime, memory/power/thermal and tail latency. Potential future
alignment with separate measured occupancy-mask or vertex fetching
strategy needs a new controlled experiment, not claiming additive gains.

## Reproduce

```sh
export RUSTC=/path/to/verified/rustc
CPU=6 ./run.sh /tmp/compact-v2-6
CPU=7 ./run.sh /tmp/compact-v2-7
V1=1 CPU=6 ./run.sh /tmp/compact-v1-6
V1=1 CPU=7 ./run.sh /tmp/compact-v1-7
export NDK_LLVM=/path/to/ndk/r27c/toolchains/llvm/prebuilt/linux-x86_64/bin
./run-arm.sh /tmp/compact-arm
python3 summarize.py results/v1/*.csv results/mesh-cpu*.csv results/render-cpu*.csv
```

Compiler flags `--edition=2024 -Copt-level=3 -Ccodegen-units=1`;
actual new DSO is an Android compile/link **probe only** and not a
distributable APK/native runtime. Source paths/hashes in results/sources.txt.
