# Sustained foreground timing and manual resource feedback (isolated prototype)

**Not integrated or shipped.** Production Android 0.12/0.13 source, existing
128-sample local timing window and legacy triage schemas are untouched. This is
an independent, Android-free design, implementation and host performance gate
for a future explicitly started 30–120 second playable-world measurement.
No receiver, network, device API, automatic pacing/quality change, or document
provider is part of the prototype. It does not measure presentation FPS,
physical device power or true peak memory.

## Timing semantics

- Start only by explicit user choice (30, 60 or 120 seconds). One GL-thread-owned
  model; allocate its fixed buffers on first user start, not gaming hot path
  before opt-in. Explicit Stop before 30 seconds produces an unusable record;
  Stop in [30 s, chosen target) is distinct `user_stopped` valid duration if
  all evidence gates pass. At target the model completes automatically at
  the cap, never changes game settings. A stopped result is not a completed
  target; compare like reason and duration. New Start creates a fresh run.
- Scope fixes original/typed storage **kind**, exact renderer path, surface
  dimensions, callback request target and the current process-local scope
  epoch. Scope must be the actual validated active scene, not intended mode.
  Any slot/world change (even another typed slot), context/size/pacing/renderer
  change, focus loss, pause/resume, failed frame or interruption invalidates
  rather than resets/merges a measurement. Nonmonotone clock, invalid sampled
  input, fixed counter limit or fewer than eight retained wall/interval samples
  also invalidates. Invalid results have no timing/resource distributions.
- Reuse the existing `FrameTiming` stride (every four successful eligible
  callbacks), existing actual callback start clock and sampled wall/CPU
  readings. The existing measured work includes input and `nativeFrame`, not
  later diagnostics, EGL swap, screen presentation or collector overhead.
  Interval is between **consecutive successful, eligible callback starts**,
  not a four-callback duration. Need an in-window predecessor: first sampled
  callback without predecessor is explicitly omitted. Missing/zero CPU timer
  is unavailable, never zero. CPU count may differ from wall, but wall and
  interval counts must agree. Sparse stride sampling can miss stalls and may
  alias periodic workload; it is not every frame or presentation FPS.
- Capped interval is `[start, end)` in the same unrestarted epoch. The actual
  duration is `elapsed_ns`, 30–120 seconds for valid reports. A sampled callback
  crossing the end is omitted (counted, not clipped), since it is not wholly
  inside the window. `first_callback_start_offset_ns` and
  `end_from_last_callback_start_ns` show leading/trailing unobserved time;
  `max_observed_start_gap_ns` tracks exact maximum among **all retained
  successful callback starts**, not just samples. `completion_evidence_lateness_ns`
  is how far after the capped end the available clock observation first
  confirms completion (later callback start, sampled work crossing, or explicit
  GL-thread Stop); for an unsampled callback it is not callback completion time.
  It and tail gap prevent a late/omitted final sample from silently implying good
  P99. No callbacks after cap enter histograms; scope invalidation takes priority
  over late target completion. The model cannot declare completion without an
  observed clock at/after target. An interrupted run never becomes valid merely
  because host wall time later exceeded the target.
- Nonterminal callback collection uses primitive arithmetic and no allocation,
  no timer calls, no locks or resource sampling. Fixed 592 integer counters
  per metric ×3×4 B = **7,104 logical payload bytes** (array/object headers extra).
  Values in 1 ns…120 s, with 1 million sample and 4 million callback caps.
  A log2 octave `[2^e,2^(e+1))` has 16 sub-bins; for index `e*16+s`,
  exact inclusive integer low/high are
  `base+ceil(base*s/16)` / `base+ceil(base*(s+1)/16)-1`, high clipped to 120 s.
  Never clamp out-of-range samples. Empty tiny bins are not recorded. Median,
  P95 and P99 use exact nearest-rank **bin selection** (rank ceil(count*p/100));
  each returned lower/upper pair encloses the true sampled quantile; bracket
  width <6.25% of its lower bound (or exact at small integer values). Do not
  present the upper or midpoint as an exact quantile. Exact observed min/max
  and count are retained, including for low-count CPU; percentiles need ≥8
  samples. One terminal result/metric snapshot only; no all-run sample array.

## Optional resource observations

`ResourceWindow` is independent of the callback collector: user chooses explicit
opt-in, worker at most once each 10 seconds, at most 12 requests in 120 seconds,
no backlog and one outstanding worker even across runs. The eventual Android
worker should read `PowerManager.getCurrentThermalStatus` and `Debug.getPss`
(process PSS KiB) separately, only if explicitly opted in. Check run identity
and lifecycle before starting. Use actual completion evidence timestamp after
reading; unavailable/invalid readings omitted. Keep at most twelve timestamped
scalar observations (336 logical buffer bytes), not raw records beyond the run.
Close with the final timing run identity and **capped actual end**; measurements
and requests racing a valid early Stop at or after end are excluded. A late
prior-generation worker cannot contribute to a new run or clear its request.
Optional summary counts attempted in-window requests, available thermal/PSS
samples, maximum *observed* thermal status and process PSS. Not actual peak,
not power/energy, not GPU memory, not continuous sampling, no inference of
thermal throttling between observations. The encoder refuses resource summaries
from another run/end. No device identifiers, paths, raw times or report IDs.

