# Original bounded 3D scene service (source-only candidate)

Independent integration for a future native preview: one read-only generated
multi-Y original world, explicit movement/window transactions, exact
committed scene and bounded actual GLES renderer service. No changes to
production or 0.19/0.20 APK, Minecraft/Java mods, external saves/assets,
networking, accounts, JNI or Android UI. Modern Java mods are **not**
supported by this original engine candidate.

prepare.py pins reviewed integrated-scene source and generator, transitively
pinning the pose/budget/actual MCC1 owner, controller, mesh/cache and
original shader sources. Generated scratch tree only. No changes to frozen
base modules. Newly authored original terrain and service source are in
original.rs, presenter.rs and service.rs.

## CPU session contract

Fixed bounded radius1, height2: 18 actual 16³ hot sections. Explicit
Center{x,layer,z} selected by caller verified by exact signed Frame (radius
margin in X/Z, whole two-layer vertical span), explicit finite initial
local feet, complete collision body clear against exact original registry.
No implicit spawn or missing-as-air. All eight original types exact
canonical registry binding. Pure integer seed+global signed coordinates
sample original periodic multi-Y solid/fill/surface bands, deliberate
one-block stairs in an unobstructed corridor, authored small decorations;
Euclidean modulo on signed cells. No imported content or raw-ID coercion.
The bounded private generator fills one fixed section via actual MCC1
encode/decode. No externally supplied encoded bytes in service API.

OriginalSession exposes:
- Ready vs Pending{staged,total}; selected signed center, exact local
  minimum anchor/current pose, revision and owner epoch, immutable
  committed reads, named owner budget and metadata counters.
- Explicit step, look, jump through same immutable shared controller,
  no editing action; original finite dt/control clamping preserved.
- One opaque actual owner ticket per explicit shift (-1..1 per axis,
  including XYZ, nonzero total) or teleport (chosen signed center and
  local target feet). No implicit teleport or automatic load. While
  pending normal controls and current teleport refused, old committed
  scene/pose stable. stage_next creates actual leased original encoded
  section, validates stage and advances only on success. commit only
  when complete, actual private old/staged full body gate then infallible
  owner+pose update, vertical velocity preserved for exact overlap and
  reset only on deliberate teleport. cancel and stale ticket exact.
- Explicit same-window teleport checked against original committed cells.
- Process-local monotonic scene revision checked before each actual
  step/pose commit and then updated infallibly. Diagnostic counters
  saturate rather than wrap, not unique player/device/run counts.
  Malformed/budget/dirty/pin/blocked/stale/cancel failures preserve old
  committed pose/owner; pending data remains private. CPU/GL lifecycle
  service façade exposes no mutable owner. No actual saved-world writes.

The authored stairs use signed global periodic coordinates and each
one-block rise; real original controller must jump/climb across Y=16,
not teleport for the traversal proof. Arbitrary input center/spawn may
legitimately fail due solid structure; no generated hidden fallback spawn.

## Complete offscreen front and bounded renderer policy

Presenter creates two actual private GLES RGBA8+D24 offscreen framebuffer
targets at fixed explicit dimensions <=512×512, same creating EGL context.
Checked separately named logical attachment budget = width × height ×
2 targets × (4 color + conservative 4 depth) bytes. Actual driver depth
packing/metadata/VRAM unknown; no screenshots or texture readback in
public service API. Test-only front-handle hook under service_fault for
independent Mesa readback, absent from normal probe.

Only immutable current committed SceneView provides owner, minimum
anchor and actual shared control projection in one borrow. No caller
matrix or anchor injection, no staged geometry. Before renderer
admission, a bounded actual per-section indexed mesh proof counts exact
geometry and full signatures. Temporarily reserve one exact float
vertex-limit scratch, then drop all preflight geometry and retain only
fixed inline 18-section count/signature proof per exact owner id,
committed Frame and owner epoch. Reused on camera-only updates.
Preflight scratch can coexist with old renderer and both offscreen
targets; independently accounted, not an aggregate RAM cap. No raw
duplicate mesh retained. A move need not automatically rebuild until
next draw.

Explicit renderer budgets for proof scratch, diagnostic scratch,
diagnostic logical old+incoming VBO, cache named CPU and cache logical
GPU. Float24 cache admitted only when actual exact proof fits configured
CPU and conservative existing cache live + potential incoming bytes
(all nonmatching signatures; no assumed prune savings) within provided
GPU cap. Otherwise choose bounded uncached diagnostic for that epoch.
Choice reused per exact owner/epoch, no oscillation for camera-only
frames. Before switching path, explicitly retire old renderer in exact
creating context; do not own two renderer paths for active draw at once.
No automatic cap enlargement, silent eviction, geometry degradation,
cached packed/Java fallback or hidden retry. Actual renderer failure
after admission is a failed frame, not a successful diagnostic fallback.
The diagnostic capacity is validated beforehand; if insufficient or
proof fails, no complete presentation is claimed.

Draw only back framebuffer, using actual renderer, exact current
committed SceneView. Only after complete expected section count and
actual GL completion/error checks (host diagnostic glFinish, not
recommended as production per-frame policy) publish the back target
as front and exact Receipt{sequence,owner_id,owner_epoch,scene_revision,
mode,sections,draws,hits,rebuilds,upload_bytes}. No fallible work after
publication. On renderer/GL/validation/failure, previously verified
front remains untouched (or absent if no success). If current owner
or pose advanced, previous receipt remains **stale**, never reported as
current. This is a verified complete offscreen frame, not presentation
to physical display. No automatic screen copy or implied display FPS.

