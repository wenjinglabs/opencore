# Offline voxel preview diagnostics triage

Source-only local tool for the original playable voxel-preview Android
app's **manual** JSON exports, not the separate launcher-preview Worker
telemetry or phone-bench protocol. It reads only explicitly selected files
and emits a single aggregate to stdout. Nothing is uploaded, shared,
scheduled, deployed or sent; no network, R2, Worker, credentials,
server, APK or application behavior change.

Supported production schemas:

- `MainActivity.performanceJson`: kind `voxel_gl_callback_diagnostics`,
  report_schema_version1; exact released 0.11.0 shape (source commit
  5500eef: NO world_storage key, fixed legacy paths) and 0.12.0 shape
  (source commit 88aafca, required world_storage field and typed path).
  0.13.0 (d69eaf1) and 0.14.0 preserve the exact 0.12 rolling shape.
  0.15.0 through 0.20.0 use schema version 2 with the same fields and a new exact
  finite_nwp1/finite_baseline storage/renderer pair. Legacy and typed
  pairs retain their semantics; never infer finite from legacy/typed.
  Other future versions rejected until their export contract is audited.
  Literal unknown version is kept separate; either exact known shape
  accepted, missing storage labeled legacy_schema_unversioned rather
  than attributed to a release. No typed path from an implicit missing
  field. Exact unchanged FrameTiming scope, stride4, window128, minimum8
  samples; legacy_vxl1 original/packed path vs typed_vxs2 typed_baseline;
  continuous or request targets30/60. Source-contract test checks current
  real Java fields/constants/pacing and manifest; synthetic fixtures
  explicitly exercise both released shapes. Earlier/different/future
  schemas rejected until intentionally audited.
- `ExitPolicy.Report.json`: kind `previous_foreground_marker_exit`,
  schema_version1; exact matched Android exit reason/evidence enum or
  marker-only unknown class, API-dependent classification constraints.
  **No app_version** in exit export; not assigned to current version,
  device, timing group or prior foreground duration.

## Use

From this folder using Python standard library only:

    python3 -m unittest discover -p 'test_*.py'
    python3 triage.py /private/local/export-1.json /private/local/export-2.json /private/local/export-3.json > /private/local/aggregate.json

Select specific manual files; do not point the tool at a directory,
unrelated logs, or private app internal marker records. Input 1..256
regular UTF-8 JSON files, ≤64 KiB each. On platforms providing O_NOFOLLOW
symlinks rejected; Linux nonblocking open before regular-file check
avoids FIFO hang. Exact nested field keys, duplicate-key rejection,
strict integer vs boolean/float, nonfinite/invalid UTF-8 rejected,
bounded ranges and report consistency. Bounds are triage policy
(max dimensions32768, positive durations≤24h, PSS≤1TiB in KiB,
heap≤1TiB in bytes, API29..200), not claimed platform theoretical limits.
Feedback ≤1000 Java UTF-16 code units and optional device strings≤256
units checked only for shape/size, immediately excluded from the
sanitized record. All-or-nothing: one malformed/unreadable file rejects
entire batch with generic status/exit1, no file path, raw error, echoed
identifier, partial aggregate or raw bad record. No input file changed.
Valid batch exits0; no other file output besides redirection by caller.
No auto-discovery, upload or persistent state. Do not redirect to an
input filename.

## Aggregation semantics

Performance groups require exact app version, world storage, renderer
path, surface pixel dimensions, and callback request target. Thermal
groups separate status0 (none *at manual export*), status1..6 (nonzero
*at manual export*), and null/unknown. No thermal history or claim of
absence/presence of throttling throughout a measured window. No device
make, model, API, feedback, record IDs, timestamps, paths, hashes or
individual records emitted. A null timing_window belongs to a distinct
unscoped bucket (renderer/surface/target unavailable), not attributed
to a measured renderer.

For each metric separately (callback work wall, GL-thread CPU, adjacent
callback start interval), ready iff its own count≥8 and positive
ordered p50/p95/p99 supplied, otherwise all null. Wall and interval
counts must match from the same recorded samples; CPU count≤wall.
CPU may be unavailable and is not treated as zero; no CPU-vs-wall
quantile magnitude restriction because subsets may differ.
**Equal-weight nearest-rank P50 and P95 of the individual exports'
reported P50/P95/P99 values**, independently per report field. This
is a quantile *of report-level summaries*, not pooling raw frame
samples, not measured presentation FPS, and no inference of sample
independence. Valid window unavailable/low-count metrics counted
separately; no fabricated timing or interpolation.

