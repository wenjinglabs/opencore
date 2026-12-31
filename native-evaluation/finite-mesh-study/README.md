# Finite demo 9-material FaceTable experiment (source-only)

**No production or frozen 0.15 changes in this experiment.** Reference:
actual production finite route `typed_runtime::mesh_world_reference`
(from unchanged voxel-opt/native/typed_runtime.rs), actual current original
float renderer (voxel-opt/native/render.rs), actual finite catalog builder
(native-finite-game/finite.rs), actual existing typed-world storage.
One same already validated PlayableTypedWorld throughout each paired
workload; candidate only reads it, no second world/engine or renderer.
The finite original demo has exactly nine approved materials: original
air + six original solid materials + slate + amber. Existing production
typed Fast FaceTable bound8 correctly falls back on this catalog;
specializing bounded generic9 is proposed for finite only AFTER review.
Existing typed8 layout/fallback unchanged; no APK/version/default changes.

## Representation

Mechanically generalized original independent typed-mesh-fast/candidate.rs
loop with const MAX=8 default or 9 (CHECK const assertion in constructor).
Only these bounds supported, immutable private field table. Constructor
validates table count/air index, every raw ID via exact policy fingerprint,
solidity and finite colors. Stores six pre-shaded exact f32 RGB per approved
material in original face order. Per rebuild revalidates policy fp, air
index, count and exact validated cells length; direct checked dense u16
array scan, explicit guarded x/y/z neighbors (out-of-bounds air), original
face visibility mask/order and CCW corners, exact pre-shaded color and
vertex order. No unsafe unchecked indexing, approximate colors,
geometry merging, removed faces, alternate renderer/assets or simulation.
Unknown raw state or mismatched policy rejects / output clear, never
silently approximates with another catalog. >MAX returns None and caller
must use exact existing reference. Unusual preallocated Vec capacity
(non-power-of-two or <4 and nonzero) returns false untouched to preserve
original push/growth behavior via reference fallback. Zero/pow2 normal
capacity: reserve4 as original first push, append same six vertices,
same growth history and retained buffer capacity. No extra retained mesh
or world copy. Benchmark has two caller vectors only for A/B oracle.

On this target old actual FaceTable8 and generic8 both 612B object
(size_of), generic9 684B: +72B vs hypothetical eight entry table, **+684B
vs current finite reference-only active** (one table per activated finite
world, not per block/chunk/frame). No dynamic table backing or new DSO.
Once-only table construction median host CPU 169ns; not frame timing.
Actual finite_placed fixture original seed terrain plus one amber and two
slate cubes (=4 starter weight budget, arbitrary positions), finite_edit
toggles one approved amber cube in empty original sky, even batches
restore initial exact bytes. Other dense/checkerboard/random all-nine
fixtures are synthetic geometry/validation stress ONLY, not valid finite
stock worlds or user data. No MC/protected files involved.

## Host paired CPU: same original float outputs

Rust 1.97 optimized codegen-units=1, x86_64 Linux pinned CPU4.
18 alternating AB/BA groups per scene; A actual frozen production finite
reference, B candidate generic9 (exact same world and Vertex type);
both warmed caller Vec capacities; 4–128 rebuilds/sample depending scene;
editing runs restore original exact bytes; setup/CRC serialization/output
oracle outside timed loops. Store and world unchanged. Full f32 bitwise
position/color/order, exact length+retained capacity and save per pair,
thread CPU+wall separately (host.csv). No GPU/phone timing.
Median microseconds per whole rebuild and median paired B/A CPU delta:

| Shape | Reference | Generic9 | CPU delta | Wins |
|---|---:|---:|---:|---:|
| Original terrain | 188.99 | 67.31 | -61.3% | 17/18 |
| Finite placed slate/amber | 159.96 | 66.81 | **-58.6%** | 18/18 |
| Finite edited cube | 166.84 | 64.81 | **-60.0%** | 18/18 |
| Empty | 17.13 | 4.85 | -70.1% | 18/18 |
| Solid | 403.44 | 126.15 | -68.4% | 18/18 |
| Checker | 1524.49 | 1077.15 | -26.4% | 18/18 |
| Sparse | 103.20 | 74.87 | -29.6% | 18/18 |
| Dense | 726.31 | 375.92 | -42.1% | 18/18 |
| Mixed | 740.64 | 401.01 | -44.5% | 18/18 |
| Boundary | 301.00 | 187.66 | -36.3% | 18/18 |

