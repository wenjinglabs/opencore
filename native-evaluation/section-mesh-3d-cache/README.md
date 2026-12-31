# Experimental bounded 3D section mesh cache (float24 and packed vertex4)

**Source-only, not a production default or APK change.** The same original
actual immutable Owner3D, exact 3D mesher and GLES3 diagnostic shaders are used.
No face-instancing path, new gameplay, extra engine, real Minecraft assets,
changed owner/dirty/admission logic, or reduced geometry/quality.

## Design and strict accounting scope

The fresh `prepare.py` pins exact previously reviewed compact mesh/renderer and
its generator, which in turn pins the original 3D mesh/actual Owner3D sources,
registry/codec, camera and independent oracle. Only the generated copy of
`packed_gl.rs` includes `cache.rs`, sharing its private GLES helpers and
exact original float or packed-vertex shader. Two const-generic cache arms
have identical control flow and logical expanded-vertex limits; only actual
vertex representation and vertex attribute layout differ.

Each sorted cache entry is a full `Signature` from the real live immutable
center and **six** actual neighboring views (center/neighbor owner, signed
Key, generation, revision, metadata_revision, payload tag, dirty/pinned,
Option presence and exact registry fingerprint). The signature is re-derived
from the real committed owner each draw, not from supplied metadata or a hash.
Only exact signature match reuses previous geometry and its exact known/
deferred/unsupported counts. No unknown state is coerced to air. Even a
metadata-only pin/acknowledgement is conservatively invalidating. Empty mesh
entries also cache, avoiding pointless rebuilding. Sorted `Key{x,y,z}` lookup
uses binary search; insertion preserves exact order. Same owner+Frame skips
pruning; a changed Frame/owner prunes absent or foreign entries first. Every
surviving entry still compares its new full live stamp. Pending staged sections
are not visible. No raw mutable views, no synthesized stamp from a caller.

One independent VAO/VBO per nonempty cached section, same draw order and original
per-frame local 3-axis anchor displacement (not baked into vertex data), so
retained geometry remains valid on exact overlapping stamps after a rebase.
No global coordinate float subtraction. No instancing, frustum culling or
border certificates. `ContextToken` is created by the EGL lifecycle owner
for each context creation, has unique process-local generation and `!Send`;
cache additionally checks actual current EGL display/context on every draw or
destroy. Explicit lifecycle contract: on loss/destroy/recreation, caller must
retire old token/cache, use a new token and new cache. Numeric EGL handles can
be recycled; this study does not pretend equality of handles detects a recreated
context if caller violates lifecycle. All GL resources exclusive to this cache.
Explicit `destroy` while the exact context is alive frees its VAOs/VBOs/program;
if context was lost/destroyed, abandon stale cache without issuing delete calls
to the new context. No automatic cross-context Drop GL calls; caller must not
silently leak a still-live context's resources. Any detected actual GL error
poisons the cache and prevents further successful draws/reuse.

Constructor takes explicit `Limits{entries,expanded_vertices,cpu_backing_bytes,
gpu_logical_bytes}`. Reject out-of-range count/vertex limits, checked overflow,
CPU budget too low; allocate exactly one selected scratch Vec and sorted entry
Vec, reserve full explicit capacity immediately. Reject unexpected larger
actual allocator capacity. No later Vec growth or realloc during draw. Named
CPU budget includes object `size_of`, retained metadata Vec, selected scratch
Vec, and one logical staging entry (not total compiler stack). Input owner's
payloads, allocator overhead/roundup, shader temporary source/driver overhead,
GL object/VAO/program metadata and uniform internal padding are **not** included.
The separate QA Owner3D payload budget is unchanged; combining limits is a
future caller policy, not additive physical RSS or GPU peak proof. Exact
packed color payload adds a one-time 576 logical uniform-source bytes; original
Palette allocated outside both paths. No retained expanded copy with packed.