Memory metrics separately summarize one-time manually exported
process PSS (KiB), estimated Java heap used (bytes), native allocated
(bytes), with their respective available count. Never sum them,
never substitute missing values with zero, never claim peak, GPU,
physical unique memory or use as sampled frame memory. PSS and heap
cannot be compared as though disjoint pools.

A group needs ≥3 submitted files to emit even its label; absent group
details are accounted for by only combined suppressed group/report
counts. Individual metric needs ≥3 ready report values or numeric
quantiles are suppressed. This minimizes single-record disclosure
but is not differential privacy or proof of anonymization: repeated
files may represent the same visit or person. No unique IDs available,
so counts are **submitted files**, not unique devices/users/sessions,
and no deduplication or weighting by the 128-frame-window sample count.
Avoid sharing even aggregates to an unintended audience.

Exit output gives fixed category counts and matched Android evidence
vs marker-only counts. Only actual matched java_crash/native_crash
reason labels denote OS-classified crash evidence, ANR distinct;
user-requested/system/user_stopped/low memory/etc separate.
Unknown/uncleared-marker evidence is not proof of crash, and no
record not proof of crash-free use. Counts of submitted previous-exit
exports are not all exits or unique events: **no denominator and no
crash rate**, no join to timing groups or version. Exit reason counts
are allowed even for a single submitted file but include no record.

## Evidence gate for iterative optimization

This is an offline descriptive triage view. Differences in workload,
world content, location, renderer, surface, sampling time, device,
thermal state or repeated exports are confounders. An improved
aggregate alone never auto-enables a fast path, files a report,
changes code, deploys or proves causal improvements. Use the aggregate
to choose a controlled same-device/workload paired test with identical
quality, then rerun correctness and performance gates; device identity
can be managed outside this aggregate explicitly with user consent.

Ten standard-library tests: Java source contract, valid optional
windows/memory/thermal, strict types/version/enum/extra fields and
counter invariants, duplicate/float/NaN/oversize/FIFO/symlink rejection,
equal-weight report quantile proof, suppressed small groups and
unavailable metrics, separate thermal/path/version/target and exit
categories, all-or-nothing path/text nonleak. Inputs in tests are
synthetic and contain fake sensitive strings intentionally checked
absent from output. No actual device reports are bundled or claimed
tested. No server/deployment permission needed for the offline tool.

## Separate sustained-session exports (0.14 candidate)

`sustained_triage.py` accepts only the explicit
`voxel_sustained_callback_session` v1 schema from the reviewed 0.14
foreground test, 0.15 v2 (same fields, explicit finite storage/path
pair), or a literal unknown version with an exact audited schema shape. Use it separately from
rolling callback/exit reports:

    python3 -B sustained_triage.py <explicit-local-sustained-exports...>

The same explicit-file, bounded size/count, duplicate-key, exact-type,
generic-reject and no-network/no-private-text policy applies. Valid runs
have a 30–120 s capped target, fixed scope/stride/histogram, consistent
callback/omission counts, observed offsets, tail gap and completion
lateness; invalid runs cannot include timing/resource observations.
Validate exact integer histogram bin brackets clipped by observed
extrema, nearest-rank ties and max rank, not invented exact quantiles.
Resource cadence/counts/availability are separate. Optional thermal
classification reflects *max actually observed during sparse samples*,
not continuous throttling detection; optional PSS is maximum observed
at sampled times, not true peak, RSS, GPU memory or a real-time metric.

Groups require exact version/storage/path/size/target/duration/reason and
separate thermal observed/nonobserved classification. Invalid and valid
runs never pool timing. Suppress labels and numeric summaries for groups
with fewer than 3 files, and any reported metric with fewer than 3 ready
values. For each reported percentile, compute equal-report-weight P50
and P95 of the lower endpoints and independently of the upper endpoints.
These intervals bound the corresponding order statistic of the reports'
actual quantile values; they are not exact frame quantiles and no raw
samples are pooled. No presented FPS or crash rate, unique user/device
or reliable thermal-history inference.

