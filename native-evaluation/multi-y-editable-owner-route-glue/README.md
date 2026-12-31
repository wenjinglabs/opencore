# Isolated editable multi-Y D224 owner-route glue

This joins the reviewed source-only SWD2 D224 typed route to the **same**
strict existing EglOwnerLoop, one exact CPU worker and the corrected
combined old74+new26 host JNI artifact. No duplicate EGL implementation,
JNI declarations, independent engine, native edits, production Android
source/manifest, Activity, APK, network, report uploading, or automatic
save/open/retry/fallback. Existing released 0.21 and separate 0.22
read-only experiment remain unchanged. Original generated SWD2 test world
only, not Minecraft Java/modpacks/survival or physical presentation proof.

## Exact frozen generated seams

`prepare.py` verifies SHA-256 of frozen D224 route/Info, strict owner loop,
old regression tests, existing display ref and exact native declarations;
generates three files only in explicit empty scratch outside the repo.
No frozen prior source is edited. `results/generated.sha256` pins output.

- Existing EglOwnerLoop gains a **package-private** worker identity
  accessor under its existing monitor only for its exact available,
  attachable, non-revoked same-loop lease, while no run/quarantine/shutdown.
  It returns the already-existing private Thread for **identity comparison
  only**, not scheduling, interruption/join, current EGL, native
  authority, cleanup or lifecycle proof. Foreign/stale/active leases
  refuse. No new worker, scheduler, or public thread API.
- D224 route adds exact UI/owner-only no-native queued cancellation,
  owner-driven scope revocation, known-status read-only dispatch access,
  exact unused-scope proof seam, and splits actual **context destruction**
  from verified **whole context/surface/owner cleanup**. Only after actual
  context destruction may trusted owner call native ContextLost; the
  old Java scope stays reserved until verified complete cleanup. If
  context destruction proved but surface cleanup uncertain, native
  generation can be cleared but **no new owner, retired disk command,
  CPU close or discard** is allowed. No timeout/queue/refusal supplies
  cleanup proof. Existing standalone full-teardown API remains compatible.
  Existing parser, action/receipt acceptance predicates, disk and modal
  authority unchanged; no new native method/symbol.

## Future Activity calling contract (not implemented)

- One process-held shared launcher mode entry and one D224 route for the
  entire live CPU lease, including Activity recreation. Main UI creates
  the route with the exact existing dedicated CPU worker Thread and
  constructs `EditableScene3DExecution` with trusted fixed native calls,
  `EditableScene3DCpuPort` and `EditableScene3DOwnerPort` as needed.
  For Android use the application's trusted Context, never a user file
  path/FD. `EditableScene3DJniCalls` maps existing typed commands to the
  exact reviewed 26 JNI methods and independent Info read, no new native
  declarations. Future package must use the approved one-DSO
  libvoxelpreview binding; this source-only module does not alter it.
- Explicit selected surface (same-size 1..512) from existing
  SurfaceHolderEglBridge and strict owned EGL14 loop; no GLSurfaceView
  implicit swap. Create port with exact lease via `prepare`, then
  `start` once on captured main/UI thread. It binds worker identity,
  creates exact D224 surface/attach proposal, and invokes existing
  `loop.attach` exactly once. Use asynchronously posted **main**
  continuation of returned future, never inline callback on owner
  thread or wait on the owner. `takeAttachForUi` accepts only the exact
  stored outer AttachOutcome object/current OwnerToken and one-use route
  Completion; no late or recovered-readback-only success.
- Main prepares exact typed route Command. For GL operations,
  `port.submit(command)` wraps the existing loop's one owner command;
  one exact outer future at a time. For retired CPU commands (open,
  save/reconcile/cancel/close/consent), submit exact command to the
  existing dedicated CPU worker calling `cpuPort.execute`. Never invoke
  native adapter directly from UI. Owner dispatch rechecks exact route
  authorization before the one native mutation and separate Info read.
  Wrong threads/foreign tokens never authorize. `takeForUi` consumes
  exact outer result and route Completion once, only current main
  visit/scope and actual owner token. A completed future alone is not
  native success; check explicit native status. No fake edit/swap claim:
  exact successful delivered Draw→Present→Edit authorization, no
  pending/blocked or historical source. Never manually complete/cancel
  outer futures to claim absence of native work. If delivery is stale,
  use exact `discardResult`, not a new command replay. Main can cancel
  only an exact unsubmitted proposal via `cancelUnsubmitted` or CPU
  port's `cancelQueued`; started native effects cannot be canceled.
