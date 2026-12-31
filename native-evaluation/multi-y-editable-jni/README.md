# SWD2 original editable multi-Y scene, isolated native JNI candidate

This joins the **same frozen original Rust SWD2 multi-Y Durable + shared
Game/WindowSession/BudgetedOwner** with the separately reviewed private
RGBA8/D24 Presenter and explicit default-surface EGL transfer. It is
source-only, not a production Android Activity, APK, UI patch or actual
Minecraft/Java/modpack/survival engine. No old SWD1/VXL/NWP1/slot/readonly
3D files or code changed. No network, external assets, arbitrary native
handle input or automatic save. The combined coexistence proof links the
old exact 74-JNI native artifacts with this new independent crate archive
into one DSO; same implementation source, no separate game algorithm.
Some machine code is duplicated for isolation; combined DSO size is
reported, not a future unified-code optimization or heap/RSS claim.
Future UI must ensure a single foreground gameplay route at a time.

## Provenance and lifecycle

* `prepare.py` verifies the exact full SWD2 source manifest
  `0c424ea26303385d8ade898a74c3746dfb7b576e706ce75e83e0a35fa9b0db21` and
  each listed source, plus exact reviewed EGL presentation dependency.
  Generates the pinned SWD2 CPU/store/owner/controller unchanged, copies
  only exact approved generated Presenter/packed GL/transfer sources, and
  appends a narrow edit-time actual EGL-surface validation helper. Host
  store fault hooks only under host cfg. No prior frozen source mutation.
* Class `io.opencore.voxelpreview.EditableScene3DPreview`, isolated DSO
  `libeditable3d.so`; combined candidate uses one `libvoxelpreview.so`.
  Exactly 26 new JNI symbols (no C/host test symbols exported in ARM).
* One process-local CPU lease (monotonic positive serial), one actual
  SWD2 owner ID and cooperative private directory lock. Explicit
  `Context` app-derived anchored `filesDir` inside JNI; no Java
  user-supplied raw path/FD/handle. Framework-trusted directory, O_NOFOLLOW
  final component, O_DIRECTORY, exact UID/GID/mode guard as SWD2.
  Only fixed new world ID bytes `OpenCore-SWD2-3D`, exact explicit selected
  seed/center (signed X/Y/Z)/finite local feet. Existing SWD2 namespace
  `opencore-swd-private-v2-3d/streaming-world-delta-v2-3d/world.swd2`.
  Create/open never implicit fallback, overwrite/migration, alternate
  seed/spawn or old SWD1 access. Reopen exact Ready authoritative primary
  and existing SWD2 resync proof, not a backup.
* Fixed resident height2/radius1 (18 hot sections), signed section X/Z
  up to ±1,875,000, center interior bounds; section Y −64..63, center
  −64..62. Current local f32 position and exact min anchor global f64.
  Process-only selected material1..7, default1; original air0, unsupported
  remains barrier. SWD2 max16384 entries, 262252B wire. Profile0 normal
  owner cap319668B slots39/jobs2, cache2MiB; profile1 same owner, no
  float cache; profile2 tiny owner cap163960B slots20/jobs1, explicit
  backpressure. Raw owner and renderer logical caps separate; existing
  save/store/readback bounds remain unchanged. No physical GPU memory/
  battery/frame-rate benchmark claim.
* One current actual thread-owned GL Presenter per monotonically increasing
  context generation; exact `eglGetCurrentDisplay/Context` and TLS lease.
  Explicit width,height1..512 test-probe cap, no silent scaling. Exact
  default draw==read, same-size linear RGBA8 no depth/stencil/samples and
  back buffer; default lease must be retired before normal renderer
  release. Actual explicit swap only. **Never call within
  GLSurfaceView.Renderer/onDrawFrame** (framework swaps itself). Use
  separate explicitly owned EGL lifecycle/render thread in a future UI.
  A pbuffer `eglSwapBuffers` success is an accepted EGL call, not proof
  of display or compositor presentation. No Android screen test.
* Constructor/transfer/EGL/cleanup ambiguity latches retirement uncertain;
  no same-context retry/delete or edit. Trusted `ContextLost` only after
  actual context teardown/loss, never from timeout/queue failure/guess;
  refuses still-current local owner. Handle equality alone cannot prove
  a re-created numeric EGL lifetime; future owner must rotate generation
  after actual destruction/recreation, retire route on resize/loss. CPU
  and pending transactions can survive exact GL retirement; no implicit
  takeover. GL uncertainty does not force disk save; user may request
  exact retired generation0 disk operations after actual teardown.

