# Additive original 3D Info132 / explicit EGL acceptance route (isolated)

Separate source-only future UI authority study. No production Android files,
Activity, real default-screen rendering, package/version, network, saved
world changes or native build changes. Uses existing original synthetic
3D multi-Y CPU lease and fixed scene renderer; not MC/Java/modpack support.
Native candidate is the reviewed combined original-scene-present-jni-3d
74 existing+scene/present JNI export DSO, including old18 scene and new4
default route. No second engine or duplicated native world/controller.

prepare.py SHA-pins independently reviewed offscreen
original-scene-ui-3d/Scene3DInfo.java and Scene3DRoute.java, copies them to
fresh scratch, applies exact route.patch only to generated route, and adds
new parser/adapter. Frozen original Info112/route paths stay untouched.
No APK or native source application. Future staged UI build must explicitly
choose generated additive route (same class name; never compile both route
classes). Scene3DPresentJniAdapter uses exact native22 method contract and
one **atomic** Info132 call, not independently sampled prefix/extension.

## Exact immutable report and receipt

Scene3DPresentInfo delegates first112 to byte-pinned strict Scene3DInfo,
with exact expected lease. Ext112 schema1; route present/absence and zero
sentinels, exact base generation/checked width and height, bounded positive
runtime EGL config ID, route serial. Named counts satisfy requests =
accepted + refused (saturating counters), accepted ≤ attempted swaps ≤
attempted blits ≤ requests. Historical accepted receipt absent fields zero;
present fields exact accepted sequence, source owner/epoch/revision/complete
front sequence bounds and RGBA copy read+write bytes 8B/pixel; v119 requires
exact current eligible front v108, CPU horizon and fault0. Runtime config and
surface IDs internal, not device identity or exported detail.
A raw report, even v119=1, is **not** independent EGL liveness, a new swap
receipt, display/compositor proof, GPU usage, driver memory or FPS.
No timing or performance improvement claim.

## One existing CPU/GL authority, explicit lifecycle and present command

Staged additive route preserves old exact Open/scene controls, pending
shift/teleport, stage/commit/cancel, private RGBA+D24 copy, faults and
revision proofs. New SurfaceScope is exact immutable trusted adapter
handoff identity + user-chosen width/height 1..512. UI/owner bridge creates
it only after exact available matching selected SurfaceLease; actual
native Attach on current EGL caller thread remains independently checked.
No raw surface/EGL handle in route, no guessed fallback sizing. New
SurfaceScope cannot be selected while old scope/context/unknown result
retained. Explicit procedures:

- selectSurface(w,h) → exact one-use prepareAttach(scope) → actual
  owning EGL thread attachGl(ticket). Native generation last+1 and exact
  unchanged CPU/empty renderer/default metadata. Old/foreign scope rejects.
- revokeSurface(scope) exact matching actual holder generation invalidates
  queued/current UI proof immediately, including during in-flight attach.
  Stale older holder callbacks cannot revoke newer scope. Pause/focus loss
  also clears foreground/queued/front/swap proofs. No commands dispatched
  after last exact authorization; if loss is **after** that linearization,
  already-authorized native call may finish. Coherent actual private state
  settles, but no stale UI success, no rollback assertion.
- Explicit DEFAULT_ACQUIRE under actual EGL current: exact positive serial,
  no old route, initial empty counters/receipt and unchanged Info112. Native
  config/size refusal revokes selected scope. No fallback, automatic retry,
  scaling or different renderer. Explicit new draw verifies v108 exact
  source under current Java visit/context.
- Explicit PRESENT_DEFAULT captures exact lease/generation/front sequence/
  scene revision/default route and expected previous accepted count from
  immutable atomic before state. Uses exact same owning GL thread. Native
  CAS must return success and readback exact requests+1, blits+1,
  swapsAttempted+1, accepted+1, same refused, source and current eligible
  receipt, expected route and stable opaque surface identity. No duplicate
  command or blind retry. A deliberate second presentation of still-current
  same complete source uses a *new* explicit command with advanced counter.
  hasFreshAcceptedSwap() and one-use takeCompletion require current
  exact Java foreground/surface/context/source/receipt. Actual EGL swap
  return means accepted EGL call, not physical display/presentation.
