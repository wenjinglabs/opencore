# Integrated exact 3D original scene transitions (isolated Mesa harness)

Frozen actual signed 3D MCC1 owner, logical payload reservation, validated
window/pose transaction, original controller, exact min-anchor geometry,
independent global-cell meshing oracle, original float diagnostic and
frozen float24/packed4 section caches in one test scene. Source-only,
no production/APK/client/official assets/real world or device changes.
No new rendering algorithm, global f32 position, remote code, game
compatibility claim, performance benchmark or physical memory measurement.

prepare.py pins the reviewed pose and cache generators/extension sources
and min-anchor source; transitively checks exact owner, budget, registry,
codec, planner, controller, mesh, shader and flat oracle sources. Generated
copies only: narrow crate-private immutable committed-owner borrow and
scene-view factory are appended to scratch budget/session modules, then
existing min-anchor implementation to scratch mesh. All production and
candidate base files unchanged.

## Current committed scene bundle

One immutable borrow from actual WindowSession provides exact currently
committed owner, minimum X/Y/Z section anchor and projection calculated
from the same actual controller pose. The factory accepts only bounded
positive dimensions (<=8192), verifies exact anchor/frame association,
current full body clear and finite projection. Does not accept external
matrix/anchor/pose or expose pending/staged views, mutable owner or raw
controller. Scene borrow prevents mutable transition during a draw.
Diagnostic and both cache arms re-derive each actual current signature
from immutable committed center + six surrounding exact owner entries,
not pending data, raw coordinate offsets or a hash surrogate.

Existing owner+pose transaction retains its independent logical bytes,
slots/jobs and dirty/pin/stale/CRC/clear-body preflight. During isolated
pending move, player motion is intentionally frozen and draws still see
the exact old committed scene. Explicit cancel does not refund live
worker input until actual Drop. On successful owner commit, anchor and
controller pose update infallibly before next scene acquisition.
Cache uses new current exact anchor on every frame; retained overlapping
geometry uses verified signature, not baked global coordinates. A raw
negative test uses old anchor+matrix on **new committed owner**, each
renderer rejects before clear/draw and current framebuffer remains exact.
Scene factory itself cannot issue that mismatched bundle.

## Independent actual Mesa verification

Fresh generated program renders all four paths at 160 x 120:
1. Independent flat geometry, generated from existing independent global
   signed block-cell reference (no optimized neighbor view).
2. Actual float24 Diagnostic streamed one section, alternating scalar,
   indexed and classified neighbor paths.
3. Actual exact float24 retained-section cache.
4. Actual exact packed4 retained-section cache, original expanded geometry.

Full RGBA8 and original quantized D24 readback byte equality on every
frame, rotating draw order. Actual Mesa llvmpipe LLVM 19.1.7. Nonempty
geometry required. Independent signed-key/neighbor stamp construction,
per-section reference faces, vertex counts, exact work stats, cache hit/
rebuild/eviction/upload counts, full cache resident signatures and
live+old/incoming logical VBO accounting compared every frame. Flat oracle
full-world scratch/VBO and offscreen color/depth textures are **test-only**
resources outside bounded diagnostic/cache path budgets and not included
in those metrics. All four verification paths coexist in this test
process; do not mistake them for intended simultaneous production paths.

**66 successful frames per path, 1,267,200 pixels/path, 4 paths** with
four translated routes (negative and extreme signed ±30M X/Z, Y -64/61).
Corresponding initial/horizontal/vertical/far-teleport pixels across
translations byte-identical. Actual horizontal and vertical KeepPose
rebase exact global display coordinates; retained full cells/stamps
identical, camera/vertical velocity retained. Explicit far teleport
target local feet valid, camera retains angles, velocity reset and
variant geometry pixels actually differ. There are **12 successful
window-transition frames**, 32 pending re-renders, 47 total unchanged
failure/pending/cancel re-renders, and 36 old-anchor rejections across
diagnostic/float/packed cached routes (three successful moves x four
translations x three raw renderer paths). Unchanged draws require full
cache hits, zero rebuild/upload, exact old frame/epoch, all old section
arrays/full stamps and all six pose component bits, plus old actual
RGBA+D24 buffers.

Failure gates exercised: actual bad-CRC input and wrong valid encoded
origin, fully staged target with body intersecting unsupported builtin
raw zero, canceled fully staged target with live job, old stale worker
after cancel, outgoing dirty and pinned actual committed sections, and
low actual owner payload-cap refusal before mutation. Cancelled/live
worker accounting verified. No staged geometry or candidate projection
rendered as current. Existing cache-specific GL errors/render capacity
failure are separate from owner transaction; this harness does not claim
a failed mid-frame renderer allocation can restore old framebuffer or
atomically roll back a published owner. All admitted actual scene draws
in this verification succeeded under their explicit renderer budgets.
A future combined admission policy for renderer budgets remains separate.

## Separate requested/logical bounds (not sum or physical RSS/VRAM)

Measured from actual gate counters and renderer state, with independent
cache/oracle sum checks. Maximum fixture 18 sections, two-layer radius1.
The configured vertex limit is 32,768 expanded vertices per section.
Diagnostic scratch budget follows actual Vec cap; one VBO store bounded
by its input, and conservative old+incoming logical bytes independently
calculated from exact reference per-section sequence, not driver memory.
Cache CPU named bound includes object, actual preallocated scratch and
entry metadata and one staging-entry allowance, per existing API. Cache
logical GPU peak old live + incoming is checked before actual uploads.

| Scope | actual measured peak / bound (bytes) |
|---|---:|
| Owner payload reserved peak / max configured | 319,668 / 319,668 |
| Owner retained hot payload peak | 294,912 |
| Owner metadata backing high-water | 2,232 |
| Owner allocation slots peak / job count peak | 39 slots / 2 jobs |
| Uncached diagnostic retained CPU scratch / cap | 98,304 / 786,432 |
| Diagnostic logical live VBO / old+incoming peak | 96,912 / 192,960 |
| Diagnostic conservative logical old+incoming cap | 1,572,864 |
| Float cache named CPU bound | 795,328 |
| Packed cache named CPU bound | 139,968 |
| Float cache logical live / old+incoming peak | 739,872 / 832,464 |
| Packed cache logical live / old+incoming peak | 123,312 / 138,744 |
| Float cache configured logical GPU cap | 14,942,208 |
| Packed cache configured logical GPU cap | 2,490,368 |

Float and packed cache hits/rebuilds geometry exact, 846 hits / 342
rebuilds, 14,019,840 cumulative float upload bytes across verification,
packed bytes exactly one sixth. That is the same counted geometry under
different exact vertex layout, not a speedup benchmark. Pinned packed
shader uniform-source bytes additional 576; actual driver allocation
and padding unknown. Owner payload excludes registry/metadata/stack/
allocator, cache scope excludes owner/driver and test resources; separate
limits not additive physical process/GPU peak. No FPS, power, battery or
device performance inference.

## Reproduction

Use same verified Rust and Mesa on Linux x86_64 with EGL/GLESv2 libraries:

    python3 prepare.py /tmp/new-scene-transition
    rustc --edition=2024 -O /tmp/new-scene-transition/scene_check.rs \
      -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 \
      -o /tmp/new-scene-transition/check
    EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 \
      MESA_SHADER_CACHE_DISABLE=true /tmp/new-scene-transition/check

Aggregate exact counters and renderer in results/host.json and
results/host-renderer.txt only; no raw images or actual user reports.
Existing source owner/pose/cache ARM64 cross-link evidence is separate;
this full host EGL harness is not an Android binary or physical ARM test.