## One accepted frame, at most one edit attempt

A successful draw records actual complete private RGBA8/D24 front plus
exact scene revision, live delta revision, durable operation, selected
material and selection serial. Failed draw, new pose, deliberate selection
(including selecting same ID), new route, actual disk operation, commit,
reset or retirement revokes eligibility. Fresh successful complete draw
is required. Explicit presentation requires exact current eligible front,
exact route and expected prior accepted swap count. At most one actual
transfer request per complete front per route; even actual surface refusal
requires fresh draw. Wrong scalar/CAS preflight does not consume a fresh
source or increment transfer counters.

An edit is allowed only for the exact latest eligible front **and** exact
successful accepted explicit EGL swap receipt, owning context generation,
current live scene/delta/op/selection/material, front sequence, route,
accepted swap sequence and expected previous accepted edit-attempt count.
For actual acquire/present/edit gates, capture thread EGL entry error before
actual getters only after live TLS and exact scalar authorization; latch
only after exact actual owner context is proven. Stale TLS/scalar does not
consume error or mint authority; same-thread foreign actual context is
refused without CPU work (entry EGL error may have been observed/cleared).
At edit time it also revalidates the actual current draw/read EGL surface,
exact queried size/config and exact internal Presenter front token/receipt.
Wrong current surface consumes cached eligibility but not an edit attempt;
restoration requires fresh draw+swap. EGL resize/teardown can still race
external platform event and query; this is not physical-display attestation.
Information reads on a worker cannot prove EGL liveness.

The accepted edit attempt is consumed once before actual shared
ray-only remove/place; miss/owner/budget refusal still consumes the
authority and records exact outcome, no duplicate execution on lost
reply. Stale-routed preflight refusal does not mint a new attempt report.
Actual successful edit is checked against exact owner stamp, expected
live/scene increments, material/current before/after, unchanged durable
operation/saved/prior identity and exact consumed frame; no disk write.
Historical receipt remains explicitly marked as such even as scene moves.
Miss/refusal does not invent coordinates or mutate current pose/world.
Fresh user command after lost result must read exact authoritative attempt
serial/scope/outcome and use a new accepted frame, not retry blindly.

## JNI signatures and status

All exact Java declarations in
`tests/io/opencore/voxelpreview/EditableScene3DPreview.java`. s = CPU lease;
g = actual context generation; r = scene rev; d = live delta rev; o =
durable op; sel = selection serial; m = material ID. Except explicitly
retired generation0 disk/cancel/close, mutating GL-route commands require
exact actual current owner. All statuses are integers; positive IDs on
open/acquire/begin/prep; 0 success, 1 ray miss / stage already complete /
reconcile old. Negative:

|Code|Meaning|
|---:|---|
|-1|invalid input, unsupported action/no-change request|
|-2|stale/no CPU lease|
|-3|busy (active CPU or live default route)|
|-4|wrong/stale actual EGL context generation/thread; close/consent requires retired|
|-5|stale scene/delta/op/selection/edit attempt/front or exact disk scope|
|-6|pending phase blocks input/operation|
|-7|stale route/ticket/staged-count/consent; same front transfer already attempted|
|-8|incomplete staged commit|
|-9|unsafe explicit spawn/pose or barrier|
|-10|capacity or budget refusal|
|-11|actual recoverable GL error|
|-12|renderer fault|
|-13|actual uncertain GL/EGL retirement, known teardown required|
|-14|internal invariant/overflow|
|-15|no current eligible front/accepted edit authority|
|-16|actual EGL surface pair mismatch/retired|
|-17|actual unsupported default config|
|-18|dirty world blocks shift/clean close|
|-19|actual durable publication/recovery blocked|
|-20|incompatible/corrupt/ambiguous storage, no fallback|
|-21|disk/dir unavailable or actual guard failure|
|-22|explicit confirmation canceled/required|
|-23|explicit open on empty store|
|-24|explicit create conflicts with existing store/held store lease|
|-25|clean close rejection repaired: normal close now ready; owner retained|

