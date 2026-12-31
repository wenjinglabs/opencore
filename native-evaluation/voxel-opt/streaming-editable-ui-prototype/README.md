# Future original editable signed-world UI/ownership contract (isolated)

**Design and pure Java tests only.** No production Android edit, JNI export,
editable streaming gameplay, save file, package, import, network, or new
engine here. The 0.17 preview remains read-only and the existing VXL1 (0),
VXS2 (1–3), and NWP1 (4) worlds remain unchanged. This contract models one
separate future original signed-world identity using the same Rust controller
and renderer. Minecraft/Java/Forge/Fabric imports or executable mods are not
supported by this proposal.

## User-visible route and safety

Proposed launcher entry **原创可编辑区块世界（有界）** only after actual native
store/controller/renderer integration and device validation. Separate from
all five existing save slots; never accepts a slot number, VXL/VXS/NWP path,
or existing world as creation/copy input. Native store status unknown/empty/
ready/recovery required/invalid or incompatible/busy/unavailable. Preserve
actual native detail if available; never label ambiguity empty.

- Explicit creation only for confirmed EMPTY private store with native-issued
  exact original generator/registry/seed/world identity. Native rechecks
  exclusive vacancy; no overwrite, migration, or auto launch. Failure or
  indeterminate create requires actual status refresh. READY primary requires
  explicit **打开** with exact native acknowledged lease. A late successful
  open after lost launcher visit cannot start the Activity but retains actual
  CPU lease for exact cleanup. Unknown owner blocks further open until fresh
  authoritative exact owner query. Same-probe-object refresh still invalidates
  old proposals (checked epoch, not snapshot pointer alone). One-use
  owner-query tokens stop stale delayed no-owner reports from clearing a
  newer ambiguity. No fallback to other game.
- Separate internal nonexported Activity; one persistent UI gate for one
  native CPU lease, never recreate/reset gate generations while lease alive.
  Fixed radius1 (3×3 signed sections), layer0, center ±1,874,999. No infinite
  resident world. Explicit movement/camera and original materials 1–7.
  Remove uses no material argument. Actual native crosshair derives checked
  target key, expected current state and expected delta revision, not Java
  arbitrary coordinates. Native must revalidate loaded original source,
  policy/known state, collision/body/reach, generator base/current value and
  sparse budget. Unknown, unsupported, outside, collision-blocked or
  budget-blocked commands explicitly refuse without revision change, never
  silently convert to air. Unknown/unsupported boundary faces deferred and
  missing cells remain barriers.
- Explicit window KeepPose/Teleport only while **clean**, conservative first
  integration: no evicting dirty deltas. User first saves or explicitly leaves
  without save, then loads checked primary again. No automatic shift, save,
  discard, or edit through an unknown operation. KeepPose exact actual global
  position/angles; Teleport separate explicit native known-air body check.
  Successful window transaction serial +1 independent of delta revision.
  Same-center KeepPose reports no change; explicit same-center Teleport may
  legitimately advance. Edits don't shift window; render doesn't edit.
- Explicit **保存** seals exact native snapshot and freezes edit/window/close/
  walk dispatch. Successful write requires actual primary and native saved
  horizon verified. Save failure retains dirty; CAS conflict disables further
  edits/window shifts/saves and permits only explicit discard-return after
  native operations settled. No optimistic success or blind retry.
- Explicit **返回** only if clean. Dirty prompts **放弃尚未保存的更改并返回？**
  (no disk write or delete). Current session/visit/context/live and persisted
  stamp + consent epoch are exact; stale consent fails after new edit/save
  attempt/focus loss. Use an inline confirmation panel retaining Activity
  focus in this conservative model; an actual focus-changing AlertDialog
  needs a separately authorized modal identity protocol, never bypass this
  gate. Conflict discard must disclose disk primary may have changed and
  future open needs validation. No in-place restore, deletion, reset,
  auto-repair, or backup fallback in first design. To discard to saved scene,
  leave without writing then explicitly reopen. Unknown in-flight save/owner
  cannot be abandoned via guessed result: reconcile first. OS process death
  is not permission to auto-write; dirty volatile changes may be lost.
  New process inspects actual primary or reports recovery/error; no prior
  Java token survives.

## Exact identity, revision, and CAS

Matches isolated native streaming-world-delta/delta.rs: exact seed i32,
generator 32 B, registry 32 B, stable world 16 B (nonzero fingerprints and
world). Immutable hex in Java model represents checked native identity bytes,
not guessed filename/Java object ID/EGL handle. Reopen discovers/validates same
private identity, never remint randomly each launch. Equality includes all
fields (same world ID with different seed/generator/registry is incompatible).
No user path or arbitrary seed from Intent.

Stored SWD1 delta revision starts at 1. Live native mutation is the SAME
delta revision, +1 per accepted non-noop edit. savedMutation == persisted
durable revision; dirty = live != persisted (or conflict/unknown latch).
Returning a block to base still advances logical revision, not guessed clean
even when sparse entries empty. Window/context/frame counters independent.
UI model supports positive signed long revision/operation/session counters;
never clamp native unrepresentable unsigned u64 or wrap on exhaustion.
At live signed max new edits stop, but saving last valid dirty live revision
remains possible.