Test uses the frozen schema1 Java encoder and actual production schema2 Java
Timing/Resource/Report encoder with synthetic successful, interrupted and early-stop sessions, strict
malformed input and privacy tests. Independent Java generator 90 synthetic
records varied phase, early stop, scopes and optional resources; exact
aggregate oracle and 14 hostile cases passed. No actual device export
or upload tested.

### Controlled paired sustained comparison

`compare_sustained.py` accepts five to 32 explicit pairs of distinct local
regular files (opened FD identity checked, no duplicate inode or symlink/
FIFO). All reports must be valid target-completed with identical duration,
and all exact group fields except one deliberately chosen axis must match:
app version (known audited versions only), renderer path, or requested
callback target. Thermal observation classification and resource opt-in
must match too. This cannot establish same phone, route, visual quality,
pair order/randomization or independent repeats; control those manually.
No automatic release or optimization selection.

    python3 -B compare_sustained.py --axis renderer \
      --pair baseline1.json candidate1.json \
      --pair baseline2.json candidate2.json \
      --pair baseline3.json candidate3.json \
      --pair baseline4.json candidate4.json \
      --pair baseline5.json candidate5.json

For each ready P50/P95/P99 report bracket, paired relative change lies
between `candidate_low / baseline_high - 1` and
`candidate_high / baseline_low - 1`. Compute exact rational medians
of the lower and upper endpoints separately, outward-rounded to
**millipercent** (1000 = 1 percentage point). Counts strictly below or
above zero and 5% diagnostic thresholds describe interval evidence,
not guaranteed performance acceptance. Suppress ready metrics with
<3 paired values. Never pool frames or infer presentation FPS, power,
crash rate or actual device validation. No raw filenames or feedback
in output; hostile/unmatched batch generic failure.

Independent actual encoder synthetic 64 reports, 56 balanced/reversed
designs (5..32 pairs), 504 exact rational bracket/threshold recomputations,
18 hostile mismatch/identity/JSON cases, all passed. No real devices.

The distinct manual original streaming scene snapshot is handled by [STREAMING-SNAPSHOT.md](STREAMING-SNAPSHOT.md); never classify it as a rolling callback or sustained report.

## Candidate-local 0.21 gate

Reviewed exact 0.21 existing report schema is supported for **offline local
candidate triage only**, with identical validated prior scope/fields and
separate version grouping. 0.22/other unreviewed versions rejected. Synthetic
0.21 Java emitter fixtures explicitly encode the local candidate; they are
not actual device results or a bundled user benchmark corpus. No new owned
EGL report kind accepted by these existing parsers; no Worker allowlist,
network, signed release or server acceptance change. Actual signed-release
Worker and plan corpus transition require separate verification.

## Prospective 0.22 local-only existing schemas

Exact 0.22.0 is an additional candidate-local version for the existing
legacy report kind(s) documented here, separately grouped, with unchanged
schema/field/type/bounds/privacy. Exact 0.23.0 and unknown version labels
are rejected; new owned EGL report kinds remain outside parser. Prior
0.21 release history above unchanged. Worker ingress stays exact through
0.21; actual candidate Java fixtures stay local and are rejected there.

### 0.23 local candidate (not server approved)

The reviewed legacy report shapes may now use exactly 0.23.0 for
offline inspection by the existing parser, with a separate version key.
Actual Java snapshot/replay fixtures and sustained legacy encoder tests
exercise the 0.23 tag, maintain old dimensions and semantic checks, and
reject 0.24.0 and owned EGL kinds. The existing released Worker remains
exactly through 0.22.0; 0.23 still fails both payload and envelope ingress.
No automatic collection, endpoint, new owned-report kind or upload.

### 0.24 local candidate (not server approved)

Existing strict legacy report types accept the exact 0.24.0 local label
only with separate version key; candidate Java fixtures exercise .24,
unknown .25 and owned EGL kinds are rejected. The unchanged released
Worker schema through .23 still refuses all .24 envelopes and payloads.
No automatic collection, new telemetry kind, endpoint or upload.
