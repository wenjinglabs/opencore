# Optional local phone process-boundary panel (source-only Android candidate)

This is a **separate** narrow source candidate, not an included feature of
signed 0.23 or the current 0.24 Core/APK unless independently reviewed and
explicitly integrated. It replaces only the existing read-only
`OriginalScene3DManualActivity` Java source and adds four classes:
the previously approved `PhoneProcessBoundary` and
`AndroidPhoneProcessReader` unmodified, a UI-owned pure
`PhoneProcessBoundaryFlow`, and a dedicated process-single sample worker.
No new activity, permission, renderer, JNI code, source change to editable
or previous worlds, storage/native save, network, Worker route or endpoint.
No actual Android device was measured.

## User flow

1. Use the already-existing original read-only 18-section scene, explicitly
   open, choose the logical resolution and attach/obtain the actual healthy
   EGL owner/default submission route. Stop any interactive run and await
   its pending native completion. Nothing is sampled before user action.
2. Press **开始采样**. Wait for the *start boundary obtained* state. A
   temporary fence during each boundary prevents issuing another manual
   scene command or interactive Start; ordinary mandatory lifecycle
   retirement and explicit Cancel remain available. The sampling job itself
   never calls an engine/native command.
3. Run a chosen deliberate workload via the existing manual or interactive
   UI. For comparable A/B tests keep selected resolution/profile, action
   route, device/environment and workload duration consistent. Do not
   move to another section window or switch mode/owner during the sample.
   Stop the interactive run yourself and wait for pending work to settle.
4. Press **结束采样** within 120 seconds of the initial request. The
   controller conservatively bounds **the whole request through receipt**,
   including queue and boundary costs; the raw report separately measures
   the narrower start-boundary-after to end-boundary-before interval.
   There is no newly scheduled timer, polling, countdown, auto-start/end,
   automatic movement/edit/sampling, background measurement, retry or
   timeout-based owner takeover. If time passes with no click, the next
   End refuses without reading metrics. A stuck OS sample may finish too
   late, in which case the report is invalid rather than a claimed hard
   cancellation.
5. A successful same-scope report is only announced as locally ready. Click
   **明确预览 JSON** to reveal exact immutable approved JSON, then separately
   **复制已预览 JSON** to copy it. Explicit cancel clears both a sample window
   and a prior report; a new explicit start may replace the old report.
   Android/system clipboard services may expose/sync text after explicit
   copy; the application never sends this report, and current legacy Worker
   ingress explicitly rejects its shape.

## Scope and measurement integrity

The anonymous in-memory UI token is exact for one current foreground Visit,
verified native CPU identity, EGL generation/owner/default route, configured
logical width/height/profile and committed signed window. Ordinary pose
and receipt evolution are allowed. Any actual Surface retire/recreate,
focus/visit loss, window transition/reset, native owner fault, unavailable
scope or explicit cancellation invalidates old authority and clears its
pending/previewed report. No game/scene identifiers, coordinates, session ID,
device model/PID, raw timing counters or chosen free text enter the report.
The existing UI may separately display its original scene coordinates.
A queued unclaimed ticket is atomically canceled by the approved probe;
an already-claimed expensive OS call may return, but stale completion
cannot publish once the actual lifecycle loss is observed by the UI. Exact monotonic deadlines, one worker claim, one-use pending
requests, early-vs-acknowledged UI delivery, wrong-thread and executor
failure fences are tested. No failed receipt licenses a retry.

Sampling uses one lazy dedicated daemon worker per process, separate from
main/GL/owner/engine CPU work, one running plus at most one queued job
(including across recreated Activity). Old claimed calls cannot be forcibly
interrupted; a canceled/rejected request may not be reissued automatically.
A detectably terminated worker refuses future dispatch rather than replacing
its identity. A fatal failure racing an already queued or in-flight request
may still leave it waiting for explicit Cancel; no hard timeout/restart
guarantee. On Android, an uncaught fatal worker Error may terminate the
whole app process via the platform handler; survival and recovery are
not guaranteed. The host test of worker-thread death is not evidence of
Android process survival. The worker retains app context and weak UI callbacks only. The existing
Activity refresh may synchronize in-memory scope/receipt and button state,
without reading metrics or adding another handler timer. Main delivery
normally posts one acknowledged one-use receipt; if main runs before that
enqueue is acknowledged, one replacement wakeup is allowed; no loop.

The inspected raw schema is unchanged from the approved
`phone-process-boundary-probe`:

- Process CPU milliseconds: all application threads, not one render/core,
  not percentages, not CPU utilization or energy. User/UI/OS activity
  inside the sample affects comparisons. Monotonic elapsed wall nanoseconds
  separate and serial counter reads are not atomic.
- Start/end PSS, native PSS, private dirty KiB, native heap allocated bytes:
  only two whole-process boundary snapshots, not continuous or peak
  RSS/PSS, not all native memory and not GPU memory. Unknown readings use
  JSON null. Sample CPU/wall costs are separately reported.
- OS thermal status code (0..6 or null), not degrees, energy, actual thermal
  headroom or guarantee of no throttling.
- No claim of physical screen presentation or FPS from EGL receipts; no
  actual phone, Android gesture layout, battery/thermal or game-performance
  evidence from this study.

## Reproducible source/local checks

`prepare.py <exact prior Android source> <empty scratch outside repo>`
pins reviewed original read-only Activity, its 16 owner/scene/ticker/gate
dependencies, and both exact approved probe sources; it preserves every
other source/manifest byte. Any unknown relevant base (e.g. future shared
entry enum changes) must re-audit before composition. The staged source
`gate.json` records hashes; no production apply, version bump, sign, APK
installation or remote push.

```sh
ANDROID_JAR=/path/to/sdk35/android.jar D8=/path/to/d8 ./run.sh
```

The runner verifies exact static wiring/source scope, Java SDK compile,
optional scratch DEX, existing 50 boundary cases, new UI-flow cases
including actual separate Java worker/queue, synthetic real report through
the untouched strict Python parser, and local Worker-schema rejection of
unapproved process-boundary payloads. The Java fixture measures intentionally
synthetic 1 s / 400 process CPU ms; not real performance. Android OS
Framework sampling/Activity/Clipboard behavior requires separate physical
device verification. No external network request or private user data.
