# Explicit local diagnostics in the read-only interactive scene (source-only)

Generated experiment over the current exact read-only interactive Activity,
Scene3DManualSession, ticker and reviewed opt-in owner diagnostics observer. All
base pins checked; only fresh generated Java changed. No production APK/0.22,
SWD2/editable Activity, simulation/rendering, JNI API, automatic diagnostics,
telemetry, network, account/device identifier, files, permission or persistence.
This is not Minecraft/mod compatibility or a physical FPS benchmark.

## User flow and authority

1. User explicitly opens the original read-only sample, connects verified EGL,
   and starts ordinary 30/60 pacing mode. No measurement is armed automatically.
2. The UI enables a **try explicitly** “明确采样” button while playing when no
   diagnostic is active. A click is accepted only on the exact same current
   interactive token, foreground/visit/focus/port/owner, idle route and latest
   actual UI-consumed successful warm-up `PRESENT_DEFAULT`, same authoritative
   immutable snapshot and current accepted source. Click during busy work may
   refuse; it never queues pending intent or silently retries. The existing
   ticker status listener often runs during busy phases; disabling the button
   solely on this sampled status would make a valid click impossible. Exact
   authority is rechecked at the actual click, not inferred from Button state.
3. Only one measurement or sealed history held at a time; explicitly request a new one after
   clearing and a new accepted warm-up. Fixed target6 accepted swaps,128 native
   operations and10s maximum. A separate UI monotonic 10s deadline begins at
   arm, validated before the exact final take and on existing status refresh;
   owner-thread operation clocks are separately `SystemClock.elapsedRealtimeNanos`
   and `Debug.threadCpuTimeNanos`, under the already reviewed observer. No new
   timer, thread, queue, auto-start, frames, native command or Info read.
   Existing ticker triggers normal game controls/draw/present only. Same-visual
   suppression is unchanged: if there are fewer than6 accepted swaps, timeout
   yields no report. Deadline or clock regression, owner rejection, fault or
   failed/stale exact receipt revokes the observer immediately and discards
   local report, no partial metrics. Synchronous observer bookkeeping bounded;
   a hung native/platform/main call is not interruptible or evidence of release.
4. Existing `Scene3DManualSession.commandInner` receives its original RESULT and
   `port.takeForUi` consumes its one exact route Completion. Immediately there,
   before `done.accept` can dispatch next command, the session takes the
   owner-sealed report from the observer using this exact already-taken result,
   command/snapshot and current run/visit/scope. Never double-take or derive a
   receipt from a later Native Info. The owner observer was already sealed at
   actual EGL owner postcheck, not on arbitrary Future continuation.
5. The one completed immutable JSON stays in RAM only while the same run and
   exact owner/visit/focus remain current; it is explicitly historical, not a
   current frame or live rate. Ordinary further successful commands do not
   append/restart metrics. User must click “查看历史诊断” to expose inline text and
   then “主动复制” to copy that exact shown String to system clipboard, with fresh
   same-run check. No dialog/focus-change to bypass lifecycle, no Android share
   intent, no automatic copy/upload/save. The system clipboard itself is outside
   app-owned lifetime after explicit user copy (we do not clear or claim control
   of other apps/OS clipboard handling). Reports contain no pose/coordinate,
   route/session identity, raw device ID, path, feedback or user data.
6. Abort/clear, stop, pause/focus loss, old Surface revocation, actual native
   retirement, owner fault, detach or new interactive run erase active and any
   unconsumed/previewed history and immediately close stale copy authority.
   A later actual EGL fault also erases already-sealed history. Late command
   callbacks cannot restore it. Actual owner retirement unchanged; no inferred
   teardown or alternative renderer. Existing UI `onRevoking`, `updateFocus`,
   `onDestroy`, explicit retire and stop all use the original stop sequence;
   the isolated session also independently gates token scope and exact result.

## Reproduction and limits

`run-host.sh ANDROID_JAR VERIFIED_HOST_OUT EXACT_DSO_SHA NEW_OUT` checks exact
base hashes and reviewed observer, builds Java8-compatible SDK source, checks
static lifecycle/receipt/copy wiring, and runs actual host JNI/Pbuffer test with
controlled main/ticker/owner clocks. The exact released 0.21 host DSO is
`5e535aabcb0ec745b983fab36afa0b956330bcf89093c4ae9f692aa0ed66335a`.
Actual native generated original world, real Mesa software EGL pbuffer, no
Android window/display/device. `-Xcheck:jni`; all stderr empty. Intentional
time/fault inputs are controlled synthetic schedules, not false phone evidence.

- Valid 6 accepted and 6 distinct sources,18 actual commands (6 each step, draw,
  Present) and36 existing Info queries,6 existing ticker posts. Arm itself adds
  none, warmup excluded. Controlled owner wall530ns/CPU159ns across window,
  per-operation10ns/3ns exactly, **not real elapsed performance**. Existing
  logical color read+write921,600B and named memory metrics only. No physical
  memory, mobile power/thermal, screen latency or FPS claims.
- Explicit cancel/re-arm policy, stop/new run/stale visit refusal, arm busy
  refusal, negative/overflow/backwards UI clock, timeout before first owner call
  (no force-render/timer), deadline after actual final requested swap (no UI
  report), lifecycle pause during actual held accepted result + mandatory clean
  old retirement, actual swap fault with active window and after sealed history.
  Seven abort/invalid paths have no pending raw report. No automatic recovery.
- Final 680 actual/controlled host predicates. SDK Java8 compile115 classes,
  static48 checks, offline analyzer3 tests/15 malformed mutations. Ordinary
  unarmed prior manual Activity authority143 host predicates also pass.
  Android SDK compilation and static wiring do not test real Android Handler,
  SurfaceView/touch, clipboard platform behavior or driver lifecycle. No Android
  install/runtime test. Future opt-in release requires actual device testing;
  no coupling to editable preview or production changes.

Captured aggregate files only: synthetic controlled clock host report, strict
validated summary, exact source input SHA list, SDK and static gate summaries,
prior unarmed regression. No raw pixels, user data or device identifiers.
