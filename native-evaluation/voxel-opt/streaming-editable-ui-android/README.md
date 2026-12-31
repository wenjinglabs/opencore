# Original editable streaming Android UI (0.19 candidate)

Independently reviewed isolated source + narrow staged recipe, subsequently
applied exactly to production Android Java/manifest with root authorization.
Root controls combined native integration, version bump, signing, package and
publication separately. The released 0.18 APK remains unchanged. No physical
Android ARM64 execution, performance/FPS, Minecraft parity or integration-pack
claim.

## User route and durability

Launcher **原创可编辑区块世界（独立实验）**. One separate app-private original
SWD1 demo identity, old VXL1/VXS2/NWP1 slots and read-only roam/benchmark
unchanged. Explicit signed spawn center X/Z (default−1,−1) then **明确新建独立
世界（仅空）** with confirmation, or **打开已保存的独立编辑世界**. The same
fixed native original seed/identity is chosen in native code; no user path,
file import, MC/Java assets or mod execution. Create does not overwrite,
open does not auto-create. If an existing saved spawn is obstructed, return
and explicitly choose another signed center to reopen the same primary;
no invisible fallback or second world. Native JNI takes actual framework app
Context, not a user path/URI; private storage remains native-owned.

Dedicated nonexported same-engine GLES3 Activity, movement/look/jump, seven
original materials incl amber, explicit crosshair place/remove, signed
neighbor KeepPose and explicit selected-center teleport. Nine loaded sections,
one Y layer; actual native unknown/unsupported remain barriers, not air.
Dirty overlay blocks shifts until explicit save or confirmed discard/reopen.
Native exact ray receipt + expected live revision/op/window before edit,
material and context checks; no Java-computed world edits. Separate
**保存** uses prior digest as native request identity, exact prior bytes CAS and
verified primary readback inside native bridge; UI marks clean only actual
verified saved horizon/receipt. No implicit save on pause/return or failure.

**放弃修改 / 重开主档**: inline explicit one-use confirmation of selected center
and actual state; native checks exact validated primary (only known old or
candidate), resets selected/spawn and window serial, no disk write/fallback.
A normal clean return is explicitly **返回（需已保存）**. Dirty return refused
until explicit save or confirmed discard/reopen; OS process death may lose
volatile unsaved changes, no auto-save promise. Paused or destroyed Activity
keeps same CPU lease in memory; launcher offers manual **继续内存中的编辑会话**
only when exact parked authority confirmed. No automatic restart/load.

Save uncertainty blocks mutations/window shift/save; explicit **核对保存状态**
requests actual native reconciliation old/candidate. Unexpected primary is
not accepted as new save. Clean native close refusal may precisely latch
blocked readback; retains lease so recovery remains available. Only when
native reports unresolved blocked state, user can explicitly prepare a
fresh abandonment token, then explicitly confirm **退出未解决会话**. After exact
retirement, tokenized native abandon discards only volatile lease, never
writes/cleans/deletes/replaces candidate files. Ready exact old/candidate
requires reconciliation instead (no abandon). UI has no disk repair/
backup fallback button, intentionally. Reopen recovery-required remains
refused. Positive lease with missing initial Info can explicitly re-read
same actual requested create/open result, never call open again. Unresolved
command with missing post-result can re-read exact recognized old/after
horizon/receipt, including after proven retired generation; arbitrary
authority change remains blocked.

No reports, clipboard, telemetry upload, network permission or executable
update added. Current center and revision are shown only to user in game UI;
no identity, digest, path, lease/token or raw data exported.

## Actual JNI and lifecycle gates

Exactly 15 frozen native declarations against one existing libvoxelpreview.so
combined engine. EditableNativeContract.strict checked Info64 vector shape,
positive counters, actual session/gen/op/live/saved/verified/window, bounded
delta entry and owner/cache/scratch/logical memory metrics, exact LE 32B prior/
pending digest, finite signed-world pose/angles, actual edit receipt/reserved
zero. Never trusts Java UI for native path/accounting/authorization.