- Missing post-command Info: explicit read-only exact recovery, no new
  command or fresh UI proof. If synchronous result itself was lost,
  only exact unchanged state or exact same-command accepted+1 receipt
  may reconcile authoritative count (never new success token/UI publication,
  require fresh draw before deliberate next presentation). Contradictory
  receipt or unknown mutation remains quarantined. Failure status cannot
  advance accepted count; lower-layer refusal may record request/
  refusal and bounded actual blit/swap attempts with no accepted receipt.
  Actual mismatch/size/config or -13 ambiguity revokes exact scope, no reset/
  retry on uncertain context. Offscreen CPU pending remains private.
- Normal owner cleanup: exact currently owned context calls
  retireDefaultGl(context) to clear metadata route **before** native
  releaseGl(context) (release refuses live route). Missing known retire
  report reconciles read-only; never speculative second retire. Lifecycle
  cleanup allowed during revoked/paused scope, does not commit/cancel CPU
  or swap. Native release is not EGL teardown proof.
- After actual owner successfully tears down old EGLSurface and EGLContext
  (or proves no context was ever made), trusted bridge calls
  surfaceActuallyDestroyed(scope) exactly once. With uncertain native
  context, only after actual loss/destruction call exact
  contextActuallyLost(context) then surfaceActuallyDestroyed after clean
  full EGL teardown. Pure gate cannot prove platform teardown; trusted
  backend must not treat timeout, old handle, mere unbind, missed queue,
  Surface callback or failed destroy as such proof. Gate blocks new surface
  selection even after native renderer release until explicit actual teardown
  proof. Timeout or unresolved state quarantines old owner; no takeover
  or hidden alternate route. No automatic cancel of staged CPU transaction.
  Explicit ticketed CPU cancel/Ready close only after retired scope cleared.

Separate dedicated Android SurfaceView/EGL14 owner loop (other source
assignment) should execute one route closure on actual owner thread, use
immutable selected buffer and actual queried config/dimensions, call
native Present exactly once; **not GLSurfaceView**, which implicitly swaps
again. Backend authoritative for actual EGL lifecycle/SurfaceHolder
retirement barrier, blocking/ANR limits; gate supplies exact model and never
guesses physical retirement. Do not ship until independently reviewed
actual owner integration. SurfaceScope not platform proof, and surfaceDestroyed
must not return normal success while old renderer can still use destroyed
Surface. Future app must show explicit small test buffer, verified refusal
rather than hidden downgrade. No full-screen native resolution claim.

## Actual host verification

HOST_JNI_DIR=/path/to/actual-combined-host-output FULL=1 ./run.sh
(JDK+Mesa surfaceless GLES3; actual compiled combined single DSO and exact
JNI fixture classes; no external tasks). Staged additive route PASS 664
assertions, 92 JNI commands, 266 strict atomic Info132 snapshots, 84
corrupted vector rejects, 21 actual accepted **pbuffer** swaps with
403,200 exact pre-swap RGBA pixels compared against complete private source.
Tests actual unsupported depth/size, foreign read/draw pair, real GL and
EGL failed swap ambiguity, lost accepted result/post-report, missing metadata
retirement readback, separate surface scope stale/revoked and new generation,
already authorized late callback suppression, private-copy and pending scene
preservation, exact before/after counts, no automatic retries. Host pbuffer
swaps never display on phone. Timing/performance/physical memory not measured.

FULL also adapts pinned offscreen typed route regression in temporary scratch
solely to validate staged extended route and exact SurfaceScope teardown,
PASS 1,002 assertions /170 actual commands /380 atomic reports/304 malformed
rejects; and strict parser injected into temporary copy of native original
3D default pbuffer JNI full host test PASS 2,709 checks/6 accepted swaps/
115,200 exact pre-swap RGBA pixels. Frozen source unchanged. No user data,
pixels, private credentials or binaries retained.
