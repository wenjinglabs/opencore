# Thin typed scene / strict dedicated EGL owner glue (isolated)

Source-only integration of the independently reviewed additive atomic
Info132 route (original-scene-present-ui-3d) and dedicated EglOwnerLoop
(original-scene-android-egl-loop). Exact source hashes pinned by run.sh;
generate staged presentation route in fresh scratch. No frozen-source
modification, no actual Android Activity/manifest/package/version,
no direct JNI, EGL creation/query/swap or secondary CPU/GL owner in glue.
No network, saves, imports, Minecraft Java/modpack, physical display or
phone performance claim.

Scene3DOwnerRoutePort<S> binds exact EglOwnerLoop<S>, current available
SurfaceLease<S>, route SurfaceScope, and one-use prepared AttachTicket,
selected dimensions matching lease. Trusted main bridge constructs only
after actual matching user-selected SurfaceHolder lease. Attach called
only on exact stored owner thread; one attempt; actual route.attachGl
uses existing native type and generation. Known actual reserved-but-unusable
context retains exact token for verified retirement. Missing Info is recovered
only by existing read-only reconcile gates, not another Open/Attach/Draw/
Present/Release. Unknown native generation or contradictory report must
quarantine, not guess no owner.

- Main lifecycle callback BEFORE stop/barrier calls
  port.revokeLease(exactLease); stale other lease cannot revoke current.
  Explicit current-port release may call port.revoke. Exact route scope and
  queued/current UI proofs invalidated; no automatic new lease/resize/attach.
- Owner command uses already prepared exact Command, one existing route
  executeGl per closure, no additional implicit native draw/swap,
  carries exact command-bound Reply and immutable Completion. Only exact
  same current owner result and command identity may pass takeForUi;
  underlying one-use route receipt also required. Exact UI thread captured
  at port creation; foreign thread cannot consume receipt, revoke actual
  lease, discard queued command or consume no-native proof. Arbitrary direct
  closure on foreign thread does not cancel or dispatch. UI must run this
  immediately on main with current Activity/port, inspect status (0 success, positive
  begin/acquire serial, stage1 already-complete, known negative refusal);
  successful Present additionally requires hasFreshAcceptedSwap. Owner RESULT
  by itself is **not** acceptance. Raw negative/uncertain code never success.
  If scheduler refuses before execution, discardResult cancels only exact
  queued route ticket; stale/unknown owner result revokes exact port, no retry.
- After known native exact accepted-count advance but lost result, route can
  read-only recover authoritative state without new fresh UI proof; glue
  returns no success and never retries. Contradictory state asks owner loop
  for uncertain retirement. Native actual default mismatch/size/config or
  ambiguous GL/EGL code retires owner (no hidden new config/fallback).
- Normal retirement on exact owning current EGL thread: revoke scope, retire
  live default metadata route first (reconcile exact known missing result),
  then existing route.releaseGl which also retires private copy target;
  verify active native generation0, same prior last generation, route absent,
  no guessed cleanup. CPU pending transition untouched.
- afterKnownContextDestroyed only from trusted owner after actual backend
  context destruction proof; exact readbacks if needed, call exact route
  contextActuallyLost only if still known active generation. afterCleanEglTeardown
  separate callback only after both native generation clear AND full actual
  EGL context/surface cleanup; exact selected scope cleared once. Never clear
  based on native Release alone. Owner-loop or platform error may quarantine
  even if rendering stopped; no speculative second owner.
- If native attach never happened, main may call finishCleanNoNative only with
  exact retained immutable loop.drainProof(exactLease) object, mode NO_NATIVE,
  verified clean; foreign/stale/unverified/timeout proof rejected. Clean attach
  refusal must explicitly revoke+drain exact lease first. No auto close or
  reattach. Explicit Ready CPU close and exact retired pending cancel remain
  existing route tickets after actual surface scope cleared.

Strict owner mandatory SurfaceHolder drain cannot return while old owner may
touch the Surface, even if thread interrupted. Bounded revokeAndWait used in
tests as **diagnostic only**, never permission for actual lifecycle return/
surface destruction/resource takeover. A hung driver may make strict drain
block indefinitely, real ANR/lifecycle risks not solved by pretending timeout
is cleanup. UI should proactively revoke asynchronously on pause/focus/size
change, marshal future completions to main executor (never block native owner
or call strict drain inside owner/inline continuation), then actual holder
callback strictly drains. No automatic new owner even after late verified
cleanup of sticky-quarantined loop; explicit disposal/selection required.

## Actual host verification

HOST_JNI_DIR=/path/to/actual-combined-host-output ./run.sh

Uses actual pinned combined one DSO JNI classes, JDK -Xcheck:jni, Mesa
surfaceless GLES3. Test Backend uses existing host pbuffer helper on dedicated
owner thread; helper has no separate current getter, so test backend tracks
its actual pbuffer lifetime/thread/exact nominal token rather than claiming
Android EGL14 config verification. Native scene renderer and default transfer
independently validate actual EGL owner/context/surface. Actual Android
Egl14Backend is separately reviewed/compile-tested, not exercised here.

314 actual typed route+owner assertions, 7 real pbuffer creates / 7 real
destroys, 6 actual complete private fronts, 3 captured accepted pbuffer swaps /
57,600 actual exact pre-swap RGBA pixels. Normal actual owner retirement
preserves pending CPU and explicit cancel, stale foreign owner before dispatch,
command identity/one-use receipt, accepted native result after stop hidden,
actual GL ambiguity known loss only after destroy, actual unsupported depth
config refusal/teardown no fallback, exact no-native/foreign drain proofs,
late actual EGL creation revoked before native attach and verified cleanup,
diagnostic timeout sticky quarantine until actual late retirement, mandatory
interrupted drain waits actual owner (restores interrupt only afterwards).
No actual Android window, physical presentation, user report, binary or
fixture pixel data retained. Future internal Activity separate staged source
and independent review before any production changes.
