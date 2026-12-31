# Data-only original streaming benchmark replay (isolated)

**No executable update, APK change, deployed endpoint, Android SAF integration,
or phone result.** Future launcher may let the user manually choose a local
JSON scenario through Android Storage Access Framework. Scenario data can be
changed/replaced without reinstalling the *future compatible* app. Actual
Java/JNI/Rust or renderer changes still require a new signed APK. Current
0.17 cannot import these plans. This prototype does not execute user code,
Java/JAR/mod/script, commands, arbitrary paths, URLs, identifiers, seed,
network, remote hot update, or save/import an existing world. The same
original read-only streaming native route would be used after integration.

## Manifest contract

Strict ASCII JSON subset, bytes 1..16,384, top object fields exact and order
independent; no BOM/non-ASCII, escaped strings, duplicate/unknown keys,
comments, trailing data, numbers coerced from strings, booleans/null,
fractions/exponents/leading zeros, negative zero, or arbitrary nesting.
The bounded parser supports depth top object → steps array → step object →
fixed scalar; checks integer range and rejects all unknown actions/fields.
Input is copied once within cap, then SHA-256 over exact validated bytes
for provenance (formatting changes digest). Future SAF adapter must read
bounded bytes by capped stream off main thread without reading a file path,
declared size alone, filename identity, or entire uncontrolled stream.
Cancel/disallowed read → no plan. No automatic installation/execution when
file selected; user explicitly reviews parsed steps and presses Start.

Top-level exact keys:
- schema_version: 1
- app_version: exact installed package version (e.g. "0.17.0"); native adapter
  supplies trusted actual app version, not a value learned from file
- native_variant: exactly "streaming_section_cache_gles3" for this contract;
  actual compiled native capability verified separately from file
- native_contract: 1 (current checked native status vector ABI)
- steps: 1..128 entries, each exact fields below

All ticks integer 1..500 per step. Fixed simulation dt=20 ms (0.02 s) per
native frame call, total 1..6000 ticks (planned simulation time ≤120 s),
≤32 explicit native move commands. No automatic FPS/pacing target/quality
change. Tick is a deterministic logical input step, **not** a promised 50 FPS,
clock rate, physical presentation or elapsed wall time. The actual run
uses the current user-selected callback request cadence and a separate
monotonic hard 120 s wall cap; e.g. a long 6000-tick plan can fail the
deadline at a 30-callback target. No drop/catch-up/replay skipping to claim
completion. Initial session bootstrap/warmup separate from timed run;
future adapter also caps setup/IO lifetime and gives cancel.

| Action | Exact additional fields (besides action,ticks) | Semantics |
|---|---|---|
| idle | none | zero strafe/forward/yaw/pitch |
| walk | strafe_percent, forward_percent | integers -100..100, vector magnitude ≤100, not zero; divide by 100f |
| look | yaw_millirad, pitch_millirad | integers -50..50 per tick, not both zero; divide by 1000f |
| shift | dx,dz,expect | cardinal one section (-1/0/1, Manhattan1), expect "moved" or "refused"; exact KeepPose command once then idle ticks |
| teleport | center_x,center_z,expect | signed absolute section center ±1,874,999, exact explicit native Teleport once then idle ticks |

Dynamic shift target outside allowed bounds fails the run before dispatch.
"moved" requires actual native OK=0 and exact next window revision +1 /
requested target; KeepPose exact global pose/angles, Teleport actual checked
native known-air pose, exact fixed native spawn globally at (targetX*16+8.5, widened f32 1.01, targetZ*16+8.5) and same angles. "refused" requires actual native
MOVE_REFUSED=-5 with exact unchanged previous window, pose, cumulative draw
count and frame validity. BAD_INPUT/NO_CHANGE/other status never masquerades
as expected refusal. Native independently verifies all controls, actual
context/TLS owner, target/world/pose, shape barriers and limits. No jump,
placement, removal, editing, crafting, imported assets or save writes.
This uses the current read-only route (action mask 0).