`nativeEditable3DOpen(ctx,create,seed,x,y,z,fx,fy,fz,profile)` returns
positive lease after actual durable validation/pose. `RendererCreate`,
`DefaultAcquire`, `Draw(s,g,r,d,o,sel)`,
`PresentDefault(s,g,r,d,o,sel,frontSeq,route,expectedCompleted)`,
`Edit(s,g,r,d,o,sel,material,frontSeq,route,acceptedSwap,expectedAttempt,action)`
follow the strict above frame horizon, action1 remove/2 place.

`Control(s,g,r,d,o,kind,dt,strafe,forward,yaw,pitch)` kind0 step,1 look,
2 jump; unused scalar args must zero; finite bounded controls.
`Select(s,g,r,d,o,sel,material)` every valid deliberate selection advances
serial revokes old frame. `BeginShift`/explicit `BeginTeleport` require
exact current r,d,o, clean/unblocked; no automatic move. `Stage(s,g,token,
expectedStaged)` stages exactly one incoming checked MCC1, or DONE when
all staged; stale prior reply cannot cause extra stage. `Commit` exact
token and expected complete staged count; `Cancel` exact token on current
owner or known retired g0. `TeleportCurrent` explicit validated local pose,
no owner/delta mutation. Pending frames may still present old committed
scene but never authorize edit. Movement/look/selection/current-window
teleport while blocked is permitted pose-only local control, not payload
edit or automatic recovery.

`Save(s,g,r,d,o,32-byte priorDigest)` and `Reconcile(s,g,r,d,o)` only actual
owning non-uncertain GL or exact retired g0. Frozen SWD2 exact full-old-byte
CAS + fsync/readback, global dirty blocks shifts/strict close. Reconcile
explicit actual known Ready candidate or old only, no stage delete/promotion
or automatic retry/fallback. Fresh disk command outcome record only when
actual durable op advanced; stale/preflight failure leaves prior report.
Rejected/indeterminate publication keeps owner alive and blocked.
`Reset`, `DefaultRetire`, `Release`, `ContextLost` exact lifecycle.

`Close(s,r,d,o)` requires retired, clean, no pending/block, exact actual
authoritative Ready readback. Failed close restores same owner.

* **Dirty/blocked discard:** `PrepareDiscard(s,r,d,o)` retired g0 and actual
  dirty/blocked Ready CPU, exact owner/epoch/scene/live/op/saved/selection/
  block token. `ConfirmDiscard(s,token,confirmed)` exact one-use trusted
  user decision; false consumes token, true only drops volatile owner/lock.
  No disk writes, deletion, automatic retry/fallback/reopen.
* **Distinct clean-close recovery relinquish:** an exact actual failed
  normal clean `Close` calls frozen Durable.can_close and may record a
  clean disk obstruction (not a trusted path string or synthetic error).
  `PrepareCloseRecovery(s,r,d,o,rejectionSerial)` only retired clean,
  no pending/blocked, exact actual rejection scope and original prior
  digest; a read-only recheck must still return same actual error.
  `ConfirmCloseRecovery(s,token,confirmed)` distinct one-use token; wrong
  API/token/stale rejection/cancel cannot release. A second actual read-only
  can_close check on confirmed action must still return the same typed
  actual DError under exact scope; this is not proof of contents of an
  inaccessible disk file.
  If authoritative disk repaired and normal close succeeds, report -25
  **retain** owner; caller must explicitly request normal close. If changed
  failure, stale receipt rejected, new normal close attempt required.
  If the same typed failure persists under exact scope, explicit consent
  relinquishes clean volatile owner
  and held lock only, no modification/recovery/retry of disk content, no
  implicit reopen. Future UI must bind real foreground user consent and
  known actual EGL teardown, not manufacture confirmation booleans or
  infer success from a prior historical record.

## Atomic Info = long[224], schema2