Sealed SavePlan binds expected exact identity + persisted base revision +
digest of actual validated old canonical bytes; expected live revision/state
and candidate exact identity + revision + digest of actual native sealed
new canonical bytes. Candidate revision is LIVE (persisted1, two edits =>3),
strictly greater than old persisted. Digest is receipt/validation identity,
**never substitute for exact-byte CAS**: native adapter retains expected-old
and candidate bytes and compares exact bytes under private cooperative
exclusive transactional store, preserving backup/recovery evidence, then
verifies primary bytes after commit. Trust neither UI boolean, CRC alone,
file existence, nor commit status/revision alone. Actual native CPU saved
horizon = sealed live revision, same world/session/window/pose before clean.
Consistency proof != authentication/signature. No backup fallback.

Current standalone codec bounds 16,384 sorted unique sparse entries,
SWD1 wire 104+12*n+4 B inclusive CRC (max196,716 B). Native configurable
entry/peak backing bounds may be lower. Actual disk bytes/crash-safe store
adapter separate work, not implemented by Java. Store must distinguish missing
primary with recovery candidates, incompatible/invalid primary, unavailable
and busy. No UI recover/cleanup button until separate durable/device tests.

## Ownership and exact operation settlement

EditableSessionGate accepts explicit checked clean actual CPU lease, not
fabricated world or other slot. One gate for one native lease; context
generation strictly increasing per actual onSurfaceCreated even recycled
EGL handles. Before/after renderer initialization, actual CPU exact stamp
identity, persisted/live rev, window and pose unchanged. Fresh native read
may observe movement since last sample; recreate renderer never reloads/
resets/recenters. Valid size ≤8192×8192 and actual first successful native
frame matching session/gen/live/saved/window required to walk/edit.
Frame counts bounded, successful native draw serial session-cumulative,
strictly monotonic, never presentation FPS. Failed draw may already advance
read-only pose: hide stale proof, fresh actual CPU on reattach. Lost/
mismatched owner stops input; exact tokenized fresh owner query with native
inactive + same CPU required to clear ambiguity. Foreground loss invalidates
first frame, so restore needs a fresh confirmed draw.

One pending operation; authorize exact request/current foreground/context/
fresh native CPU stamp/actual generation BEFORE side effect; nonreused
operation serial. Native independently carries/verifies session, generation,
serial, expected state and exact action; Java token alone never authorizes.
Receipt echoes all three identities even after context retirement. Native
edit is serialized crosshair command, separate from draw/motion, with checked
target expected current value/revision and actual requested edit receipt.
If future JNI combines edit+draw, return independently authoritative edit
receipt even on renderer failure: no GL failure rollback inference.

Foreground loss/resize before dispatch cancels request. After authorized
side effect, settle authoritative CPU even when UI stale, never publish as
visible old context. Lost callback after proven GL stopped => indeterminate.
Reconcile only fresh native no-operation-running, exact receipt plus actual
CPU (save additionally actual validated primary). Exact old or exact
authorized next only: edit live+1, same durable/window/pose and independently
checked exact requested edit; window serial+1, requested center, validated
KeepPose/Teleport and same live/durable; save exact sealed persisted
revision/digest/identity and saved horizon; save old exact unchanged old
primary and CPU still dirty. Unexpected same-world primary with unchanged CPU
= conflict, not success. Any other malformed/foreign/unavailable remains
blocked, no guess/retry/new world. Process death discards volatile receipt;
new explicit load inspects primary rather than replaying operation.

Pause retires exact context; GL release only if old owner still valid,
no active operation. Exact known-stopped generation only may abandon (no
stale GL delete); actual native generation0 + matching actual CPU required.
No new context while old owner/unresolved operation retained. CPU close only
after clean explicit or current dirty-discard confirmation, no uncertainty,
matching actual CPU/session and native inactive. Exact native closed/
no-active ack releases entry, no arbitrary lease clearing. No writes on
close. Clean user can return even before GL creation. This is an arithmetic/
identity model, not proof of actual OEM GL/OS or secure file I/O behavior.

## Diagnostics and host evidence

Future **本地诊断（手动）** explicit fresh native frame proof in current context/
live/persisted/window revision and nondecreasing native completed-draw
serial; no stale/invalid/pending status. LocalDiagnostic only dirty flag,
aggregate successful native draw count, section count and known/deferred/
unsupported counts. No world/session ID, digest, coordinates, content or
device/user IDs, network/automatic clipboard/export, timing/FPS/power
claims. Future native exact sparse entry/backing/logical payload counters
only after separate checked ABI and schema; not PSS/physical GPU. Existing
0.17 streaming snapshot and gameplay sustained/rolling schemas unchanged.

Run ./run-tests.sh. **151,593** host assertions pass: malformed identity/
revision/pose/frame, seed/generator/registry/world mismatches, stale
same-probe/cross-visit/create/open and tokenized uncertain-owner gates,
blocked/noop edit, two edits before candidate save, old/candidate reconcile/
foreign candidate/receipt mismatch, save conflict/dirty stale consent,
explicit signed shift/teleport, context retirement/abandon/lost receipt,
stale pre-save draw proof, failed draw actual moved pose, ownership mismatch,
process-death fresh explicit old/new primary with stale old token rejection,
max signed revision, 400×75=30,000 random operations and 200 authorize/pause
races. Dummy actual-native stamps, not real native data, storage, JNI, GL,
or performance evidence. Independent Rust codec/store tests are separate.
Next production gate: actual crosshair edit/current/base/cap, exact-byte CAS
crash/reopen, context/receipt ownership, signed window dirty barrier, existing
save isolation and Android physical device tests before UI/manifest integration.
