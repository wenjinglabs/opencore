# Opt-in owner-thread diagnostics observer for future original 3D preview

Isolated source study over frozen released0.21 EglOwnerLoop/Scene3DOwnerRoutePort,
exact strict Info132 route and independently reviewed sealed OwnedEglPerfWindow.
No production Activity, 0.22, SWD2, new engine/control, data collection, persistent
settings, automatic measurement, network transport, user/world/coordinates/device
identifiers, physical display/FPS or Android device claims. The earlier standalone
OwnerRoutePerfAdapter consumes a route receipt for a synchronous study; this new seam
**does not use it** because actual owner-loop UI must still take its own one-use receipt.

## Exact owner integration (generated copy only)

Generator verifies exact released0.21 owner-loop/route-port/parser/route/JNI adapter
and perf core source hashes, then makes checked one-occurrence splices in a fresh
isolated directory. No modifications to frozen production classes. The existing
OwnerCommand interface acquires optional internal default no-op hooks. No additional
queued tasks, no new queue, same owner queue capacity (1..16), no extra actual native
call or Info read, same exact native dispatch and result Future. Existing unobserved
command path defaults to no measurement. Observer hook exceptions invalidate only
observer; they cannot fabricate a native success or cause hidden retry. Only the
trusted bounded observer implementation below is intended, not arbitrary/blocking
user callbacks.

Actual owner thread executes these stages:

1. Original actual current EGL/owner prechecks.
2. Optional local before-execute hook captures one exact immutable Command.before and
   monotonic owner wall/CPU start. Recheck existing owner scope after this opt-in hook
   (no additional EGL/native query) so intervening lifecycle stop cannot gain dispatch
   authority from the new hook.
3. Execute original exact typed Scene3DRoute command once, returning raw issued
   Completion in unchanged port Reply. Immediately stop local measurement on owner
   thread from raw exact status/immutable after snapshot, **without** taking/consuming
   route Completion. No measured operation credit yet.
4. Original actual EGL current postcheck + owner stillUsable check + actual retire
   semantics. Construct exact original final CommandResult (including refusal, stale,
   unknown/retire or RESULT). Dedicated same-owner internal observer hook precedes
   Future completion and next actual queued execution. It confirms raw issued
   Completion only on final current owner RESULT/KEEP, same exact raw Reply, immutable
   current snapshot, fresh actual source token, no pending/fault/scope revocation.
   On target success seal immutable JSON at bit-exact final acknowledged snapshot
   before Future completion; otherwise invalid-only. Actual native swap may have
   succeeded before stale postcheck; must not report it as timed success.
5. Existing UI route takes its **one** exact Completion via port.takeForUi; observer
   never consumes it or retries. Future continuation may run arbitrary caller
   (including completed-before-registration UI thread), never the timing/confirmation
   hook. The port now remembers one last actually consumed UI result/command/completion
   identity (bounded one reference group), and manual report publication requires that
   exact consumed receipt plus same current UI visit, owner/context, fresh source and
   immutable frontier. Passing raw Completion before actual UI take is refused.
   It returns one immutable historical JSON String; future UI should offer explicit
   manual copy only with current visit, never send automatically. After a successful
   take, late callbacks cannot rewrite it. No host UI screen/Android integration here.

Exact user-explicit port arm requires UI thread, exact active owner/context,
non-revoked live surface, Ready fresh warm-up accepted swap **already consumed by UI**
and exact current immutable snapshot. No new task to start measurement; first existing
observed command begins sample on owner thread, excludes warm-up and queue wait. One
observer per port until explicitly cleared. Config target accepted swaps1..256,
max operations≤1024 and deadline≤120s delegated to exact preserved core; fixed committed
epoch/generation/route/profile/dimensions, STEP/LOOK/JUMP/DRAW/PRESENT_DEFAULT only.
Unsupported command invalidates measurements but does not veto actual user's route
operation. A separate revoked local scope is never EGL authority or cleanup proof.

Lifecycle integration requires future UI foreground/focus/visit callback explicitly
invoke exact port.revokeDiagnosticsVisit(visit) before its actual surface/owner
revocation/drain. Port actual revoke/retirement also revokes observer. Scope bit changes
**before** acquiring any local bookkeeping lock (no native work under that lock),
so owner cannot publish unconsumed stale metrics while UI clears report references.
Sealed-but-not-published report is suppressed on pause/revoke; if already taken,
immutable history remains. Invalid-only notice requires same explicit current visit;
stale visit receives no result. Owner stop before execution and queue refusal/cancellation
notify observer on caller/owner as applicable without clock or native access. Fake or
real stale owner result never infers context destruction, changes ownership, or retries
submission. Ordinary lifecycle teardown remains existing mandatory proven actual path.

## Reproduce