## Proposed manual JSON v1

Separate kind `voxel_sustained_callback_session`, `report_schema_version=1`;
`app_version` is the package version matching the bounded numeric form (else
`unknown`). Fields `report_valid`, `reason` (lowercase enum), `target_seconds`,
`elapsed_ns` (null on invalid clock before start), `sample_stride=4`,
`histogram` (subdivisions_per_octave=16, max_value_ns=120000000000,
logical_counter_bytes=7104, min_samples_for_percentiles=8), `scope`
(world_storage, renderer_path, surface_width_px, surface_height_px,
callback_request_target_hz). Valid `timing` contains successful_callbacks,
boundary_samples_omitted, no_previous_sample_omitted, first_callback_start_offset_ns,
last_callback_start_offset_ns, end_from_last_callback_start_ns,
max_observed_start_gap_ns, completion_evidence_lateness_ns, and objects
callback_work_wall/gl_thread_cpu/callback_start_interval. Each metric has
count,min_ns,max_ns,p50_low_ns,p50_high_ns,p95_low_ns,p95_high_ns,p99_low_ns,
p99_high_ns; null unavailable values. Invalid `timing=null`, reason distinguishes
too_short, focus_lost, scope_changed, interrupted, frame_failed, invalid_clock,
invalid_sample, insufficient_samples, limit. Valid reason target_reached or
user_stopped. `resource_observations` null unless valid matched opt-in summary;
otherwise worker_period_ns,requested_count,thermal_count,max_observed_thermal_status,
pss_count,max_observed_process_pss_kib. Encoder caps entire ASCII JSON at 8 KiB,
no device model, unique ID, raw user text, absolute clock timestamp, credentials,
raw game data, save name or selected slot number. Scope dimensions can still
be identifying in combination; user decides where to manually share.
No changes to existing diagnostics JSON, backend or aggregate tool until
explicit schema audit/approval.

## Required Android integration gate (future task)

- Actual playable UI: Start and Stop, clear requested/observed duration,
  uninterrupted status and approximate percentile range. Optional sparse
  resource checkbox default OFF. Do not start automatically or alter callback
  target/renderer/quality. One session and one worker, no unbounded queue.
- Queue explicit start on current GL thread, verify focus/resume, valid surface,
  native active slot and real renderer/target. Couple scope epoch to existing
  `timingEpoch`/all render lifecycle boundaries. After every successful callback
  in the same epoch invoke the model with existing `now` start, existing sampled
  flag and measured wall/CPU only when sampled. Recheck the *current* epoch after
  work; no clock/syscall/allocation introduced per nonterminal callback. On frame
  failure, focus loss, pause, renderer/slot/size/context/target change or game
  exit invalidate using exact run identity so stale lifecycle/worker callbacks
  cannot affect a later session. If GL never runs again, discard rather than
  export valid. No saving/reloading or path switch mid-run without invalidation.
- If explicitly opted in, sparse worker only on one separate executor, no main
  or GL thread PSS/thermal call, no interference with exit-marker/documents or
  stale worker result. Bind to `SustainedTiming.runIdentity`, close at
  `Result.endNs`. Preserve no opt-in/no requests by default.
- Publish immutable terminal result and optional matched resource summary to
  UI (progress ≤1 Hz), manual JSON export via user-selected SAF destination
  only; chosen provider may sync. No automatic upload, sharing or settings.
  Device lifecycle/pacing/presentation and actual ARM overhead must be tested
  separately. Existing 0.12 saves, typed worlds and measurement UI remain intact
  until integration passes independent review and package gate.

## Tests and host overhead

`./run-tests.sh`: **2,632,943** assertions/observations: all nonempty bin
boundaries, first 200,000 integers, 256 randomized distributions versus actual
sorting, valid/invalid timing lifecycle and scope, omitted sample/tail/late
evidence, limits, optional worker request/timestamp/identity/race gate.
`python3 report_contract.py`: actual Java encoder valid record with missing CPU,
resource counts, malformed version filtering, invalid reason/no metrics and
cross-run resource exclusion.

`./run-overhead.sh` reproduces synthetic x86_64 JDK21.0.13.1 paired loop of
**existing FrameTiming** vs identical inputs plus sustained model. 12 warmups
per arm; 24 alternating AB/BA pairs; each arm/pair 32 simulated 120 s sessions ×
28,800 callback starts at 240 Hz = 921,600 callbacks. Existing sampled work
values are deterministic synthetic, not actual render/timer/device reads. Both
arms use existing FrameTiming snapshot; B adds histogram start/terminal result.
Raw `overhead-host.csv` is the final-source run. Median A/B thread CPU
7.084 / 11.796 ns per callback, paired median delta **+4.583 ns per callback**
(range +3.211…16.600), wall paired +4.581 ns. JDK allocated-byte difference
0.01278 B/callback amortized ≈368 bytes per simulated run (terminal result/run
identity, not per-frame allocations); baseline 0.04083 B/callback (existing
snapshot) vs candidate 0.05361 B/callback. This is host Java/JIT loop only,
includes reset/final summary, no real GL/Android/physical ARM, no memory PSS,
thermal/power or display FPS claim. Allocation payload numbers exclude array
headers and model objects, and JIT escape-analysis may differ on ART.