EditableRoute retains authoritative actual CPU/session, exact positive
nonreused GL generation, primitive frame serial plus Java scope epoch.
Fresh first actual status0 draw and proven actual cumulative serial required
after attach/focus/size/action before enabling edit. Idle frames don't
allocate/query per frame in Java route; mandatory initial, ≤1Hz HUD and
fresh immediately before side-effect read. Actual status plus exact current
window/gen/revision/op/material/receipt required. Draw-valid flag alone is
not freshness (native may retain last draw after refused call or save).
Selection/edit/move/save/reconcile/discard invalidate first frame; stale
focus/surface/command tokens cannot authorize later requests. Authorized
in-flight native action may finish stale; update actual CPU only with exact
recognized result, no visible old-epoch success. No draw failure pose
rollback claim. Inline consent binds one-use exact command/target/epoch/
logical state, abandoned on focus loss; native abandonment token itself also
bound exact operation/generation. Strict clean-close failure accepts only
documented exact same CPU with native readback latch; no other unexpected
actual state adoption.

Shared StreamingEntryGate typed ROAM/BENCHMARK/EDITABLE mode blocks wrong
Activity claiming pending handoff, and existing WorldSlotGate exact launcher
launch reservation/rollback. Existing world/roam/benchmark launches remain
blocked while editable lease pending/active/retiring; explicit continue
reuses same token (no duplicate CPU owner). A negative native open returns
no new positive lease; only that attempt gate released, not an assertion of
global native owner/lock absence. Internal nonexported Activity no Intent
path/ID/bytes/seed payload, process-only typed handoff. Native store
cooperative lock and CPU owner independently enforce exclusivity.

Exact GL lifecycle: allowAttach only explicit actual scene start/resume;
pause revokes stale onSurfaceCreated dispatch even if native pre-read in
flight. If context already authorized/created, exact retire generation;
after returned preserve=false GLSurfaceView.onPause call route.pause again
to capture latest actual owner then knownStopped. GL release on actual old
owner; contextLost only trusted actual nonpreserving teardown returned or
actual replacement onSurfaceCreated event, never guessed timeout or failed
queue. Failed GL cleanup cannot succeed by retry; known actual lost context
retirement or exact release before worker CPU close. If view.onPause throws,
teardownPending remains and explicit subsequent actual pause retry possible;
no fake knownStopped. Unknown owner/close keeps shared lease blocked. OEM
onPause/native disk or rendering thread can block; no device ANR or hard
cancellation guarantee claimed. Active user-selected callback pacing read
only, no automatic quality/target change; pause clears keep-screen-on.

## Evidence

Exact reviewed stage Ha77Yadm, then authorized production source application:
full Android Java tree and manifest byte-identical before root version change.
4 new classes EditableNativeContract, EditableRoute, EditableLaunch,
EditableStreamingActivity; narrow existing LauncherActivity, shared
StreamingEntryGate (typed EDITABLE enum only), manifest internal Activity.
Recipe does not touch other Android files, native/triage/signature/version.

- 14 typed shared handoff assertions; actual canonical combined 0.18+editable
  host JDK -Xcheck:jni / Mesa software EGL 66 direct route assertions:
  explicit exclusive create/open, actual ray receipt and dirty shift/close
  block, dirty CPU park/context recreation pixels, exact durable CAS save,
  fresh native session exact saved pixels, explicit chosen alternate discard
  and teleport back retains saved pixel result. Exact native15 signature
  versus frozen JNI stub, nonexported manifest/Context/shared lease/no
  import/network source checks pass.
- Independent native/route gates: 135 actual final transport/fault/consent/
  delayed attach/close recovery cases +74 actual dense parser checks
  (native agent), independent reviewer48 lost-edit/close/abandon and21 actual
  cross-thread deferred attach/actual destroyed EGL retire checks. These
  tests cover genuine native success with deliberately missing after-info,
  actual primary readback refusal and explicit no-write unresolved abandon,
  actual GL generation loss and stale command guards. Separate native
  bridge/store/reopen/cross-process tests owned by native agent.
- Old production source reruns 0.18 plan import/route79+37 actual host EGL,
  roaming143+103 actual JNI/EGL, slots34,201, typed7,137, finite14,207+39
  existing route assertions PASS. Full Android SDK35 Java8 compiler+D8
  min29 final staged DEX395,244 B; actual AAPT2 manifest-only link/badging
  same package version18/0.18.0, six activities, sole LauncherActivity
  launcher exported, zero permissions. No APK/signature created by UI recipe.
- Existing 0.18 report schema/backend/triage and native sources unchanged
  by this Java integration. Exact stage production tests repeated under
  root authorization before version bump. Physical ARM64 Android real touch,
  focus/keyboard/rotation/background, native file lock/recovery, actual
  frame timing and memory still required before broad use.

Run tests/run-stage-tests.sh <explicit-staged-or-production-version18-android>
with optional HOST_JNI_DIR=<reviewed combined editable host DSO/classes>.
prepare-integration.py explicit destination; root authorizes production only.
