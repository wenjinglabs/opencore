# Bounded local owned-EGL performance report gate (isolated source)

No production/Android Activity/owner-loop integration, native engine change, telemetry,
network/file upload, device identifiers, account data, Minecraft runtime, or physical FPS.
This experiment only measures verified successful operations of the **new explicit owned
EGL original scene** route. A historical Info132, an old Java callback or a CPU-current
receipt alone never earns a timed sample. A successful actual EGL swap is EGL call acceptance,
not a physical displayed frame, display/vsync timing, GPU utilization or panel refresh.

## Source-only interface and ownership

`OwnedEglPerfWindow` consumes the separately approved strict immutable
`Scene3DPresentInfo` (132 slots, exact independently decoded Info112 prefix), not partly
trusted arrays. One window is bound to the actual captured owner Java thread, one live
lease/owner/generation/default-route/config/dimensions/profile and **fixed committed epoch**.
Ready only, healthy, no optional private-copy target, existing normal profile0/1.
A clean measurement accepts normal STEP/LOOK/JUMP plus DRAW/PRESENT_DEFAULT only.
Pending/shift/teleport/reset/copy/route retirement/replacement are deliberately outside this
stable-window report: caller invalidates instead of silently skipping them. This does not
veto gameplay: a caller may continue actual route operations independently after rejection.

A configurable exact target count of accepted swaps (1..256), maximum successful operations
(≤1024), and monotonic wall deadline (≤120s) provide a finite sample window. No unbounded
background aggregation/polling. One irreversible local `Scope` must be revoked by the
lifecycle owner on pause/focus/surface replacement/destruction, timeout or uncertainty.
It is not a native EGL ownership token or replacement for the route/owner state machine.
An external actual owner must never infer EGL loss from a stale or timed-out performance
window. Native gameplay, context cleanup and actual renderer selection are untouched.

- Begin captures exact current immutable snapshot and same-thread monotonic wall and CPU
  clocks. Subsequent operation before snapshot must bitwise equal previous **confirmed**
  after snapshot; no unobserved commands, counter resets, moved scope or replay.
- `begin(kind,before)` gives one opaque timing ticket. After actual synchronous owner call
  and verified exact command completion, `stop(ticket,status,after,fresh)` captures end stamp
  and independently verifies exact before/after protocol. Status must be successful 0,
  result must be immediate verified fresh, same generation/route/committed epoch.
- DRAW increments exact native attempt+completed+front sequence, correct cache or
  diagnostic count; CPU/owner and default-swap history unchanged. STEP/LOOK/JUMP exact
  revision and typed CPU counters increment, renderer/default history unchanged, no pending
  or owner transition. PRESENT requires an exact already eligible source and immutable base,
  actual accepted sequence+1, requests+1, blit attempts+1, swap attempts+1, unchanged refused,
  exact new source/epoch/revision/owner receipt/current eligibility and logical color traffic.
  Stable native surface identity is required across route receipts.
- **Uncounted stopped outcome** until `confirm(outcome,finalOwnerResult)` on same owner
  thread, explicitly confirming the enclosing actual owner dispatch's final current RESULT.
  Negative/lost/stale-after-execution result, revoked scope, wrong thread, duplicate outcome,
  elapsed/clock regression or deadline exceeded at acknowledgement invalidate all metrics,
  even if native accepted a real EGL swap. No automatic replay/reconciliation as timed success.
  Next operation cannot start until this one is acknowledged. Final acknowledgement is not
  included in that command's timing; subsequent window gap naturally includes it.
- Target-complete is **not sealed**. Any additional tracked command or duplicate final
  stop/ack before sealing invalidates the entire window; no extra operations may be silently
  bypassed. `seal(exactFinalInfo132)` on the same actual owner thread requires exact
  bit-for-bit equality of the last acknowledged snapshot, not just a newer fresh accepted swap.
  Same current scope and fresh final accepted receipt are additionally checked by the adapter.
  This detects even an out-of-adapter newer accepted repeat with the same source/epoch. Owner
  must not bypass the adapter with an unobserved command (a command with no Info mutation
  cannot be detected from snapshots alone). Seal immediately after final actual enclosing
  owner RESULT proof and **before any next command**. Only this one-use immutable historical
  JSON may then be copied for a separate current UI visit publication check. After successful
  seal further duplicate/old calls refuse without retroactively rewriting history.
  Incomplete, invalid, expired, lost/uncertain, stale delivery or partial result emits only the
  fixed reason enum and originally requested bounds (no timing/count/memory/identity fields).

