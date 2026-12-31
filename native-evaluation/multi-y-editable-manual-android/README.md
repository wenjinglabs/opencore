# Editable original multi-height SWD2 Android Activity candidate

Isolated source-only candidate using the exact reviewed D224 owner glue,
manual session a3065abb…, mode EDITABLE3D, and combined native100
declaration binding. This directory does not change the released source,
manifest, version, old SWD1/VXL/VXS/NWP/read-only paths, native code, Worker,
or sign/install/deploy anything. No Minecraft code/assets,
external import, Java/modpack, full survival, multiplayer, account, network,
automatic update/telemetry. Root separately verifies the combined actual
100-export ARM native closure and candidate version/signature.

## User flow

OpenCore Launcher tile **原创多高度可编辑世界（独立 SWD2）** uses the
existing WorldSlotGate exact pre-start authorization and rollback, and
the same process StreamingEntryGate distinct EDITABLE3D handoff.
Explicit new/open or resume parked exact process state only. No Activity
Intent/Bundle user data, seed, world ID, credentials or path authority.
An internal singleTop Activity with orientation/screen-size/keyboard
configurations retained avoids ordinary rotation recreations; if Android
recreates/launches without a new exact handoff it shows a blocked return
panel. Launcher can explicitly resume the retained exact CPU lease once
the prior view has actually detached. Other gameplay modes cannot
take over while this shared mode is active/pending/parked.

1. Enter explicit signed seed, center section X/Y/Z, finite local feet
   relative to committed minimum anchor and choose one exact profile.
   The form defaults to a reproducibly verified authored sample
   (-193721, -101/-2/99, 8.2/16.001/12.2), but **never submits by itself**.
   Create only if native store is actually empty; open strictly existing
   Ready SWD2 identity. A custom seed must be supplied again on a
   later explicit open. No alternate spawn/seed, auto-create or fallback.
2. Explicitly choose a 4:3 logical test buffer (160×120, 320×240, 512×384),
   connect EGL using exact callback Surface, then obtain native default
   submission route and perform one refresh. Actual buffer/config must
   match; no implicit downgrade. SurfaceView and reticle are not
   GLSurfaceView; previous strict owned EGL renderer handles actual
   explicit swap. No implicit framework EGL swap from Java.
3. Direction, jump and look buttons are deliberate single controller
   steps (100 ms movement/jump) followed by at most one refresh, rather
   than an automatic gameplay ticker. Seven original materials, native
   getter-confirmed selection; separate user click on remove/place only
   when the exact current private Draw and accepted EGL Present receipt
   authorize one edit. Editing consumes that receipt even on miss.
   A click may request one re-render of the changed/current state, never
   repeated editing. The reticle is a silent Android view indicator,
   not a raycast result or proof of physical presentation.
4. Signed ±X/Y/Z shift or explicit target center and feet. Dirty or
   blocked state cannot switch window. Native transition stages remain
   explicit: "暂存一步" or one user-authorized at-most-18 stage request,
   no automated commit. Any staged count/ticket/scene-scope mismatch
   or refusal stops; no retry. Commit or cancel independently, including
   explicit retired cancellation. Pending old committed frame may be
   shown but cannot edit.
5. Exit EGL (retain CPU and edits) before explicit Save, Reconcile or
   clean Close. No auto save on pause/exit, no retry, no overwritten old
   world/backup. Unsaved RAM can be lost on process termination and UI
   says so; returning to Launcher alone keeps process CPU. Two separate
   inline modals: dirty/blocked memory discard versus actual clean-close
   obstruction. Modal requires exact current consumed native prepare
   receipt; separate yes/no actions, one-use, focus-loss invalidates.
   Clean obstruction repaired at confirmation retains CPU and needs
   explicit normal Close. Neither confirmation deletes stored file,
   overwrites residue, recovers backup or auto-opens another scene.
   Returning after clean actual CPU close releases exact shared entry;
   while CPU retained/cleanup unknown, another gameplay route denied.

## Strict lifecycle and one-shot receipt flow

