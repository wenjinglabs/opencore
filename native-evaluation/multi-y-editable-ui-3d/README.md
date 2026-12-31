# Isolated editable original multi-height SWD2 Java route

This is a **source-only** D224/26-JNI authority, lifecycle and receipt
prototype for the reviewed independent native candidate in
../multi-y-editable-jni. It does not modify the verified signed 0.21 APK,
its Activity/manifest/native source, old VXL/NWP/VXS/SWD1 worlds, released
read-only scenes, report ingress, or add an Android screen. No Minecraft
client/modpack/Java compatibility, import, survival, network, automatic
save/update, telemetry, FPS, GPU-memory, power or physical presentation
claim. The actual host tests use synthetic generated original worlds in
a temporary private folder and actual Mesa software GLES3 pbuffers.

## Immutable strict Info224

`EditableScene3DInfo` independently decodes exact schema2, length224,
lease, signed selected seed, center/layer/radius/height and exact anchor
+ f32/f64 pose. No editable mapping into the older distinct Info112/132
read-only parser. Signed raw digest bits are preserved and copied out as
32 exact little-endian bytes; a missing candidate is zero/sentinel, not a
fake digest. Bounded memory/counts, owner budget profile, status and
reserved slots, dynamic route and historical front/transfer receipts,
accepted-edit attempt input/result/stamp, durable op/readback receipt,
distinct dirty discard and clean-close obstruction tokens are independently
checked. Actual owner epoch can advance on edits and saved-section ACKs
without changing scene revision; historical epoch is therefore **not**
bounded by scene revision. Exact scene revision accounting includes
successful controls, commits, local teleports and accepted changed edits;
owner epoch also accounts for acknowledged dirty sections. Counters never
synthesize missing authorization. An absent historical accepted-attempt
receipt is not evidence that no attempt occurred. Native metadata alone
does not establish actual EGL liveness, physical display, fresh command
success or user confirmation.

## Typed command and receipt boundary

- Exactly one process-held route object for one CPU lease; future
  launcher/controller must reserve the existing shared mode/entry
  gate before constructing/opening it and not reconstruct a route for
  Activity recreation or reuse an old save slot. Explicit open or create
  binds exact selected seed, signed center X/Y/Z, finite local spawn,
  profile, returned lease, initial current state and Ready clean revision.
  On open error, no fallback create/open, second world, alternate spawn
  or path changes; actual create failure can leave store residue.
- Captured UI thread and one dedicated CPU worker Thread. Future trusted
  EGL adapter reserves one exact owner worker Thread, generation, buffer
  width/height and surface scope only after old scope cleanly retired.
  A Command is a proposal, not a native call. Exact Dispatch authorization
  must occur on the proper owner and current visit/identity once, then the
  trusted adapter synchronously performs exactly one specified native JNI
  operation and reads exact Info under serialization. The host test shows
  the exact 26 method argument bindings. No side effect on null token,
  wrong thread, stale callback, unauthorized command or repeated dispatch.
- Focus/pause/resize/holder revocation invalidates foreground proposals,
  delivered fresh draw/edit authorization, and modal consent. Already
  authorized native operations may finish; exact authoritative CPU receipt
  is settled but never delivered as newer UI success. Scope is revoked
  synchronously **before** EGL drain. Only verified actual unbind, context
  and surface destruction/owner stopped, not timeout, failure, guessed
  context, handle reuse or a later callback, authorizes
  `afterActualTeardown` and explicit `ContextLost`. Ordinary retirement
  first retires exact default route, releases the native renderer under
  current EGL and then ends the actual EGL scope. New owner forbidden even
  after native release0 until actual scope retirement proof. Future owner
  must implement strict Android SurfaceHolder no-touch drain, not
  GLSurfaceView auto-swap or a bounded timeout that leaves the old owner
  accessing a destroyed Surface. No EGL implementation in this model.
- Explicit current UI-consumed successful private Draw can authorize one
  Present proposal. Exact accepted EGL swap0 receipt with exact previous
  counter+1, same route, current front/scene and horizon must be delivered
  and consumed by the current foreground visit before a fresh one-use
  Edit proposal can exist; pending or blocked never edits. Fresh Draw
  needed after an attempted/refused/stale Present. Any edit attempt
  consumes that authority, even ray miss/refusal. Actual native edit
  revalidates the current EGL pair; Java checks exact accepted attempt
  serial, action/material, prior scene/live/op/selection/gen/front/route/
  swap, changed result/stamp/within resident window or exact nonchanged
  receipt. Historical eligibility flags don't mint new UI authority.
