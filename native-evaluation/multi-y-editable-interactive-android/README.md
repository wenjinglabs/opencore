# Editable multi-Y Android interactive controls — source-only candidate

This isolated addition changes the **existing** 0.23
`EditableScene3DManualActivity` and session, and adds one
`EditableScene3DInteractiveTicker`. No second activity, new JNI/C ABI,
new permissions, additional renderer/worker/engine, automatic connection,
save, creation, fallback or changes to earlier world modes. It reuses the
existing `Scene3DTouchInput`, exact D224 owner route and reviewed deadline
ticker. The signed/source production release and its manifest stay intact.

## Explicit flow

1. Enter the existing shared-gate SWD2 original-world preview, explicitly
   choose the seed/signed center/local feet/profile, create only vacant or
   deliberately open, select a logical RGBA8 buffer, and connect its one
   actual EGL owner as before.
2. Click **开始交互 · 30Hz 仿真**. Start is permitted only on the actual
   healthy, foreground owner with no pending transition, storage block or
   conflicting command. It may acquire the existing native submission
   route once, but never another EGL owner. It enqueues one exact ticker
   ticket; the manual bounded Surface-poll callback is stopped in this
   mode; its bounded retirement-only observation budget is kept dormant until
   the next Stop/fault. No timer dispatch before this user action.
3. Hold the directional pad (distinct touch pointer IDs can combine), drag
   the image to look, or explicitly press **跳**. These controls send
   only movement/look/jump via the bounded reusable pointer adapter;
   tapping/dragging/holding/releasing/canceling the image never edits a
   block. Opposite directions cancel; release and ACTION_CANCEL clear the
   corresponding pointer; stopping/focus loss clears all held pointers.
   Inputs are latest-value with bounded look and a coalesced jump; one
   already-authorized native action may finish after release/Stop.
4. **停止交互** (or the image's Stop overlay) ends interactive authority.
   All older manual actions remain available after verified quiescence.
   While running or waiting on an outstanding result, material selection,
   one-shot movement, explicit editing, shifting, staging, saving and
   inline storage consent are disabled by UI in addition to the same
   coordinator/route authority. Explicit disconnection/return remain
   available. If Stop occurred with a latest exact accepted frame at
   quiescence, one separate user click on the existing remove/place button
   is permitted. If Stop occurred with in-flight work, the late result is
   not edit authority; wait and explicitly refresh a new complete private
   draw and accepted EGL submission before clicking edit.
5. Manual signed-window staging/commit, retired-only save/reconcile/close,
   distinct discard/clean-close obstruction confirmation remain unchanged.
   No automatic save/placement, recovery or re-entry. Process death may
   lose unsaved edits.

The visible numbers count accepted EGL submissions, fixed 1/30-second
simulation steps, missed nominal clock slots and dropped old steps. Under
overload there is at most one fixed step in the next chain; older steps
are discarded, not caught up with large dt, so simulated time may lag
wall time. These numbers are **not physical display FPS**, exact refresh
cadence, device GPU performance, power/temperature or memory. Logical
buffer/resolution/quality remain explicitly selected as before.
Pointer controls are touch-specific; manual discrete buttons remain for
non-touch navigation when stopped. Narrow/landscape real device layout and
multi-touch View dispatch still require a phone test.

## Safety

One UI Handler and exact token/ticket at a time, one original dedicated EGL
owner, one CPU owner, no repeated Start or background job. On pause,
focus loss, Surface revoke, explicit disconnect, owner fault or destroy,
interactive authority and held inputs are stopped first. The existing actual
SurfaceHolder drain still runs under nested finally, without guessed
teardown, timeout takeover or re-created owner. The ticker terminal
listener is suppressed during lifecycle barriers to avoid reentering the
mandatory drain; normal exact UI completion refresh resumes after the
barrier. A blocked driver can still stall the mandatory platform callback;
no false cleanup/physical presentation claim. Native route and exact
receipts remain authoritative and all original private saves/other modes
untouched. No network, automatic upload, external data, executable hot
update, Minecraft compatibility or additional ChatGPT/Codex tasks.

## Reproduction

`prepare.py <exact 0.23 android tree> <empty scratch outside repo>` pins
the original Activity, reviewed Session, ticker generator, actual exact
production dependent native ABI/Info/Route/glue/holder/shared gate and
unchanged TouchInput before generating exactly two replacement Java sources and one
new Java class. It checks every other source and manifest byte unchanged;
`gate.json` records the exact generated hashes. It does not change either
input directory or version. `verify_wiring.py` validates the isolated
source diff, exact start/touch/stop/legacy manual edit and owner barriers.
Separate `rebase-negative.py <base android tree>` mutates disposable copies
of five pinned baseline classes to confirm each fails before Android staging.

With SDK35 and optional exact prior approved D224 combined100 JNI fixture:

```sh
ANDROID_JAR=/path/to/android.jar D8=/path/to/d8 \
D224_COMBINED=/path/to/combined OLD_HOST=/path/to/old-host ./run.sh
```

The runner verifies SDK Java8 compilation, optional scratch DEX, existing
manual and interactive coordinator tests, new pointer adapter synthetic
tests, and actual host -Xcheck:jni software Mesa EGL sequences with the
exact pinned combined native fixture and temporary original private files.
New actual test covers explicit start/stop, held diagonal and drag,
jump/cancellation, actual deliberate edit, unchanged saved bytes,
late already accepted swap and stale timer refusing editing, renewed
explicit fresh draw/submission, actual held native control through strict
lifecycle retirement and separate explicit discard. Re-exercises previous
actual manual player and shared launcher handoff. Tests do not launch an
Android Activity or use real Android MotionEvent, install an APK, modify
user files, or validate a physical Android screen.