`OwnerRoutePerfAdapter` is an optional source-only sketch over exact frozen typed route:
start after previously verified actual warm-up accepted swap (excluded from measurement);
use already sampled Command.before/Completion.snapshot, call the route's own executeGl
exactly once and consume its one-use takeCompletion exactly once. Returns an Applied receipt
containing that consumed Completion; future caller must not takeCompletion again. It stops
the timer before outer owner delivery check, and outer actual dispatcher must explicitly
confirm the Applied only after its final current-owner RESULT, **not just native status0**.
Stale-after-execution must pass false. Use a dedicated hook in that **same actual owner thread**
after its post-execution check; never presume an arbitrary CompletableFuture inline continuation
runs on that thread (completed-before-registration can run the caller).
Owner seal additionally requires same route owner, exact final acknowledged snapshot and
fresh accepted swap; lifecycle bridge must revoke scope and UI must separately check its
current visit/owner before publication. No new native Info query or second
GL call added by this adapter. This is not yet wired into the actual Android owner loop;
host test performs a synchronous exact postcheck and separately exercises held/stale outer
result rejection. Core convenience `finish` is only for synchronous callers whose final
current owner result is already independently established.

## Measurement and privacy semantics

Wall uses monotonic signed arbitrary origin; negative elapsed/overflow/wrap rejects. CPU
must be supported current owner-thread CPU, nonnegative and monotonic; unsupported/reset
clock invalidates, no invented zero. Host ActualClock uses System.nanoTime and
ThreadMXBean.getCurrentThreadCpuTime (current Java/native work on this thread, not
Mesa background worker CPU or GPU). Separate whole-window elapsed/owner CPU includes
non-command gaps/verification/clock overhead. Successful operation samples measure wall
and owner-thread CPU from before synchronous route execution until exact route completion
and validation; they include its JNI/Info parsing/GL finish or explicit EGL wait, not raw
native-only or screen duration. Clock overhead not subtracted. No assumption of exact
CPU versus wall clock precision equivalence.

Valid JSON contains exact bounded operation counts and nearest-rank P50/P95/P99/max
and sum per group (all, draw, present_default, step, look, jump). Empty group has **only**
`samples:0`, no imaginary percentiles. No raw sample vectors or individual timestamps.
Small counts make P95/P99 often the max, not a statistical population claim. Two longs per
sample plus one byte kind + one reused fixed scratch long array: ≤25,600 requested
array element bytes at max1024 operations, fixed object/reference overhead separate.
Samples store only timing/kind; initial/current and one stop Info reference are transient
private, cleared on failure/report. Export contains no lease/generation/route/config ID,
surface/front/source seq, coordinates, poses, device/model identifiers or user data.
Render profile and explicitly selected buffer width/height are declared workload settings,
not physical display attributes.

Distinct accepted swaps are distinct exact monotonically accepted native CAS receipts
within the sample, not actual distinct displayed frames. Deliberately presenting the same
valid front again with a new accepted receipt increments accepted-swap count but not
distinct-source-front count. First source accepted **within** the window counts as one
even if its sequence existed before warm-up. Draw operations, accepted swaps, distinct
source fronts and logical upload/RGBA traffic reported separately. No FPS computed.

Memory: sampled current max of named ready owner reserved/resident/metadata bytes, active
renderer CPU/logical GPU bytes, and private double attachments across baseline + immediate
successful Info observations. Separate native owner/session and renderer-generation lifetime
peak fields explicitly **may predate this window**; no claim to measure hidden transient
heap, physical GPU, JNI/Java allocations, RSS/PSS, thermal or power. No thermal/resource
observation was made, so omitted entirely, not extrapolated. No network, automatic report
send, persisted user telemetry, or actual phone benchmarking.

## Reproduce and actual evidence

Use the exact combined native host candidate and frozen Info132/route source chain:
`../original-scene-present-jni-3d`, `../original-scene-present-ui-3d`. The script
pins source hashes, requires verified actual DSO digest, generates fresh route source with
its exact pinned patch, compiles host Java21 test with the independent local gate, and runs
actual software Mesa pbuffer JNI under -Xcheck:jni and a 120s process timeout. No new
environment/work task or device needed.