Example data in examples/short-original-replay.json is a proposed future
compatible manifest, NOT an executable update or verified physical phone run.

## Replay route / lifecycle

A future runner opens one fresh separate original native CPU session only
after confirmed no other interactive/benchmark owner. Fixed native-generated
seed2027, initial center(-1,-1), radius1, layer0 (never supplied by plan).
Explicitly verify native initial status (revision1, zero draws, generation0,
exact canonical spawn at signed center (global x/z -7.5, y widened f32 1.01), exact yaw0 and pitch-0.24f), initialize actual GLES context then exactly one successful
zero-dt/zero-input warmup draw (same exact pose/window, generation positive,
native cumulative draw count1). Only then Start timed plan. Native setup must
independently guarantee fixed seed/source, sole owner and correct capability;
the existing info vector cannot reveal seed and Java gate does not invent
proof. No taking over user-controlled session. If live scope is lost, no
resume/restart in same plan or claim output complete; a new explicit run
requires exact native release/known-retired abandon/close then fresh session.

BenchmarkRunner is a pure model, compiled with the **actual existing
StreamingNativeContract** exact bounded 35-value Info decoder. No JNI calls
by the runner itself. Each future GL callback dispatch:
1. Unique immutable actual scope identity bound session, generation, valid
   viewport and current callback target. Any focus loss (including false→true
   on same generation), pause, resize, renderer/variant/callback-target
   change/context loss, UI cancellation irreversibly invalidates this run.
   Main lifecycle hook cannot retain same identity through change.
2. Reserve one primitive monotonically increasing token with exact current
   phase (MOVE, FRAME, VERIFY) and fixed immutable Step. No per-frame command
   object allocation, no backlog. For MOVE get actual fresh native Info
   (same verified prior window/pose/frame count, not stale UI sample).
   Read all parameters before authorization; immediately authorize exact token
   on owning GL thread/current scope/monotonic clock before actual native side
   effect. False authorization never reaches JNI. After authorized, read-only
   native work may still finish while focus/scope lost; result must not
   publish, no rollback promise, let exact owner teardown settle.
3. Every frame native status must be 0, counted once. Fixed 20ms dt, only the
   action's fixed strafe/forward or look parameters; post-move ticks idle.
   Avoid native Info query each frame. At each completed step request actual
   fresh validated native Info, exact context/window and cumulative draw count
   1 warmup + all completed ticks. Invalid/stale/partial/missing draw proof
   kills run. At moves, exact fresh before and after proof and expected status
   above. Adapter must serialize GL execution, exclusive native owner and
   status query; do not fabricate Info or receipt from Java intent.
4. Per-step wall spans previous step verification end (or Start) through
   actual final step verify end, including callback/scheduling and required
   proof work. Sum frame dispatch wall intervals from immediate native-frame
   authorization through returned actual status; move dispatch wall interval
   includes move + post-move native Info confirmation (pre-move proof in step
   wall); verify dispatch wall from authorization through Info result. These
   are named monotonic wall boundaries, not thread CPU time, GPU execution/
   presentation/FPS, or power. No warmup timing claim.

Monotonic positive duration required for each dispatched call; backwards/
negative GL sample or duration0 invalid. All timing arithmetics bounded by
hard 120 s wall independently of planned ticks. Deadline at dispatch start,
completion and explicit main watchdog; native call already in flight cannot
be forcibly rolled back and may return later but run invalid/no more
dispatch. Older cross-thread watchdog timestamp sampled before newer GL
lock acquisition is ignored (not a clock corruption). Actual device
watchdog must use trusted monotonic clock and terminate visible run once cap
reached. PASS only after all exact phases/status/actual proof and all
planned steps/ticks verified; no partial timings exposed on invalid.

## Manual local terminal report

Distinct schema1 kind "streaming_plan_replay", scope
"original_generated_read_only_fixed_tick". No automatic report/upload,
clipboard or filesystem changes in this prototype. Future explicit local
export only. No user/device/account/session/generation IDs, filenames/paths,
URLs, raw coordinates/orientation, user labels, native handles or raw source
data. Plan SHA-256 correlates only selected exact manifest bytes. Actual
runtime must equal declared target for PASS.

