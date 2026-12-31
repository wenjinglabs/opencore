# Ordered packed unit-face renderer candidate

**Isolated experiment, no production renderer mode or default change.**
The existing original gameplay uses the same finite 32×24×32 world and
six original full-cube materials. Rather than greedily merge rectangles,
emit the full exact original occupied→air unit faces in Y/Z/X cell order,
same face order, same six triangle vertices per quad. Store xyz as three
unsigned bytes (integer coordinate bounds) plus exact block×6+face color
index. Existing packed shader decodes nonnormalized byte position and
original f32 palette. Existing PackedRenderer for this experiment uses
chunk0 for the full ordered mesh and three empty chunks (four objects, one
nonempty draw); no simultaneous retained float and packed mesh is proposed
in runtime. This differs from the current optional four-chunk greedy path,
which had small host raster differences and remains unchanged.

## Correctness and memory

900 exact ordered mesh comparisons, 100,638,636 f32 vertex position/color
bit tuples, unchanged integer geometry/winding/order and exact capacity
vertex counts. Actual GLES3.2 software Mesa llvmpipe pbuffer 320×240:
63 paired frames, 4,838,400 exact RGBA pixels, covering 48 camera turns,
normal terrain/overhead, seam/world-edge edits, checker, solid, empty,
sparse scenes. Pixel proof applies to this host/driver/cases only, not
depth equivalence on every GPU or actual Android presentation.
AArch64 Android object built; no hardware execution.

| Logical retained vertex buffer | Float | Ordered packed |
|---|---:|---:|
| Original terrain | 786,432 B | 131,072 B |
| Checkerboard | 12,582,912 B | 2,097,152 B |
| Dense random | 3,145,728 B | 524,288 B |

Same count, 24→4 bytes/vertex, −83.33% logical retained CPU capacity
and vertex payload bytes for these cases. Not process RSS, GPU memory
or memory measured on a phone. Four renderer objects and driver overhead
not measured. No extra copy into float in actual packed render. Empty
retains zero buffer from fresh creation but previously grown buffer is
reused. No global memory / install size guarantee.

## Host CPU and actual software renderer performance

Two pinned CPUs, 12 alternating AB/BA pairs each; Rust1.97 optimized,
thread CPU and wall. Mesh-only sample builds full world 180 times (40
for dense/checker). Float control is the **optimized production**
float mesh, not the superseded slow baseline. Exact decoded position /
palette and capacities checked after every pair.

| Mesh rebuild | CPU5 paired median thread CPU | CPU8 |
|---|---:|---:|
| Terrain | +2.6% | +2.2% |
| Empty | -1.7% | -6.9% |
| Solid | +11.4% | +7.1% |
| Checkerboard | -38.5% | -42.4% |
| Sparse | -2.6% | +0.1% |
| Dense random | +0.7% | +2.5% |

Actual software EGL 160×120, single llvmpipe worker, 30 terrain /8 checker
frames per sample, 12 pairs per workload, exact final VXL and RGBA
readback after each pair. Steady = same uploaded mesh, edit = deterministic
changed cell + rebuild + upload, both draw and glFinish.

| Actual software pipeline | CPU5 wall / thread CPU | CPU8 wall / thread CPU |
|---|---:|---:|
| Terrain steady | +6.8% / +13.4% | +10.4% / +5.5% |
| Terrain edit | -5.2% / -5.9% | +1.4% / +0.9% |
| Checker steady | -3.8% / -6.6% | -0.8% / +1.9% |
| Checker edit | -18.2% / -26.4% | -18.0% / -22.2% |

Terrain steady regresses on both host CPUs; checker edit strong, other
cases mixed. Memory saving is real at logical buffer level, but not a
universal speed improvement. Keep as a candidate for explicit low-memory
quality-preserving test path only after Android/device visual and sustained
performance gates. No default, no reconstructing this as a guaranteed
FPS win. Do not use old greedy or reference shader changes as implicit
quality reductions.

Raw [mesh CPU5](results/host5.csv) / [CPU8](results/host8.csv);
[EGL CPU5](results/egl-perf5.csv) / [CPU8](results/egl-perf8.csv);
[exact raster log](results/egl-exact.txt).
Run `RUSTC=... CPU=... OUT=... bash run.sh`, requires local Linux
EGL/GLES test libraries and Rust Android target, no network.

## Primary technical references

[Khronos OpenGL ES 3.0.6 specification](https://registry.khronos.org/OpenGL/specs/es/3.0/es_spec_3.0.withchanges.pdf)
defines direct nonnormalized integer-to-float vertex attribute conversion;
the finite original integer positions and face index fit in one byte each.
[Arm GPU Best Practices Developer Guide](https://documentation-service.arm.com/static/67a62b17091bfc3e0a947695)
discusses reducing attribute bandwidth with narrower formats.
[Arm attribute memory layout guidance](https://support.arm.com/documentation/101897/0400/Vertices/Attribute-memory-layout)
explains why separate position streams may benefit hardware with phased
vertex shading. These are design motivations, not proof on our phone.
This specific packed stream has the position and palette index in one
four-byte attribute; real vendor performance counters would be required
to justify a different stream or automatic GPU selection. Host software
results above outweigh generic performance assumptions.

Independent reviewer: 224 separately constructed cases/25,613,532 exact
ordered vertex tuples and outward triangle oracle, invalid coordinates/
material excluded, same save/revision and capacity. Reversed B→A real
EGL order matched all 63 frames; 10 invalid dirty coordinate/code/
triangle/NaN inputs rejected and eight cached-image recovery cases exact.

Additional actual FBO test `egl_depth.rs` uses the shared original
RGBA8/D24 offscreen capture and reads depth through an integer-color
capture shader with 24-bit quantization. Same 63 paired views/edits/
scenes at 160×120: 1,209,600 exact RGBA and quantized depth pixels,
zero differences. This supplements the 320×240 pbuffer color test;
still software Mesa only, not universal device parity.
[raw depth log](results/egl-depth-exact.txt).