Before each actual nonempty upload, require `gpu_live + incoming_bytes <=
gpu_logical_bytes`, including old VBO for same stale key. New VAO/VBO uploaded
into temporary handles, not published until GL success. After success, replace
old entry and delete old VBO/VAO. If cap/mesh/GL upload fails, no new signature
is published and old stale signature is not drawn as current; actual GL error
poisons, documented synthetic test abort permits retry. Earlier successful
entries in a failed frame can remain exact cache entries; no failed/partial
frame is a successful draw. Checked preflight for view/policy/count and exact
per-section vertex limit. Empty entries need no GL allocation. Caller needing
smaller budget must explicitly use the existing uncached diagnostic or smaller
window after retiring prior cache; **no automatic fallback, hidden eviction of
resident geometry or silent quality reduction**. This intentionally tests the
all-resident cache bound, not a selective budget-driven LRU policy.

`gpu_live`: sum of published current logical buffer store bytes; `gpu_peak`
tracks maximum sum old live + incoming proposed upload attempted under budget.
Evict/delete outside-window before new admission, but GL driver can defer
actual resource destruction and retain multiple stores. No real GPU memory
cap, RSS, bandwidth/power or thermal inference from logical accounting. Error
handling is for the documented single cooperative GL context; no deliberate
OOM injection, malicious external GL mutation, physical context loss or
physical Android execution claim.

## Verification

- `verify-cache.rs` actual surfaceless Mesa llvmpipe LLVM 19.1.7 (256-bit),
  160×120 RGBA8 and original quantized D24 readback. **55 frames / 1,056,000
  pixels per path**, exact original uncached float against cached float and
  cached packed. Independent BTreeMap oracle derives expected complete
  signatures, per-section faces from global `block_cell`, cache work and
  old-plus-incoming logical bytes. All 392 sections of max radius3,height8
  actual sparse and empty, near ±30M signed boundaries and Y extremes,
  multiple original cameras, checker/unsupported, warm same/changed camera.
  Exact cache stats and bytes match model. Actual vertical boundary edit and
  metadata-only acknowledgement each rebuild exactly 7 of 27 (center/six
  adjacent), pending transition full hits / zero upload, committed rebase and
  nine rapid 3-axis shifts, same-registry foreign owner invalidates all.
- Strict constructor CPU budget at exact bound−1, too few entries, vertex
  limit insufficient, GPU 0 only empty, GPU 144 can hold a 144B packed
  resident but refuses 144B stale replacement coexistence; old signature and
  live bytes unchanged. GPU 288 permits replacement with exact peak 288.
  `--cfg cache_fault` injects failure *after* successful real upload but before
  publication; deletes new handles and confirms old unchanged, retry exact
  pixels. Real GL invalid enum before frame poisons, later draw refuses.
  New lifecycle token same actual context and foreign actual EGL context
  reject, restoring original context rejoins and matches. No silent success.
- Android ARM64 API29 Rust 1.97 / NDK r27c exact original + compact cache/link
  probe, four PT_LOAD 0x4000, dynamic GLES3 `glDrawArrays`, integer attrib,
  uniform, buffer, EGL imports. SHA256
  `e796cdbc3469bdee19107fe80191ccef1652e7b5cd1f808315798e04c0da6396`.
  No phone execution or release integration.