Captured main-thread process entry, actual single CPU Thread obtained
from bounded one-worker executor before constructing route, exact shared
strict EglOwnerLoop. No worker replacement or alternate engine when
unverified. Session main executor always asynchronously Handler.post
with rejection. Activity foreground focus/resume scope controls explicit
operation admission. Loss of focus/Surface revocation invalidates
one-shot and consent; early async revoke, mandatory actual
SurfaceHolder no-owner-touch destruction barrier in the already-reviewed
adapter. Foreground/lifecycle exceptions cannot skip attempted revoke
and mandatory detach (finally). Actual native context destruction and
whole surface cleanup proofs remain distinct; no timeout success or
new ownership while unknown. Android may ANR if real driver hangs;
we do not fake proof or kill a worker to conceal this.

`EditableScene3DManualIntent` is a pure one-shot sequencer bound to the
exact local foreground scope, native CPU lease/generation/route/ticket.
One deliberate user request can submit at most Draw then Present only
after the coordinator delivers current Draw authorization; no command
from historical metadata alone. "DONE" is terminal sequencing, not
native success. Staging proceeds only when exact staged count increments
one under same pending ticket; at most 18 and never commit. Bounded
metadata poll only checks pending actual Surface/retirement; poll never
starts native frame or stage sequence. UI labels authoritative snapshots
as historical state, not physical display/FPS or crash/performance
claim. A one-shot action's coordinator notice is retained when subsequent
refresh starts, so a refused action isn't silently called successful.

## Exact narrow root integration recipe

```sh
# prepare.py: strictly unchanged prior Android manifest/Launcher; 12
# added Java families, 2 generated shared source replacements.
python3 prepare.py /path/to/exact/preintegration-0.22/android /tmp/edit-source
# integrate.py: additionally inserts explicit Launcher handoff and one
# internal Activity, version remains EXACTLY 0.22 for separate patch:
python3 integrate.py /path/to/exact/preintegration-0.22/android /tmp/edit-candidate
python3 tests/source-gate.py /tmp/edit-candidate/source /path/to/exact/preintegration-0.22/android
python3 tests/integration-gate.py /tmp/edit-candidate /path/to/exact/preintegration-0.22/android
```

Only output outside repo; pinned original read-only/owner/shared gate,
reviewed session/entry and exact native declaration source. Source delta
12 new top-level families, 3 Java replacements total with Launcher,
and only a new internal Activity element. `results/integration-gate.json`
lists exact SHA-256 of 15 Java sources and manifest. Existing
Launcher/WorldSlotGate authorization/rollback pattern reused, old
launch methods untouched; no new permission, filter, Activity export,
manifest application metadata or version change. When composing root's
separate version/native candidate patch, copy only the explicitly
listed Java files from generated Android source and apply
`results/launcher-manifest.patch` (Launcher + manifest insertion) to
matching baseline, rather than copying unrelated previous release
sources or overwriting root's version. Do not duplicate Launcher copy
and patch. This module provides no future release authorization,
production edits or APK. Native 26 declaration names unchanged, single
`System.loadLibrary("voxelpreview")` for combined100.

## Local proof

```sh
ANDROID_JAR=/path/to/sdk35/android.jar \
D8=/path/to/build-tools/d8 \
D224_COMBINED=/path/to/editable3d-capture/combined \
OLD_HOST=/path/to/scene3-present-proof/host-out ./run.sh
```

SDK35 Java8 full integrated scratch source compile (73 Java files),
scratch DEX compile only (no APK/sign/install). Structural static gates
verify 12/3 exact delta, byte-only eighth internal manifest insertion,
actual launcher shared gate and pre-side-effect reservation/rollback,
native26 sole load, explicit UI actions, strict lifecycle/consent gates,
no auto save/open/placement/privacy issues.

23,138 pure strict form and action-intent tests: signed integer/fixed
decimal parser, precise feet bounds, exact scope/gen/lease/default route,
stale receipt refusal, one-shot stop and stage count/no auto commit.
Frozen coordinator a3065abb independently tested 199 fake assertions
and 141 actual owned native/host session assertions. Actual player flow
test drives the same pure one-shot intents through final reviewed
combined native100 host JDK/Mesa pbuffer, including all seven native
material choices, explicit remove and actual amber placement, no
implicit save, explicit save, 18 actual stages and separate signed
vertical commit, stale frame late callback cannot trigger next swap.
Separate launcher-entry host proof uses actual CPU lease and strict EGL
drain + same gates: failed launch rollback, exact dirty lease retained
while returning, old modes denied, explicit same lease resume and save/
close, delayed positive/negative actual open and parked clean outcome
release. It is not an Android Activity launch or physical Surface proof.
Raw fixtures temporary, no real user save or device/network.
