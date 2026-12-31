# Editable 2D streaming packed vertices, actual durable original world

**Source-only experiment: reject a global default.** No change to frozen
0.19 APK/native/Java, no user data, no Minecraft imports or game assets.
This reuses the previously reviewed compact-streaming-vertices v2 (exact
4-byte packed vertices, existing original 2D approved cube mesh/palette
and GLES3 shader), not a new gameplay engine or second implementation.
The exact frozen streaming-edit-durable Game/Owner/SWD1/store adapter is
used in both A/B arms. generate.py checks exact source pins and copies
only original float and prior approved packed renderers with identical
logical peak-accounting additions; cache policy, signature, renderer draw
order and shaders do not change. No production code edited.

## Format, cache and ownership

Float baseline uses 24 B vertex (f32 XYZ/RGB), candidate 4 B exact
integer-local XYZ+original face-color code: coordinates0..16,
solid material IDs1..7 produce code6..47. Prior validated packed v2
integer corner words and exact original CPU f32 color products are reused;
GLES3 glVertexAttribIPointer(GL_UNSIGNED_BYTE) feeds highp uvec4 and an
exact 48-entry highp vec3 palette, same matrix+relative section offset,
mediump varying and fragment shader. No float/RGB quantization, triangle
reorder, geometry omission or quality tradeoff. Same original signature
(center and four known horizontal neighbor stamps plus missing Y sides),
unknown/deferred semantics, actual owner/context and exact signed offsets.
Palette fingerprint bound to renderer lifetime; no arbitrary user byte
input. Only known original approved full cubes, no arbitrary mod models.

Two comparisons with same 9-entry cache cap, same preflight and scratch
vertex cap147456, same deterministic admission/pruning/streaming:
- Equal **vertices** A2 MiB float, Bfloor(2 MiB/6) packed.
  Exact logical number of resident vertices, same hits/rebuild/uploads
  modulo bytes. This isolates representation from more cache admission.
- Equal **bytes** A2 MiB and B2 MiB packed, as actual 0.19 editable
  configured cache cap. Candidate may retain more section geometry with
  same bytes; actual rebuild/hit/streamed counts recorded. No new
  admission policy, no geometry cap reduction or hidden quality change.

For each arm track retained cache data, transient data, scratch Vec
capacity, entry backing and maximum logical GPU cached + previous
transient + incoming upload bytes at upload time. This is conservative
logical accounting for currently retained buffers; not actual GL-driver
allocation, deferred deletion, retired asynchronous buffers, shader
overhead, physical memory or process PSS. Worst logical old+new GPU
bound cache cap + 2*max_section_bytes (float max3,538,944 B/section,
packed589,824 B/section). Scratch grows dynamically (not preallocated);
old+new allocator growth may be bounded separately by twice measured
max scratch backing, not claimed actual RSS. Packed adds 576 B logical
uniform source data and bound policy fingerprint, shared palette exists
in both arms. Both renderers remain !Send, explicit owner-context cleanup
and no implicit context recreation; do not present any partial GL error
as success. Candidate is not enabled or switched dynamically in APK.

