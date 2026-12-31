# Independent source-slice QA: streaming saturation and section admission

This tests up to four **separate** candidate revisions against the same exact historical
Starling streaming scheduler (commit `97dd36553a67cbd7af3038603464f7725b9efaa0`).
Do not combine their results. Run on a host with Python 3 and Rust (tested Rust 1.97):

```sh
python3 replay.py /path/to/original/streaming.rs /path/to/saturation.rs \
  /path/to/section-budget.rs /path/to/bounded.rs /path/to/section_mask.rs \
  --rustc rustc > replay.out
cmp expected.txt replay.out
```

The runner SHA-256 checks all five files before compiling. The light candidate
collection/submission loop, mesh candidate collection/submission loop,
`nearest_first`, and the 256-bit `SectionMask` operations are taken verbatim
from the pinned input. The outer update loop, distance/readiness probes, range,
chunk/storage, lights, settings, job-sink and neighbours' snapshot acquisition
are small stand-ins. They can inject a failed acquisition after a positive
readiness decision. No upstream program/dependencies/assets are executed.

A second, original oracle obtains the required result by fully sorting
(dist,x,z), independently scanning bit positions 0–255, and erasing individual
dispatched bits; it does not call `nearest_first` or derive residual masks with
`SectionMask::from`. On every pass it compares the entire ordered submission list
(including section, sequence, priority bias and settings), exact dirty/waiting
contents and all modeled latest-sequence maps. Random fixtures use B-tree
containers for reproducibility; this does not measure the engine's hash-table
costs. Borders, failures, tie order, switched centres, leaving view, saturated
lighting/upload slots, column disappearance, redirtying a key already in flight
and section indices across all four u64s are exercised.

- **Saturation:** with both slots full, an orphan is purged, out-of-view work is
  parked (not dropped), and three eligible dirty columns remain in both versions.
  The original performed four light readiness checks and seven distance calls;
  the CPU candidate performed zero of both in this constructed update. This is
  not a whole-update CPU or frame timing.
- **Dense:** 32 columns with 256 set bits each, one worker, no old jobs/renderer
  backlog, all snapshots available, initial room 32. Original (and unrelated
  saturation candidate) submit 8,192 jobs in the first pass. The budget candidate
  submits 32. With simulated completion after each pass, all 8,192 distinct
  sections are submitted exactly once by pass 256. Job count bounds admission
  for the current pass, not bytes or lifetime queue occupancy.
- **Churn/fairness counterexample:** with room fixed at 1, redirty index 0 in
  the same column on each pass while index 255 is pending. The budget candidate
  admits 25 distinct sequences for one unique key and leaves index 255 dirty
  for 25 passes. Index 255 is admitted once churn ceases. The source uses
  unique-key occupancy here, so stale physical jobs and snapshots may exist
  outside that count. No hard heap bound or general eventual service under
  continuous churn is established. Actual stale worker completion, pixel
  correctness, frame pacing and end-to-end upload latency are untested.
- **Seeded:** 12 deterministic seeds × 96 passes per policy, perturbing readiness,
  missing columns, centre/view, edit sets, outstanding work, admission capacity
  and snapshot faults. Saturation and original ran identical model changes and
  each submitted 746 mesh and 354 light jobs. Budget uses its own paced oracle
  and submitted 688/331 in that finite fixture. Events derived from the changed
  in-flight set can differ across policies; these counts are not a throughput
  comparison. Draining is verified in the separate fixed-arrival test.

These results validate only the extracted CPU code and modeled contracts. Do not
infer Android throughput, real key/memory pressure, actual graphics output,
temperature, FPS, power, or total cache residency.

## Optional independent candidates: whole-column budget and bounded top-k scratch

Add the flags below to the same command (before redirecting stdout), then compare
to `expected-full.txt`:

```sh
--soft /path/to/whole-column.rs --topk /path/to/topk-streaming.rs /path/to/topk-bounded.rs
```

The whole-column soft-budget comparator admits complete columns while room remains.
It checks a bound of zero when room is zero, otherwise room+255 for each modeled
call, not for the entire engine. At room 32, 32 dense columns produced 256 jobs
on the first call and were drained exactly once by call 32. At room 1, one dense
column produces 256 (the bound is tight) and includes section 255 in the first
call. This avoids the hard candidate's within-column starvation but cannot
guarantee fairness to distant columns continuously superseded by nearer work.
1,152 independently checked state transitions, 698 mesh/343 light submissions in
this policy-dependent fixture.

The original/CPU/scratch policies agree with the same specification in each
of 1,152 state transitions as well as the focused tests. The separate top-k
helper test runs 2,304 matrix rows on the exact candidate, checking the entire
sorted tuple/multiplicity versus a simple full sort, across identical keys,
full-tuple tie breaks, ascending/descending/random inputs, multiple compactions,
zero/one/length/oversized/usize::MAX room and reuse of the scratch Vec across
cohorts with a deliberately fresh cutoff. The number of live entries after each
insertion is bounded by the positive compaction threshold (strictly below it
after each call). This is not a bound on allocator capacity or process RSS.