Exact scene fields inherited by meaning (not old class or ABI):
0 schema2; 1 lease; 2 active GL gen,3 last; 4 owner ID,5 epoch,6 scene rev;
7 phase0/1,8 staged,9 total,10 move ticket; 11..13 center X,Y,Z;
14 radius1,15 height2; 16..18 integer anchor; 19..21 f64 global pose bits,
22..27 f32 local xyz/yaw/pitch/velocity bits; 28..30 pending center;
31 profile; 32..40 owner budget current/peak/limits bytes,slots,jobs;
41..49 owner resident/staged bytes/counts/peak and metadata;
50..52 current width,height,profile;53 fault0 healthy,1 recoverable,2
uncertain;54 historical complete private front exists,55 CPU horizon current,
56 seq,57 owner,58 epoch,59 scene rev,60 mode1 cache/2 diagnostic,
61 sections,62 draws,63 hits,64 rebuilds,65 upload B;66..72 render counters;
73..82 renderer named memory;83..92 CPU counters;93..107 reserved0
(no independent private copy target);108 exact latest eligible drawn front;
109..111 reserved0.

112 default route schema1;113 route exists,114 serial,115..116 checked
size,117 EGL config ID;118 accepted historical EGL swap receipt exists,
119 exact source/CPU horizon eligible (not EGL liveness/display);
120 swap seq,121 internal surface ID,122 source front seq,123 owner,
124 epoch,125 scene rev,126 logical RGBA read+write B;127..131 requests,
blit attempts,swap attempts,accepted completed,refused.

|Slot|Durable/authority extension|
|---:|---|
|132|schema1|
|133–137|live, saved, operation, last verified prior revision, delta entries|
|138–141|dirty, block0/1 store/2 readback/3 ack, candidate flag/rev|
|142–145|exact prior SHA256 bytes as four LE signed long bit patterns|
|146–149|exact candidate digest same representation, zero absent|
|150–153|material, selection serial, edit metadata eligibility0/1, accepted attempt count|
|154–157|last actual accepted attempt exists, serial, action, result|
|158–166|that attempt's exact input scene/live/op/selection/material/gen/front/route/accepted swap|
|167–168|that actual attempt's resulting scene/live|
|169–181|actual changed receipt flag, section x/y/z, local cell, before/after, delta rev, stamp owner/gen/rev/metadata rev/dirty|
|182–190|dirty discard token flag, token, exact scene/live/op/saved/block/epoch/owner|
|191|reserved0|
|192–199|actual durable command report flag,kind1 save/2 reconcile,input scene/live/op,result,after op/saved|
|200–204|successful save changed, wire B, named external ack cap, delta backing, owner budget peak|
|205|explicit signed seed|
|206–207|reserved0|
|208|clean-close recovery schema1|
|209–216|actual historical clean close rejection flag,serial,status,scene/live/op/epoch/owner|
|217–220|rejection scope exact prior SHA256 LE bit patterns|
|221–223|distinct clean recovery consent flag,token,rejection serial|

Absent route/receipt/token/report fields zero; failure/retirement retains
historical record only where defined. v55/v119 are CPU source horizons,
v108/v152 are native cached eligibility metadata, not proof of physical
display or another thread's current actual EGL. Edit JNI independently
checks actual surface before consuming. All source/delta/generation/disk
authority must match exact current result; old or missing JNI result
never becomes a new success via a previous info receipt.

## Reproduction

```sh
RUSTC=/verified/rustc JAVAC=/verified/javac JNI_INCLUDE=/verified/jni ./build-host.sh /tmp/swd2-jni-host
RUSTC=/verified/rustc NDK_LLVM=/verified/ndk/llvm/bin ./build-arm.sh /tmp/swd2-jni-arm
# Optional exact prior reviewed 74-JNI A/host proof + these two archives:
RUSTC=/verified/rustc JAVAC=/verified/javac JNI_INCLUDE=/verified/jni NDK_LLVM=/verified/ndk/llvm/bin \
 ./build-combined.sh /exact/old74-proof /tmp/swd2-jni-arm /tmp/swd2-jni-host /tmp/new-combined
NDK_LLVM=/verified/ndk/llvm/bin python3 verify-elf.py /tmp/swd2-jni-arm /tmp/new-combined /exact/old74-proof
```

All inputs/outputs authored synthetic in Dot's x86_64 environment. Actual
JDK -Xcheck:jni/Mesa EGL pbuffer pixel/disk/failure/subprocess tests,
cross-compiled Android ARM64 API29 DSO with real GLES/EGL/store imports and
16KiB alignment. No physical phone, Android lifecycle/instrumentation,
power-loss exact device guarantee, performance/battery or APK signing
claim. Prior read-only/old slot regressions run against optional same DSO,
not a production patch. Results in `results/`.