Generate fresh isolated copies through prepare.py. Actual test uses the exact released
0.21 combined host DSO SHA256
5e535aabcb0ec745b983fab36afa0b956330bcf89093c4ae9f692aa0ed66335a
with its actual fixture classes and verified JNI header. Test-only independent
SurfaceProbe C/Java source from prior lifecycle QA byte-pinned; backend uses actual
queried current EGL draw/read dimensions/config (not nominal callback only), while
native actual renderer/default route separately checks authoritative EGL. Real Mesa
surfaceless pbuffer, Java21 -Xcheck:jni, bounded180s timeout; no Android window.

    bash native-evaluation/original-scene-owner-diagnostics-observer/run-host.sh \
      "$VERIFIED_021_HOST_OUT" "$EXPECTED_HOST_DSO_SHA256" "$NEW_OUT"
    python3 -B native-evaluation/original-scene-owner-diagnostics-observer/analyze.py \
      "$NEW_OUT/report.jsonl"

Actual source/input hashes in results/inputs.sha256; bounded raw report and strict
summary in results/. Analyzer pins and uses existing reviewed exact owned-perf
report validator (privacy, nearest-rank feasible sum, counters and named memory).
Four local analyzer tests include19 hostile type/privacy/counter/timing/reason
mutations, duplicate-key/partial/duplicate rows and body cap.

## Actual test evidence

Two successful windows each profile: 16 successful existing owned operations
(4 step,1 look,1 jump,4 draw,6 accepted explicit actual swaps; 4 distinct source
fronts because 2 deliberate repeats). For each window actual counting native adapter
records **exactly 16 commands and 32 pre/post route Info reads**, no observer
extra Info/native dispatch. Exactly 98 owner clock reads (start2 +16×6 begin/stop/
confirmation); test asserts each clock runs actual owner Java thread, not Future
continuation. A completed-before-registration Future continuation is observed
running on the main/UI test thread. Owner sealed before that callback. UI still
takes every real ordinary completion once; attempting observer publication with raw
unconsumed Completion first fails; same exact consumed UI receipt + visit succeeds
once, wrong/stale visit/duplicate publication refused.

Profile0 actual host monotonic wall and current owner-thread CPU, successful window
25.868665 ms wall /17.124784 ms CPU; not a causal benchmark or physical FPS.
Profile1 deliberately controlled clock over actual JNI owner operations, exact
470ns logical window wall /141ns CPU; each operation10ns/3ns synthetic controlled
measurements, **not performance evidence**. Both actual accepted six swaps, exact
logical color read+write921,600B, same native named owner/resident/caps; p95/p99
nearest-rank for short groups may equal max. No actual device resources/thermal/
power data collected. Existing perf gate separates current named observations from
native lifetime peaks which may predate window, no Java/PSS/physical VRAM claim.

Ten invalid-only windows, no partial timing/count/memory data:

- actual native accepted swap while real postcheck held, surface/visit revoked
  before final scheduler result; no stale UI success;
- queue cap1 occupied by existing test tasks, measured submission refused before
  dispatch, zero native command/Info/clock calls, admitted tasks execute as before;
- actual injected EGL swap error, no accepted new receipt, no false owner cleanup;
- pause before first owner call, zero clocks;
- actual unsupported shift, measurement invalid but user's original native shift
  creates pending state and explicit cancel still succeeds (observer doesn't veto);
- actual native accepted call then synthetic denied scheduler postcheck without prior
  manual scope revocation: final stale owner result invalid, shows dependence on
  final RESULT rather than native success;
- actual sealed result and ordinary UI consumed receipt, pause before manual
  diagnostics publication suppresses unconsumed raw metrics;
- existing admitted queued command canceled before execution by actual owner
  retirement, zero observer clocks/route/native calls;
- deliberately throwing clock invalidates diagnostics only; actual user explicit
  swap succeeds with exact existing 1 native command/2 route Info samples;
- synthetic held pre-execute clock hook, actual owner stop during hold; additional
  owner scope recheck prevents the actual requested Present dispatch, with no UI
  receipt. Allow asynchronous original DEFAULT_RETIRE before the refused future
  callback; after clean retirement, require exactly that one cleanup dispatch and
  unchanged Present count. No extra EGL query or false takeover. Clock hold is
  test-only; trusted
  real adapter clock must be nonblocking/local.

Final actual host Java report: 1,090 checked predicates, 12 explicitly armed windows,
10 invalid-only, 71 existing UI receipts taken and 26 UI accepted swaps across all
cases including warmup. No extra queue or backlog mechanism. Same bounded core
sample arrays and synchronous fixed local aggregation only. No claim of zero
overhead: hook bookkeeping and one final bounded sort occupy the owner thread.
Hold no UI/platform/native callback or network/disk I/O inside the observer; future
production integration needs actual Android owner scheduling/latency/thermal tests.
Do not enable by default or use in physical FPS metrics. Source-only optional
observer independently verifiable; existing signed0.21 and future SWD2/0.22 unaffected.