Primary source: [Khronos GLES 3.0 specification](https://registry.khronos.org/OpenGL/specs/es/3.0/es_spec_3.0.withchanges.pdf)
for buffer data, attribute arrays, VAO state, draw/deletion and context behavior;
[Android vertex data management](https://developer.android.com/games/optimize/vertex-data-management)
for why contiguous appropriately packed vertex payload can help. Exact outcome
is our own tested original code; neither paper/spec implies this cache is faster
on a particular physical GPU or that deleting the GL name releases memory
immediately.

## Measured host cost and bounded tradeoff

Dot cloud x86_64, Rust opt3/codegen-units1; Mesa llvmpipe with two software
threads inheriting pinned logical CPU6, then CPU7. Not assumed independent
physical cores, no phone. Four balanced orders per case/affinity (each arm in
each ordinal once, pairwise before/after balanced): **64 quartets, 256 raw arm
samples**. A float24 diagnostic re-emits/reuploads on every frame; B packed4
diagnostic does the same; C float24 cache, D packed4 cache. Actual
`glFinish` inside measured region, RGBA8+D24 exact readback outside each arm's
timing. 184 sampled frames per arm across both affinities (3,532,800 pixels per
arm), plus warm-up. Only current thread CPU, not total Mesa CPU, and completed
wall. Sample sums route frames, table paired median `(candidate/A−1)` or
corresponding ref, not ratio of separate medians. Fixed seeded original shape.
Setup (renderer creation, pre-reserved capacity, shader compilation) and actual
Owner edit/shift preparation excluded *equally* from renderer timings; cold
case is explicit foreign-owner switch (old cache prune + full rebuild) in
already created renderer, not app or initial context cold start. Warm repeated
same camera/geometry; movement is four different original cameras. Actual
edit/shift frames use newly committed exact owner. Cache draws same geometry
and still processes full shader vertices: hits save CPU generation and GL
uploads, not GPU shading or frame presentation.

Paired **completed wall** medians CPU6 / CPU7, negative faster:

| route | C/A exact float cache vs float reupload | D/B packed cache vs packed reupload | D/C packed vs float cache |
|---|---:|---:|---:|
| cold-switch max392 | +21.4 / +18.4% | +17.3 / +0.6% | -2.2 / -16.6% |
| warm max392 | -23.9 / -19.4% | +3.0 / -31.9% | +30.8 / -2.3% |
| camera movement, 98 sections | -26.6 / -24.5% | -24.8 / -32.5% | -13.8 / -13.2% |
| actual vertical seam edit, 27 sections | -12.6 / +1.2% | -1.7 / -19.8% | +17.2 / -18.4% |
| rapid XYZ shift, 75 sections | +10.6 / +6.8% | -4.0 / +13.1% | -7.3 / -9.3% |
| horizontal shift, 75 sections | +15.7 / +10.8% | -1.7 / -5.9% | -19.8 / -10.0% |
| warm checker, 49 sections | -7.6 / -7.9% | -1.9 / -4.4% | -13.1 / -10.0% |
| warm empty, 392 sections | -94.5 / -94.2% | -91.0 / -92.2% | +36.4 / +2.5% |

Warm max C/A current thread CPU -26.4/-22.6%, completed wall -23.9/-19.4%,
8/8 paired wins. D/B warm-max wall noisy (+3.0/-31.9%); movement -24.8/-32.5%
8/8 wins. Empty current-thread CPU C/A -94.9/-95.5% and D/B -91.5/-92.7%,
all 8/8 wins, but empty diagnostics allocate **zero** scratch and no logical
payload; all-resident fixed-cap caches still reserve large CPU backing.
Median results have noisy outliers (e.g. C/A camera CPU6 one +95.3% completed
pair). Small four-pair per affinity design does not establish P99 or device
throughput/power.

Exact non-time work counts per paired route (same both affinities):

| route | frames × sections | cache hits | rebuilds A/B → C/D | float upload A → C; packed cache D bytes |
|---|---:|---:|---:|---:|
| cold-switch max392 | 1×392 | 0 | 392→392 | 32,656,176→32,656,176; 5,442,696 |
| warm max392 | 3×392 | 1,176 | 1,176→0 | 97,968,528→0; 0 |
| move vertical camera | 4×98 | 392 | 392→0 | 27,883,008→0; 0 |
| vertical edit | 4×27 | 80 | 108→28 | 8,368,128→2,852,928; 475,488 |
| rapid XYZ shift | 3×75 | 0 | 225→225 | 18,739,728→18,739,728; 3,123,288 |
| horizontal shift | 3×75 | 36 | 225→189 | 17,192,160→14,421,744; 2,403,624 |
| warm checker | 2×49 | 98 | 98→0 | 168,763,392→0; 0 |
| warm empty | 3×392 | 1,176 | 1,176→0 | 0→0; 0 |

For rapid XYZ shift there is no complete surviving center+six-neighbor
signature at these dimensions even though some payload overlaps. This is
conservative, intentional, exact—not an assumption that shifts always hit.
Horizontal shifts retain some exact signatures (36/225). Cache cannot speed
cold reupload by magic. At worst case checker, caching saves reupload but
retains much larger live geometry; comparing only warm CPU is misleading.

### Actual memory deltas

Each cache has named CPU backing 232B object + 456B logical staging entry +
456B per pre-reserved section metadata + selected fixed scratch (3,538,944B
float or 589,824B packed with max expanded vertex cap). Exact actual `Vec`
capacity, not an estimate. Diagnostics grow a single scratch to observed peak
and retain one last logical buffer instead of a full-window cache; raw
`cpu_named_cache=0` and metadata/object columns zero for diagnostic mean not
metered by *cache* scope, not absence of diagnostic object/stack. `vbos` counts
live nonempty logical stores (diagnostic owns one buffer even when empty).

| case/arm | CPU scratch backing | cache named CPU total | last/live logical GPU | peak old+incoming logical bytes |
|---|---:|---:|---:|---:|
| max sparse A | 196,608 | n/a | 72,144 | 198,432 |
| max sparse B | 32,768 | n/a | 12,024 | 33,072 |
| max sparse C | 3,538,944 | 3,718,384 | 32,656,176 | 32,656,176 |
| max sparse D | 589,824 | 769,264 | 5,442,696 | 5,442,696 |
| checker A | 3,145,728 | n/a | 1,695,744 | 3,465,216 |
| checker B | 524,288 | n/a | 282,624 | 577,536 |
| checker C | 3,538,944 | 3,561,976 | 84,381,696 | 84,381,696 |
| checker D | 589,824 | 612,856 | 14,063,616 | 14,063,616 |
| all-empty C | 3,538,944 | 3,718,384 | 0 | 0 |
| all-empty D | 589,824 | 769,264 | 0 | 0 |

Both caches set same expanded vertex limit; logical GPU cap 128MiB float and
floor(128MiB/6) packed to give equal logical geometry budget, no evictions
inside current frame except stale replacement. Actual `gpu_peak` includes
replacement old+incoming (seam edit final float 2,092,032 B, peak 2,212,416;
packed 348,672 B, peak 368,736). Diagnostic A peak is derived from exact B
tracked peak×6; B and A same output/order/calls. Cache retains more GPU than
streaming, D exactly one-sixth C for identical complete vertex work, but not
one-sixth whole process. CPU budget cap counts reserved scratch even if no
faces; intentionally simple strictly pre-reserved study, not dynamic sizing.
Uniform-source bytes 576 per packed renderer, driver memory unknown. Test
arm instances coexist only to compare, no claim production would retain four.

**Decision:** keep exact cache experiment. It demonstrates stable warm build/
upload elimination and useful warm completed speedups, but cold/shift costs,
metadata and full-window GPU residency (particularly checker 84MB/14MB) make a
universal cache default inappropriate for a low-memory phone engine. No
production adoption; next useful question is budget-aware selective hot mesh
admission, with physical ARM64 driver/thermal measurements, same-output
proof, no quality reduction and an explicit uncached fallback. Don't auto-pick
packed as fastest from these noisy host routes.

Reproduce fresh directories:

```sh
RUSTC=/path/to/rustc CPU=6 ./run.sh /tmp/new-cache6
RUSTC=/path/to/rustc CPU=7 ./run.sh /tmp/new-cache7
# Copy host.csv into matching results/host-cpu{6,7}.csv; compare verify.txt.
python3 summarize.py results > results/summary.csv
RUSTC=/path/to/rustc NDK_LLVM=/path/to/ndk/llvm/bin ./run-arm.sh /tmp/new-cache-arm
```

Independent review additionally exercised 108 actual RGBA8/D24 frames, 516
exact invalidations in all six signed directions including metadata ack/pin/
unpin, 567 stable hits and foreign-owner prune, separate exact GPU model and
low-cap/context checks. The current 3D controller's anchor is min X/Z whereas
this mesh anchor is centered X/Z; the integrated QA route must compose exact
integer anchor displacement into the view matrix under one immutable committed
scene lease (no pending stage or global float coordinate subtraction).