- Authoritative known status but missing/malformed Info can perform
  **one** read-only precise serialized reconciliation through existing
  route known dispatch, not a native command retry. No recovered late UI
  Completion, no fresh Draw/Present/Edit authority. Known attach
  recovered without fresh completion is reserved unusable and retired,
  not published as attached. An unknown command status or unresolved
  authority quarantines the route; no guessed native close, ContextLost,
  dirty discard or replacement engine. Keep lease/exclusion. User must
  later explicitly decide what to do; no forced process exit.
- Holder/pause/replacement must synchronously revoke the exact previous
  port/lease with `revokeLease` before existing loop stop. Even an
  unused/pre-start lease must remain retained until exact
  `revokeAndDrain(lease)` proof; do not directly replace available lease
  (would safely strand unused route). Strict SurfaceHolder callback
  **must** drain actual owner; timeout cannot return while native owner
  may still use old Surface. Asynchronous normal explicit retire first
  revokes exact scope, then existing loop release/drain. Owner-driven GL
  fault revokes only own scope internally. `releaseWhileCurrent`
  explicitly retires current native default route then verified native
  release. If real known context destruction needed, existing backend
  calls `afterKnownContextDestroyed` only after actual unbind/context
  destroy proof; this sends exact native ContextLost only for verified
  live generation and no unresolved command. `afterCleanEglTeardown`
  only after full verified EGL cleanup and native generation clear.
  If no native reservation ever attached, only exact same revoked
  lease's recorded clean NO_NATIVE `drainProof` can clear scope via
  `finishCleanNoNative` once (not TIMEOUT/stale foreign proof). Partial
  or unknown cleanup retains scope, no new owner nor disk close.
- Preserve explicit user-selected open/create seed/center/profile,
  validated window stages, explicit exact durable CAS save/reconcile,
  dirty and blocked discard versus separate clean-close obstruction
  consent. A repaired obstruction's -25 retains lease and needs explicit
  normal close. No automatic save, discard, stage/cancel, recovery,
  second world or old-slot mutation at lifecycle boundaries.

Trusted adapters and their callers must honor these constraints; the
source-only proof is not real Android SurfaceHolder lifecycle or
compositor/display attestation. Manual operation-driven immutable
snapshots are not continuous-frame-performance evidence.

## Reproducible isolated validation

```sh
D224_COMBINED=/path/to/editable3d-capture/combined \
OLD_HOST=/path/to/scene3-present-proof/host-out \
ANDROID_JAR=/path/to/sdk/android.jar ./run.sh
```

The exact final reviewed combined host library
e5841ddde8a2c022c22e593a54b0719dc5ecca60d80497411d83154b13551cfe
and existing compiled host JNI classes/context/older test helpers are
pinned; old reviewed source regressions pinned too. No credentials,
real user saved games, remote resources or networks. Android SDK35
source-only Java8 glue compile succeeds (no Activity, DEX, APK or run).
Previous D224 parser30,365, typed fake326, strict owner fake5,389,
actual route898/115 commands/10 draws/9 accepted pbuffer swaps/4 stamped
edits all freshly passed against generated compatible sources.

New dedicated isolated glue: 131 fake native/driver/worker checks
(pre-start/clean no-native, exact outer attach/command future and
thread identity, wrong/stale/off-main no receipt, known attach readback
not success, uncertain status after simulated effect quarantines native
owner, partial cleanup retains scope, stale foreground no edit).
Actual combined JDK -Xcheck:jni/Mesa host: 636 checks,66 exact native
calls,7/7 actual pbuffer creates/destroys,6 complete private draws,
6 accepted explicit pbuffer swaps,3 stamped edits. Held actual edit
result demonstrates strict drain and no stale receipt, dirty CPU
survives with no autosave; exact retired save known readback not UI
success; explicit same-process reopen/existing create or wrong-seed
refusal; actual entry fault and known context destruction; distinct
dirty discard and clean obstruction repair modal. Same process old
SWD1 actual amber edit/save held parked, old read-only RGBA+D24 frame
exact on resume, its CPU/old exact file bytes/VXL material unchanged
across repeated new glue open/close. Directed partial-cleanup **proof
withholding** is synthetic despite actual host EGL destruction; not a
claim of device/driver partial failure. Actual headless pbuffer EGL
acceptance is not physical presentation or phone performance. No
production source/Activity integrated.