A genuine GL error flag observed after binding back but **before any
actual renderer call** latches a recoverable pre-draw fault; explicit
same-live-context reset retires tracked renderer, re-evaluates bounded
mode and leaves complete front untouched. Actual renderer construction,
draw or completion failure can discard/lose untracked temporary GL
resources in pinned renderer cleanup; same-context exact retirement
cannot be attested. Such ambiguous failures, and any actual renderer/
target cleanup error, latch RetirementUncertain permanently for that
presenter, never transformed into later successful reset/draw/close;
explicit known EGL context retirement outside service required. Failed
initial target construction likewise requires dedicated context owner
retirement if its cleanup is not confirmed. Context identity
and explicit lifetime required; a recycled numeric handle cannot
establish same actual GL context. No automatic Drop cross-context GL
deletion. Close explicit, pending must be canceled, retirement checks
succeed before releasing world. Lifecycle Ready / Pending / Closed,
separate renderer fault and complete/stale receipt.

## Actual local Mesa proof and separated accounting

Authored deterministic route, 160×120 llvmpipe LLVM19.1.7, both exact
budget policies independently run. **326 actual shared controller
walk/jump calls, max global feet Y=17.172515869140625** starting at
14.001; crossed Y=16 stairs by physical controller, not teleport.
Validated signed horizontal/vertical KeepPose then extreme far teleport
at center(1,874,999,-64,-1,874,999). Every successful front compared
against existing independent flat global-cell reference with same
committed min anchor/current pose. 9 route frames per policy, 172,800
RGBA8 + quantized D24 pixels per policy, exact across configured
renderer policies and independent flat oracle. Explicit stale-front
checks on owner/pose advancement, invalid center/layer/initial body/
shift delta, incomplete pending, frozen motion, actual CRC, blocked
body, cancel/stale ticket, low owner cap, cleanup refusal. Before and
after failures, compare full committed cells/stamps/epoch/revision/pose
bits and previously published front pixels. Four genuine GL_INVALID_ENUM
pre-draw flags (after binding back, checked before renderer) across
policies leave old complete front untouched; eight stale receipt checks;
explicit supported reset produces correct new full front. Separate actual
GL error delivered into diagnostic back draw (partial back possible),
old stale front exact, no same-context reset/close/draw accepted. Separate actual GL cleanup-error
context, four renderer RetirementUncertain refusals across reset/reset/close/draw,
old complete front byte-identical until explicit known context retirement.
Additional separate actual target-cleanup error after successful renderer
retirement: receipt invalidated, repeated close rejects (two more refusals),
explicit known context retirement outside service. The ambiguous draw
context adds four RetirementUncertain refusals (10 total).

At configured 1 MiB logical float-cache cap, actual 8 frames cache and
1 bounded diagnostic fallback (conservative old+incoming proof). At
configured **512 KiB** float-cache cap, all 9 frames bounded diagnostic
and **zero** cache GPU backing; no widening. Separate smoke with cache
cap zero exercises normal non-fault API. No selective/packed cache used
by service; those remain independent experiments.

| Named observation | Bytes |
|---|---:|
| two logical attachment targets | 307,200 |
| owner payload reserved peak / configured cap | 311,416 / 319,668 |
| owner metadata backing peak | 2,232 |
| proof temporary scratch peak / inline proof record | 393,216 / 8,104 |
| Float cache named CPU peak | 402,112 |
| Float cache logical old+incoming GPU peak / cap | 917,424 / 1,048,576 |
| Diagnostic CPU scratch peak | 196,608 |
| Diagnostic conservative logical old+incoming GPU peak | 261,792 |
| 512 KiB policy cache backing peak | 0 |
| 512 KiB policy diagnostic CPU / logical GPU peak | 196,608 / 261,792 |

Test-only independent flat reference and capture FBO/textures excluded
from service budgets. All figures individually named requested/logical
scopes, not physical RSS/VRAM, total GPU, CPU time, device memory or
game FPS/power. Route test includes repeated rendering/reference
verification, not comparative performance timing.

## Reproduce

    python3 prepare.py /tmp/new-original-service
    rustc --edition=2024 -O --cfg service_fault /tmp/new-original-service/service_check.rs \
      -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o /tmp/new-original-service/check
    EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 \
      MESA_SHADER_CACHE_DISABLE=true /tmp/new-original-service/check

Non-fault probe (no service_fault, no raw front handles, no synthetic
corrupt/GL error injection APIs):

    rustc --edition=2024 -O /tmp/new-original-service/service_probe.rs \
      -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o /tmp/new-original-service/probe
    EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 /tmp/new-original-service/probe

Both actual local host runs passed. Non-fault probe also full Android
ARM64 API29 cross-linked with NDK r27c, EGL/GLESv3/libc/libm/libdl and four
PT_LOAD 0x4000 align. Cross-link only, no physical Android/ARM runtime or
presentation. Aggregate synthetic evidence only in results/host.json and
host-renderer.txt. No raw frames, official world, user data or proprietary
artifacts included. Separate future JNI lifecycle/UI/device verification
required before any APK release.