Primary references (API compatibility and optimization motivation,
not performance proof):
- [Khronos OpenGL ES 3.0 specification, sections 2.8–2.9](https://registry.khronos.org/OpenGL/specs/es/3.0/es_spec_3.0.withchanges.pdf):
  integer vertex input type compatibility and stride.
- [Arm Mali Bifrost family performance counters](https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/mali-bifrost-family-performance-counters):
  vertex attribute and varying bandwidth matters, microtriangles
  can be costly. This does not prove packed shader gains on phones.
- [GLSL ES 3.00 specification](https://registry.khronos.org/OpenGL/specs/es/3.0/GLSL_ES_Specification_3.00.pdf):
  highp integer and precision declarations; actual driver tested below.

## Actual correctness and durable fixture design

Synthetic original fixed seed2027, center(-1,-1), one Y layer0/radius1,
nine sections, original approved registry and exact generated base. Full
checker in surrounding sections authored using actual original generator
and checked Delta edits up to 16,384 entries (fixed max SWD1 wire196716B).
Center remains original clear spawn. Actual store exclusive new empty
write, compare-and-swap to verified authored wire and Ready reload;
no raw user save or synthetic clean ack. This authored wire increments
delta revision per recorded entry (unlike separate UI test fixture rev2);
same fully materialized geometry/count and exact actual saveable codec.
Near-max 16,382 entries allows deliberate original in-center ray place/
remove. Sparse actual seam ray route uses fixed signed neighbor target.
Empty/solid authored surrounding cases test cache and known geometry.
Before shift after edits, actual durable save fsync/readback/ack; dirty
shift refusal verified, no implicit save. Fresh authoritative reopen
validates actual bytes. Full-cap attempted new ray edit refuses exactly
without changing authority, visible geometry, pose or revision.

64 actual host EGL frames (160x120 = **1,228,800 pixels per compared
format**, both float, packed and independent flat reference) exact
RGBA8 + sampled quantized D24 depth. **10,115,856 ordered packed vertices**
expanded and checked all original float XYZ/RGB bit patterns and
independent reference geometry/stats; no coverage/draw omission.
Both equal budgets, max checker, lower-cap actual edit, sparse seam
edit, empty/solid, actual save and fresh reopen, signed far and return,
zero-cache streaming fallback. Foreign current EGL draw/destroy refused
with logical metrics unchanged; exact original context restore renders
same output; tiny mesh limit fails closed. ARM64 API29 real cross-link
probe includes old+packed renderer, actual store and controller, one
export, four16KiB PT_LOAD and integer attribute symbol, stripped478784B.
No physical Android execution or new APK size claim.

## Actual measured resource deltas

Full checker cold (88,804 known faces, 9 draw calls each):
- uploaded logical payload 12,787,776 -> 2,131,296 B (-83.3%);
  scratch high-water 3,145,728 -> 524,288 B (-83.3%).
- equal vertices: 1,748,160 -> 291,360 B cache and 796,032 ->
  132,672 B transient, logical old+incoming peak5,174,208 -> 862,368 B.
- same2 MiB budget: 1,748,160 -> 1,998,624 B cache (more cached
  geometry, **not lower cache alone**), transient796,032 ->132,672 B.
  Cache+transient+scratch retained logical sum (including new576 B
  uniform source only) 5,689,920 -> 2,656,160 B, roughly53.3% lower.
- same-byte warmed max checker: exact same 88,804 faces and 9 draws,
  original cache hits2/rebuild7 -> packed hits8/rebuild1; upload
  11,039,616 ->132,672 B (-98.8%). Actual conservative old+incoming
  logical GPU peak5,174,208 ->2,263,968 B (−56.2%). Scratch high-water
  retained subsequently after switching to sparse by existing policy;
  no duplicate full mesh.

## Host A/B performance — no global default

Two disjoint CPU affinities 2,3 and 5,6 measured sequentially in Dot
Linux x86_64 Mesa llvmpipe, two software-renderer threads. 8 balanced
AB/BA sample pairs per 14 scene/budget choices per affinity = **224
paired samples, 1,568 matched measured frames**. Each arm owns one
independent actual durable fixture and renderer, shader linked before
timing. Actual world movement/edit/shift preflight and fsync outside
timed draw, all paired final exact RGBA+D24, resident state/pose and
actual authoritative SWD wire bytes equal. Timer measures render-thread
CPU and wall completion including glFinish. Main-thread CPU does not
count Mesa workers. This is software Mesa completed rendering,
not physical GPU/frame presentation, app startup, whole game FPS or
phone power. Per-pair ratios on completed draw sums, median over8
pairs; raw per-frame median/P95 also retained. Dense cold is first
actual draw after linked program, not app startup. No outlier filtering.

Equal byte 2MiB (candidate paired median % change; negative is better):
| Case | CPU affinity2,3 / 5,6 | completed wall2,3 / 5,6 |
| --- | --- | --- |
| Dense cold | -8.3 / -29.8 | -10.2 / -27.8 |
| Dense stable | -17.6 / -2.3 | -18.7 / -3.4 |
| Dense actual edit | -35.1 / -38.1 | -31.4 / -35.4 |
| Dense far/return shift | -19.5 / -23.4 | -8.2 / -20.9 |
| Sparse stable | +32.9 / +10.6 | +42.8 / +9.1 |
| Sparse walk | -13.0 / +6.3 | -8.8 / +9.3 |
| Sparse edit | +13.4 / -16.7 | +21.9 / -13.2 |

Equal vertex budget dense cold/stable/edit/shift also have consistent
median improvements over both affinities. Equal-vertex sparse stable
completed wall **+23.2/+44.2%**, despite same hits/draws and reduced
payload; no global default. Tails are noisy on this shared host,
especially sparse stable and dense shift return; e.g. equal-byte
dense-edit completed P95 improves9.61→7.41ms and48.23→26.58ms but
equal-vertex dense-edit P95 sometimes regresses. All raw data and
wins retained; do not infer physical ARM/Adreno/Mali percent or
guarantee smoothness from average/median. Dynamic GPU palette indexing,
driver work, cache interaction and software rasterizer scheduling could
contribute; this study does not attribute a hardware bottleneck.

Decision: keep 0.19's current default float. Preserve packed as a
separate measured candidate for dense cache pressure or future explicit
phone A/B. A future adaptive choice needs real same-device same-scene
sustained P95/P99, memory and thermal evidence, transition cost and
rollback gates; never retain two active mesh caches just to claim
memory savings, never reduce known geometry quality. Do not silently
activate based on host median only.

## Reproduce

    export RUSTC=/path/to/rustc
    ./run.sh /tmp/editable-packed-host
    python3 summarize.py /tmp/editable-packed-host
    export NDK_LLVM=/path/to/ndk/r27c/toolchains/llvm/prebuilt/linux-x86_64/bin
    ./run-arm.sh /tmp/editable-packed-arm

Only actual host-authored disposable private app-like directories.
No user files, network, Android install, binary in repository, or
external asset content. Source, raw reproducible aggregate data and
verification retained.