- Explicit shift/teleport only from clean unblocked Ready; hold exact
  pending target/intent/ticket and stage count, no partial commit;
  same-global rebasing or selected explicit local target and velocity
  proof, native exact signed window checked. Pending current old scene may
  draw/swap but not edit. Retired exact cancel is deliberate, no auto
  cancellation on pause. No new world preview or save migration.
- Explicit save uses the exact prior digest only from checked state;
  accepted actual operation increments exact durable op, receipt ties
  input scene/live/op and authoritative after rev/saved, named wire
  bounds and dirty/block. Explicit reconcile candidate/old only; old
  authoritative still dirty is not successful save. Known actual blocked
  save/reconcile doesn't retry/write/fallback. Exact old/candidate state
  changes remain separately proven. No world edits before fresh accepted
  frame when durable op changed.
- Normal close retired clean unblocked Ready only. Real clean-close disk
  obstruction receipt is separate from dirty/blocked discard. Explicit
  prepare creates a native token, exact current delivered UI modal token
  is one-use and bound to visit/state/thread; separate explicit yes/no
  consumes it. Cancel and stale foreground cannot be replayed. A repaired
  disk during clean recovery returns -25, retains lease and requires
  separate normal close; persistent same exact checked disk obstruction
  permits explicit clean owner-only relinquish. Dirty discard specifically
  relinquishes volatile edits, not confirmed saved data. Neither path
  deletes/rewrites primary or pending residue, recovers backup, auto-opens
  or silently changes world.
- A known synchronous status with missing/malformed/inconsistent Info
  retains exact dispatch/lease, forbids new commands, and allows only the
  same authorized thread's explicit serialized readback of the **known**
  result. No late UI success or fresh draw/swap/edit token minted by that
  readback. Unknown status/poisoned transport permanently quarantines this
  route; keep CPU lease/owner exclusion, do not guess native outcome,
  retry, release dirty state, force-close or start another scene. Actual
  EGL teardown still must occur through the existing owner, but no
  guessed native authority change follows. Future UI should explicitly
  warn that unresolved volatile state may be lost if user chooses to
  terminate the process. Conservative failure branches not exactly
  matched by this prototype stay quarantined rather than fake success.
  Authoritative state is not necessarily a freshly delivered user frame.

The prototype is operation-driven and allocates immutable command/receipt
snapshots; it is not a claim of the continuous-gameplay hot-path's allocation
or timing cost. No automatic networking/report or physical-input UI.

## Reproduce isolated tests

```sh
./run-pure.sh
# Optional previously captured actual authored synthetic native vectors:
D224_TRACE=/path/to/info224.jsonl ./run-pure.sh

# Exact final reviewed combined host DSO and separately existing
# host-only framework Context stub classes; no Android runtime:
D224_COMBINED=/path/to/editable3d-capture/combined \
D224_CONTEXT_CLASSES=/path/to/editable3d-capture/host/classes ./run-host.sh
```

No native implementation is copied into this module. The actual host
runner pins the reviewed combined 100-export host proof library SHA
e5841ddde8a2c022c22e593a54b0719dc5ecca60d80497411d83154b13551cfe,
loads the exact native class declaration and host-only EGL helper already
compiled by the native candidate, and drives a separate CPU worker and
EGL worker with `-Xcheck:jni`. Future build variation must produce a new
explicitly reviewed proof rather than weakening the exact pin.

30,365 pure immutable/hostile parser assertions; 326 fake CPU/GL authority,
thread/foreground/one-use and missing-result checks. Optional 31
pre-existing actual synthetic D224 trace vectors from native team's
reviewed final capture: ctor/loss, accepted front, signed edit/miss, save
epoch, pending/cancel, candidate/old reconcile, actual clean-close
obstruction/repair, dirty/blocked discard, failed reconcile. No telemetry
or user file content in any trace.

898 actual combined JNI/EGL route assertions, 115 exact native commands,
10 complete private draws, 9 accepted explicit pbuffer swaps, 4 stamped
edits; lost successful edit/save post-Info strict readback, signed 18-stage
multi-height window commit, pending present/no edit, actual wrong drawable
Present/Edit refusal, actual pending EGL entry error and known context
destroy/recreate, tiny owner budget refusal, exact old/candidate
reconciliation, clean-close recovery cancel/repair/persistent failure
precedence, dirty discard and blocked pending residue preservation.
All tests on Dot cloud x86_64. Not a phone/Android Activity/surface
test or APK/release claim. Android owned EGL adapter and independent
launcher integration remain future separate reviewed steps.
