# Manual editable original multi-Y session (isolated main-side adapter)

This source-only coordinator connects the frozen D224 editable original-scene
Route / Execution / CpuPort / EglOwnerLoop / OwnerPort. It does not introduce
another engine, Android Activity, APK, EGL implementation, Java save engine or
user-world operation. It adds one distinct EDITABLE3D entry in the same
launcher exclusion gate. Existing modes remain unchanged; all native work
still uses the existing bounded route and actual owner.

## Integration contract

* Instantiate one process-held session on the UI thread with the exact CPU
  worker thread, frozen JNI NativeCalls, existing EglOwnerLoop, asynchronous
  UI queue, serialized CPU Executor, and parked-entry refresh callback. It
  constructs its own matched Route, Execution and CpuPort: no foreign
  route/worker pairing permitted. The Activity must not keep an alternative
  authority or invoke native commands itself.
* EntryHandoff offers a new or exact parked entry, consumes the actual shared
  gate's distinct mode, and accepts only the exact attached entry. No Intent
  extra, Bundle, screen dismissal, timeout, or Activity destruction grants a
  new native owner. If detached with any held or uncertain state, keep the
  process context and CPU worker. Release the gate and worker only after the
  session's full cleanNoLease check, exact detach/parked-entry release, and
  real owner shutdown. This trusted adapter's Boolean clean proof must come
  from the session, not a UI guess.
* One Visit and one focus epoch authorize explicit proposals. No automatic
  open/create, recovery, draw, present, save, discard, close, retry, alternate
  spawn, renderer or takeover. Foreground loss invalidates fresh render
  receipts and any modal; callers also perform the actual strict
  SurfaceHolder revoke/drain lifecycle and deliver the exact proof. No
  blocking wait inside this coordinator. Stale accepted native results may
  have changed authoritative state; they cannot become success for a new
  Visit. Partial/unknown teardown preserves process exclusion.
* Typed commands only. Explicit open/create with exact Open, exact live
  SurfaceLease attach, acquire, step/look/select, staged begin/commit/cancel,
  draw/present and edit proposals. UI availability is only a hint; native
  and frozen route remain authority. A fresh delivered DRAW must precede
  PRESENT, an actually accepted current EGL submission must precede each
  EDIT attempt. A successful edit may leave RAM dirty. Native acceptance is
  not proof of physical presentation, FPS, power or visual quality.
* SAVE, RECONCILE, ordinary clean CLOSE, discard preparation and separately
  clean obstruction recovery preparation require actual EGL retirement.
  Storage paths and bytes are owned by the frozen native private slot, never
  this adapter. No silent save or discard on focus/exit.
* Discard and clean-recovery confirmation use separate visibly explained
  **inline/non-focus-stealing** UI, with exact opaque Modal from a freshly
  delivered positive prepare receipt. Both explicit yes and explicit no
  consume the exact object once. Focus loss, another Visit, retirement
  mismatch or unknown result cannot reuse it. A system dialog that causes
  focus loss invalidates this authorization; obtain a fresh explicit prepare
  instead. Repair obstruction result -25 keeps CPU ownership and requires a
  separate explicit normal close.
* Main Executor must asynchronously enqueue on the UI thread (for example
  Handler.post, throw if it rejects). Dispatch acknowledgement gates delivery
  so same-thread inline, wrong-thread, rejection-after-enqueue and duplicate
  callbacks do not issue fresh success. A genuine another-thread enqueue
  can race its acknowledgement; the early continuation does no work and the
  sender may issue one replacement wakeup after the original posting
  succeeds. The replacement consumes that same already-acknowledged result
  once, and does not repeat an acknowledgement race. If replacement posting
  throws before delivery, the gate prevents later publication; if correct UI
  delivery already won, the initial accepted result remains valid. This
  never re-executes native work or waits on the UI thread; it retains the
  process/pending authority if delivery cannot be proved. Trusted
  serialized CPU Executor rejection is safe only after exact queued route
  cancellation; if already authorized, keep exclusion and do not publish
  success. Executors are trusted adapters, not a security sandbox.

## Reproduction and evidence

Run `./run.sh` for generated source pins and Java fake tests, optionally
`ANDROID_JAR=/path/to/android.jar` for actual Java 8 Android SDK type checking.
The generator accepts only empty scratch outside the source tree, validates
all exact D224 source/output hashes from the earlier glue generator and
changes only the existing Entry Mode enum. It never modifies approved
baseline source. See results/generated.sha256.

The optional host path uses the exact earlier combined source-only D224
x86_64 JNI library (SHA-256
e5841ddde8a2c022c22e593a54b0719dc5ecca60d80497411d83154b13551cfe)
and earlier pinned host EGL / Java support from the D224 owner-glue study:

```sh
ANDROID_JAR=/path/to/android.jar \
D224_COMBINED=/path/to/combined \
OLD_HOST=/path/to/host-out ./run.sh
```

The run verifies all support class/helper file pins, uses fresh disposable
private folders, actual software Mesa EGL pbuffer and JNI `-Xcheck:jni`, and
deletes its test folders on exit. No network, Android installation, existing
user save, production bundle or physical GPU measurement. Host proves
actual new main-side authority flow over the approved frozen native route,
not final later canonical integration. Counters include only this specific
host run. Fake tests cover entry exclusion/park/resume, explicit yes/no,
stale Focus/Visit, no implicit native work, rejected dispatch/early
callback, incomplete retirement and unresolved state. Actual host includes
dirty edits, exact original saved bytes after discard, explicit reopen,
known save missing-result recovery with no fresh success, actual close
obstruction and -25 repair, stale real draw and stale real edit preserving
dirty RAM. Results/host.txt records passed tests.
