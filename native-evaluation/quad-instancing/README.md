# 8-byte quad instancing experiment — NOT ENABLED

**Decision:** retain only as an isolated experiment. It reduces explicit
geometry payload/capacity by two thirds, but CPU construction and tail
improvements were inconsistent and actual llvmpipe rendering regressed
substantially in the checkerboard stress case. Do not replace the current
24-byte/quad packed vertex path; no gameplay APK source was changed.
An ARM64 phone A/B probe would be required before reconsidering this path.

## Mechanism and sources

The existing optimized greedy mask sweep (from OpenCore
daf2005601e96973f7ad088a5e16715104c06fb7, exact dependencies in
`baseline-inputs.sha256`) emits six 4-byte position/material vertices per
rectangle. `quad_mesh.rs` keeps the same sweep and rectangle order, but directly
emits one 8-byte aligned descriptor: x, y, z, face/material code, two tangent
extents and two zero padding bytes. The shader reconstructs the **same six
ordered triangle vertices** using the original face-corner order and
`gl_VertexID` (0–5). Code/face bounds, nonzero extents, world limits and zero
padding are validated before a changed chunk is uploaded. No extra mesh
post-conversion or per-frame allocation; four chunk VBOs/VAOs and independent
upload generations remain unchanged. Each nonempty chunk still issues one draw.
OpenGL resource deletion only occurs with the original context/thread current.
No GL Drop on context loss. No third-party game code or assets imported.