Meaningful host CPU savings of rebuilding exact same geometry; NOT FPS,
render GPU or energy gains. World mesh rebuild occurs only on relevant
changed revision and upload path remains unchanged. Existing finite
controller gameplay/storage untouched. Recommendation for later integration:
use one bounded FaceTable<9> only in explicit active finite route, preserve
actual existing typed8 path/fallback and old legacy, invalidate/drop table
appropriately on validated policy/world switch/reload; retain fallback for
odd external capacity and >9/unknown policy. Review/package gate required,
no automatic activation by this experiment.

## Verification

Host main oracle PASSED 522 exact meshes, 47,879,976 ordered vertices
and exact capacity/save/revisions through seed/shape/grow/shrink and edits;
existing actual old8 vs generic8 identical size and exact reference output,
old8 correctly refused all actual 9-state finite catalogs. Odd capacity
left untouched then exact reference fallback, foreign same raw IDs changed
approval color rejects and clears (no mutation); 10-approved-state
catalog returns None consistent fallback; CRC-repaired unknown raw cannot
load validated world.

Actual GLES3 software llvmpipe (LLVM19.1.7) current production Renderer,
90 frame comparisons ×160×120 =1,728,000 RGBA8 color pixels and quantized
depth24 pixels bit-identical, top/side/camera and visible edits. Actual
finite_placed top views contained 30 amber RGB pixels and 60 slate RGB
pixels (±2 tolerance for expected values, full pixel arrays bit-exact
between paths), nontrivial depth proven. No render timings. ARM64 Android
ELF relocatable object compiled, no physical ARM/device execution or
graphics driver/phone proof.

Run `RUSTC=<rustc> CPU=4 ARM64=1 ./run.sh`. Native dependencies compiled
from existing source directly. No user private data, no production
APK/source changes.

### Second affinity (pre-integration cross-check)

Same frozen candidate and bench source, same compiler/flags, independent
logical CPU7 (first CPU4). 180 additional AB/BA pairs, all exact runtime
oracles checked; no data removed. CPU7 is a separate pinned affinity, not
an independently identified physical core/phone; CPU topology unavailable
inside this cloud container. Both runs overlap other host workloads.
Raw `host-cpu7.csv` and `table-cpu7.txt`; reproducer:
`RUSTC=<rustc> CPU=7 OUT=host-cpu7-reproduced.csv TABLE_OUT=table-cpu7-reproduced.txt ./run.sh`.

| Shape | Reference µs | Generic9 µs | CPU paired delta | Wins |
|---|---:|---:|---:|---:|
| Original terrain | 230.56 | 72.49 | -65.7% | 18/18 |
| Finite placed slate/amber | 182.46 | 65.51 | -61.6% | 17/18 |
| Finite edited cube | 229.19 | 78.28 | -63.4% | 17/18 |
| Empty | 20.10 | 4.59 | -76.4% | 17/18 |
| Solid | 529.89 | 152.48 | -71.1% | 18/18 |
| Checker | 1724.50 | 1287.33 | -31.9% | 16/18 |
| Sparse | 91.65 | 62.81 | -23.7% | 14/18 |
| Dense | 774.74 | 380.73 | -49.8% | 18/18 |
| Mixed | 707.97 | 376.06 | -40.6% | 17/18 |
| Boundary | 217.13 | 114.42 | -40.8% | 16/18 |

CPU4 and CPU7 together: terrain 35/36 wins, finite placed 35/36,
finite edit 35/36, checker 34/36. Each affinity independently has a
large median benefit for realistic finite routes, but raw tail inversions
remain: CPU4 terrain worst +54.0%; CPU7 finite placed +27.4%, edit
+113.7%, checker +26.0%, sparse +105.7%. These are noisy thread-CPU
samples, not a P99 guarantee. No claim that every rebuild speeds up.
Activation table setup CPU7 144 ns average once per activation. Existing
same 24 B Vertex: checker emits 442,368 vertices (10,616,832 B live),
capacity 524,288 vertices (12,582,912 B = 12 MiB retained) in both paths.
Finite_placed emits 25,128 vertices, capacity 32,768 (786,432 B retained)
in both. Generic9 adds only 684 B table object; no alternate mesh Vec,
no geometry omission/quality change. Process RSS, GPU allocation and
allocator transient old-plus-new growth are not captured by Vec capacity.
The finite9 specialization still merits gated integration for the measured
median rebuild CPU reduction; it does not reduce worst-case geometry
storage, nor justify dropping faces. CPU7 independent verification
supplements the earlier reviewer: 410 independently compared meshes,
38,868,792 ordered exact vertices plus odd/foreign/10+ fallback and save
parity on frozen candidate SHA ac770d54.