Common fields: schema_version, kind, app_version, native_variant,
native_contract (declared plan targets; PASS requires exact trusted runtime match), scope, plan_sha256, tick_ms, planned_ticks, planned_steps,
planned_window_calls, callback_target_hz (only if actual scope started),
observed_ok_frame_calls (native return codes, not necessarily independently
verified on invalid), verified_steps, report_valid, status (pass/invalid),
reason (bounded enum). PASS additionally clock=monotonic_wall_ns,
elapsed_wall_ns, steps.

Each valid step has index, action, ticks, expected_move (none/moved/refused),
native_frame_calls, native_move_calls, native_move_status only if requested,
step_wall_ns, frame_dispatch_wall_ns, move_dispatch_wall_ns (0 if none),
verify_dispatch_wall_ns and actual last_verified_draw (known/deferred/
unsupported, draw calls, rebuilt/hits/upload/cache entries, logical resident
section payload/cached GPU payload/scratch backing bytes). It is point
evidence at verified step, not average/peak device PSS/physical GPU or game FPS.
Invalid terminal deliberately omits elapsed_wall_ns, clock and entire steps
list, even for previously completed valid steps; only bounded reason/progress
counts remain, no misleading partial performance comparison.

## Tests and remaining device/native integration

Run ./run-tests.sh. **117,402** Java assertions and independent Python exact
terminal JSON parse pass. 20,000 hostile randomized bytes, directed strict
schema/bounds/executable field rejection, 6000-tick cap, 400 reproducible
random fixtures, deterministic command traces under different simulated
wall delay, actual existing Info parser, exact expected move refusal oracle
and state/pose/revision/status mismatches, current-scope/receipt/clocks/
deadline/cancellation/stale proof tests, 200 two-thread authorize/cancel
races. This pure suite uses fake native controller/status fixtures and simulated time; not a native/device performance result. Actual optional canonical host JNI replay is separately recorded below; existing 0.17 native renderer tests are independent.

Before production: integrate explicit manual SAF review + actual trusted
runtime capability, fresh exclusive native session, no input during replay,
exact scope/dispatch adapter to existing read-only native route and owner
teardown, actual native oracle/repeated deterministic same-scene host JNI/
rendered checks, watchdog on true GL thread blocking, manual local export,
immutable report schema/triage separation, Android ARM64 package and device
lifecycle/performance verification. Keep existing 0.17 gameplay/streaming
snapshot/sustained reports unchanged. No production source touched here.

## Actual canonical 0.17 host replay (separate source-only verification)

Optional run (with known combined native build and exact Java host stub
classes, never an executable source from the imported plan):
```sh
HOST_JNI_DIR=/path/to/combined/host-out ./run-host-replay.sh
```

Actual combined single libvoxelpreview.so and test-only libhostegl.so, real
JDK -Xcheck:jni / Mesa software GLES3 pbuffer. **719 actual assertions**;
66 native frame calls (including separate zero-dt warmups and foreign-context
rejection), 8 actual native window calls. Two new original CPU sessions
replayed one 7-step plan: actual idle/walk/look, KeepPose east accepted then
second east refused, explicit far signed teleport, idle. Exact equality of
all 33 nonhandle fields in each of seven real 35-value native status vectors
(excluding only session handle and context generation), and exact actual
pbuffer pixel digests per step:
6399504653565385499, 1417574780700256083, 764389476880229059,
2583960558311086534, 2583960558311086534, 2101436851133338012,
2101436851133338012. Actual separate native owner acquisition/release/
close verified; cancellation before authorize makes no native draw, after
authorize may complete actual frame but invalid report, actual foreign EGL
context fails status, and unexpected move refusal invalidates even prior
verified-step metrics. This confirms same-host deterministic replay protocol
and status oracle, not physical phone FPS/IO/memory/power or a JNI/Android
feature already installed. Timing reports are not retained or used for
performance comparisons in this host harness.