Primary references:
- [Khronos OpenGL ES 3.0.6 specification](https://registry.khronos.org/OpenGL/specs/es/3.0/es_spec_3.0.pdf),
  §2.9.3, instanced array progression and DrawArraysInstanced; §2.12.9.5,
  shader vertex/instance input IDs.
- [Khronos GLSL ES 3.00](https://registry.khronos.org/OpenGL/specs/es/3.0/GLSL_ES_Specification_3.00.pdf),
  §7.1, built-in vertex/instance IDs.
- [Binary Greedy Meshing v2 project](https://github.com/cgerikj/binary-greedy-meshing)
  describes compact quad data and vertex pulling, an architectural idea for
  reducing geometry traffic. This experiment instead uses **core GLES3
  instanced integer byte attributes** with divisor 1; it does not copy
  that project's code, use its vertex-pulling backend, or claim its timings.

The eight-byte descriptor is four-byte aligned; stride and attribute offsets are
valid for the integer byte attributes. Explicit CPU memory and nominal
`glBufferData` byte count are measured; neither is actual GPU physical
allocation, system RSS, GPU bus traffic or total app memory.

## Reproduce

Rust 1.97.0 / LLVM22.1.6, -Copt-level=3 -Ccodegen-units=1,
shared Dot cloud Xeon Platinum 8573C x86_64. Same source binary and flags for
both arms. Host EGL requires system Mesa/GLES3-compatible libraries.

```sh
export RUSTC=/verified/rustc
./build.sh host /tmp/quad-exp
taskset -c 4 /tmp/quad-exp/paired 24 64 > paired-core4.csv
taskset -c 2 /tmp/quad-exp/paired 16 48 > paired-core2.csv
python3 summarize.py paired-core4.csv
python3 summarize.py paired-core2.csv
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true \
  taskset -c 4,5,6 /tmp/quad-exp/render_probe --bench >render-host.csv
python3 summarize_render.py render-host.csv
NDK=/verified/android-ndk-r27c ./build.sh android /tmp/quad-arm64
```

Omit --bench to run only actual EGL framebuffer correctness checks. CPU fixture
oracles and warm-up are outside timing. AB/BA alternates every pair, same scene/
input trace per arm, warmed independent output capacity. CPU build operations
measure CLOCK_THREAD_CPUTIME_ID; edit operations include a voxel edit, revision
lookup and dirty chunk rebuild, excluding GL upload. Complete raw CPU CSV
checksums retained in raw-local.sha256; full raw large files kept locally.
Aggregate summaries include all cases and P99 tails, without removing outliers.

## CPU construction / explicit bytes

36,864 timed operations total (18,432 per arm), 40 paired batches per scenario
across two logical CPU affinities. The percentage is median paired CPU-sum
change (B/A minus 1), not a ratio of the pooled separate medians.
All nonempty deterministic fixtures had exactly one third baseline live and
retained-capacity bytes; e.g. default terrain 24,960→8,320 live and
36,864→12,288 capacity; checkerboard 1,769,472→589,824 live and
3,145,728→1,048,576 capacity. See both summary JSONs. Empty is zero bytes in
both. Retained capacity is Vec requested payload; allocator overhead excluded.

| Workload | CPU paired median % (core4 / core2) | CPU P99 % (core4 / core2) |
| --- | --- | --- |
| terrain | **+3.70** / -11.77 | **+10.69 / +5.47** |
| empty | -0.74 / -5.46 | -5.47 / -8.74 |
| solid | -9.57 / -10.22 | -28.52 / -2.41 |
| sparse | -1.32 / -2.69 | -7.19 / **+6.28** |
| noisy | **+2.98** / -14.67 | **+17.27** / -45.49 |
| checkerboard | -9.54 / -15.64 | -8.27 / **+38.45** |
| interior edit | -8.66 / -9.54 | -16.52 / **+0.21** |
| seam edit | -0.95 / -11.32 | **+20.43** / -43.94 |

P99 denotes run-specific nearest-rank per-operation CPU tail, not frame P99.
All regressions above are kept. No universal CPU speedup established.

## Actual offscreen renderer correctness and timings

Mesa llvmpipe ES3.2 in real EGL context, 160×120 RGBA8/D24 scene framebuffer.
Ten paired frames, 192,000 pixels, are exact in RGBA and in sampled depth
quantized to 24-bit output by an ES3 shader into an RGBA8UI readback framebuffer.
This is depth-sample parity, **not raw driver D24 storage bit comparison**.
First-person, overhead, turned view, interior and seam edits, both front/back
draw orders with distinct colors and expected 0.25 depth, noisy/checkerboard,
and empty clear/far depth verified. Invalid descriptors rejected.

Independent reviewer separately verified 6,528 rebuild pairs /
140,757,660 expanded vertices byte-identical (including adversarial, reload,
seam), and 64 real EGL color-frame pairs / 4,915,200 pixels exact across
two detached/recreated GL contexts, including dirty/cache/invalid/empty/destroy.
The CPU test's own exact ordered oracle also checks 64 scene/seed combinations
plus every deterministic edit's full save bytes and per-chunk ordering.

Renderer timing: 12 AB/BA pairs per profile, unchanged revision (no upload) and
forced all-four-chunk revision upload. Each iteration does draw plus glFinish.
The paired wall result includes software rasterization and synchronization;
submit-thread CPU excludes CPU worker-thread work. **Neither is hardware GPU
time, FPS, phone battery, frame P99, nor a general platform result.**

| Mesa profile | CPU paired median % | wall paired median % | Candidate faster wall pairs |
| --- | ---: | ---: | ---: |
| terrain stable | +39.23 | +3.45 | 6/12 |
| terrain upload | +0.49 | -10.59 | 7/12 |
| checkerboard stable | +168.30 | **+118.08** | 0/12 |
| checkerboard upload | +124.30 | **+93.45** | 0/12 |

Terrain upload 25,248→8,416 bytes/frame; checkerboard upload
1,769,472→589,824 bytes/frame. Stable profiles upload zero. Thus smaller data
does **not** ensure less render work or lower latency. Shader reconstruction and
small six-vertex instances may add execution/setup overhead, but this experiment
does not establish a hardware-specific causal mechanism. Do not advertise a
positive GPU result from byte reduction alone. The full 48 paired raw software
render samples are included in render-host.csv and summarized by
render-summary.json.

Android ARM64 standalone executable cross-linked with official NDK r27c,
API29, all four PT_LOAD segments aligned to 16 KiB, libEGL/libGLESv3 imports.
No physical ARM64 execution, no APK modification, no claims about mobile
drivers. Keep the current packed vertex renderer as default.

Additional independent oracles (same Rust compiler):
`rustc --edition=2024 -O -C overflow-checks=yes independent_oracle.rs -o /tmp/quad-independent`;
run `/tmp/quad-independent`. For the 64-frame pbuffer comparison:
`rustc --edition=2024 -O -C overflow-checks=yes independent_pixel.rs -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o /tmp/quad-independent-pixel`;
`EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 MESA_SHADER_CACHE_DISABLE=true /tmp/quad-independent-pixel`.
These exercise 6,528 chunk builds, exact expansion of 140,757,660 vertices,
22,348 invalid descriptors, and exact comparison of 4,915,200 RGBA pixels
with context recreation and malformed/revision cases. Still not phone GPU
performance; the independent color comparison is not a physical display test.