```sh
bash launcher-core/native-evaluation/original-scene-owned-perf-report/run-host.sh \
  "$VERIFIED_CANDIDATE_HOST_OUT" "$EXPECTED_HOST_DSO_SHA256" "$FRESH_OUT"
python3 -B launcher-core/native-evaluation/original-scene-owned-perf-report/analyze.py \
  "$FRESH_OUT/results.jsonl"
```

Actual loaded final host DSO SHA256
`236f010daebccbefce3eefd34cc00559043fa4d45954e3228708eb443a388f8a`.
Other exact input hashes in `results/inputs.sha256`. Successive actual host runs pass; final additionally seals the exact completed frontier
and tests before/after-seal duplicate acknowledgements. Ten bounded result lines include:

- Controlled clock math with **actual** native transition snapshots: 9 operations, 3 exact
  accepted swaps, 2 distinct source fronts, 468ns window wall and 144ns CPU (deliberately
  fictional clock). Independently reconstructed all groups, exact rank/sums.
- **Synthetic**, not actual256-repeat receipt fixture derived from exact strict baseline:
  256 distinct monotonic accepted receipts of one source, zero new draw, exact p99=254ns
  and max256ns in controlled clock; checks configured maximum.
- Two actual host windows, profile0 original cache cap2MiB and profile1 pure diagnostic:
  each 103 successful owned operations (30 step,4 look,3 jump,30 draw,36 accepted swaps),
  30 distinct source fronts (6 deliberate repeat swaps), exact logical color traffic
  5,529,600 B. All route results verified and outer synchronous host RESULT acknowledged.
- Actual paused-after-complete-before-seal, actual accepted native swap with stale
  outer RESULT before acknowledgement, actual newer accepted repeated swap outside the
  measured adapter (fresh but not exact final snapshot), duplicate actual final ack before
  seal, and actual injected EGL failed swap after a prior accepted sample: invalid-only JSON
  and zero partial metrics. Actual known teardown performed for ambiguous EGL fault, not fake
  retirement. Controlled test also verifies that a duplicate after immutable seal cannot
  retroactively change that historical result.
- 35 hostile invalid windows including wrong/stale chain, changed route/generation,
  counter replay/reset, uncertain fault, unsupported clock, signed elapsed wrap, backwards
  wall/CPU, deadline during command or before acknowledgement, operation cap, incomplete,
  unsupported op, overlapping ticket, wrong owner thread, duplicate/wrong-thread outer
  ack before seal, extra command or newer receipt before seal, scope revoked before/during/after
  successful native result, and actual error paths.
  2,332 checked predicates, no -Xcheck:jni warnings/errors.

Strict bounded offline analyzer rejects unknown/private/device fields, extra partial data on
invalid, duplicate keys/type confusion, incomplete output, inconsistent group sample counts/
sums/rank ordering, exact feasible sum interval from monotonic nearest-rank anchors (equal
rank must have equal value), all-group max unequal to subgroup max, requested and named memory
caps, invalid traffic or acceptance counts. Generates aggregate summary. Eight independent
analyzer tests include35 hostile field/privacy/type/count/clock/cap mutations, impossible
rank/sum and group-max cases/boundaries, duplicate/partial rows and size bound check. This analyzer
can independently reconstruct exact controlled-clock fixtures; cannot attest actual sample
timestamps or independently recompute actual percentiles from aggregate-only reports.

## Observed actual host local windows (not comparative/presentation claims)

Same 160×120 authored scene and equal operation counts. Final actual profile0 window wall
168.538 ms and owner-thread CPU54.318 ms; profile1 wall311.002 ms / owner CPU169.043 ms.
Draw wall p95/p99 9.569/11.364 ms profile0 vs27.126/27.582 ms profile1; accepted present
wall p95/p99 5.616/14.678 ms vs6.145/9.571 ms. This is one short nonexclusive sequential
host sample per policy with JNI/measurement work, not an isolated speed comparison.
No physical FPS, phone power, GPU utilization or policy/default recommendation.

Named current ready owner147,456 reserved/resident and1,440 metadata; private attachments
307,200 logical bytes. Native lifetime owner reserve163,960 may be earlier bootstrap,
proof scratch393,216+inline8,104. Cache profile has observed current renderer CPU402,112
and logical GPU917,424; diagnostic profile CPU196,608, with small current logical upload
backing and separately named higher diagnostic lifetime old+incoming GPU. Actual values
in report, no device memory inference. None of the added measurement objects are included
in native named memory estimates.

**Decision:** isolated local verified report adapter and schema only, pending actual owned
Android loop integration/review and real device testing. No production defaults, UI or
network telemetry modified.
