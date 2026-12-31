# Minimal local performance-feedback triage feasibility (source-only)

No durable performance outbox extension, network, HTTP, endpoint, queue,
auto collection/submit/retry, Android/permission, remote update, production
or Worker modification. The existing coded-only OQ01 outbox stays unchanged.

## Why retain coded-only persistence

The exact reviewed snapshot schema has positive native
`window_revision` and `session_completed_native_draws`, native draw
counters and all logical memory fields. Existing independent snapshot
parser intentionally drops the two session counters for summary. Keeping
only a minimal projection cannot reconstruct the full admitted event.
The Java snapshot writer expects validated live Info including ephemeral
session/pose/owner fields; manufacturing such an Info on reopen would
be false provenance. A new complete typed snapshot persistence codec
would need separate privacy/identity/rehydration review; no fabricated
metadata or altered/relabelled receiver report.

The exact replay schema includes the claimed plan SHA-256, shape,
workload counts and all verified per-step wall/dispatch/draw fields.
A minimal aggregate cannot regenerate this report or the exact event
body/idempotency semantics. Do not store arbitrary full JSON, retain
identifying hashes or send a truncated/reencoded summary under legacy
receiver kind. No new schema or .26 acceptance. Keep manual original
exports with explicit user decisions. Existing rolling/sustained/owned/
phone reports have different schemas; this study does not ingest them.

## Safer local projection

`triage_minimal.py` reads **explicit user-selected files only** (max256,
each existing strict POSIX regular nofollow/nonblock read cap160KiB),
reuses exact pinned released Python validators, strict JSON duplicate/
integer/shape checks and optionally the exact previously reviewed .25
local-only validator overlay (explicit flag). Current Worker .24 SHA
pinned unchanged. .26, unknown, version aliases and unapproved report
types/fields are refused even in local mode. No raw input rewritten,
copied to an output file or persisted. Output only aggregate JSON stdout.

- Snapshot: drop state revision/completed counters; transient bounded
  projection of ten useful draw/cache/logical-memory metrics. Conservative
  dedupe of identical projections regardless of different session counters
  or distinct file copies; minimum3 distinct projections per release/
  target/cache-work group and group median only.
- Valid replay: exact reviewed full validation; transient keyed grouping
  fingerprint (fresh per-invocation random key, claimed plan hash and
  validated visible shape used as input only, never retained raw in
  buckets or emitted). Dedupe *exact* minimal aggregate tuple per
  homogeneous group (total elapsed/named dispatch/selected peak last
  verified draw values). Minimum3 distinct projections for group
  medians; p95 only when at least20 distinct projections. Bounds of
  homogeneous group medians/p95 combined under public release/target;
  do not pool raw unmatched-plan timing samples. No plan hash, per-step
  values or group identifier in output.
- Invalid replay: no timing, count only closed failure reason among
  ≥3 distinct projections (dedupe conservatively across private plans);
  no per-report progress exposed.
- Same-file and group fingerprints are ephemeral only. No file names,
  paths/inodes, device/account/session/UUID, coordinates, raw reports,
  raw digest, shape or individual timings in output. Grouping fingerprint
  equality is cryptographic, not exact device/route attestation. Transient
  parsed report values necessarily exist during validation; no physical
  secure-memory erasure claim. Small groups suppressed, invalid inputs
  yield generic aggregate counts, not error text or data.

Logical payload bytes are not additive physical memory; named dispatch
averages divided by planned ticks are not FPS/CPU/GPU time. Groups do
not establish same actual hardware, scene, quality, thermal, power,
unique users or causality. Nothing auto-tunes or uploads.

`./run.sh` independently generates actual .24 and .25 authored Java
fixtures from exact reviewed production .25 encoder source and exact
pinned helper sources/fixture version overlay. The .25 fixtures use
explicit version in the Java source (exact prior reviewed overlay bytes),
NOT positive JSON relabels. Raw fixtures and adversarial cases remain
in removable private scratch; only aggregate results published.

Fresh host PASS 5 suites covering actual authored .24/.25 accepted
structure, strict version selection/refusal including .26/unknown,
malformed/duplicate/UTF8/extra sensitive keys/incorrect integer and
timing/draw fields, symlink/FIFO/directory/size/cap, file copies plus
different dropped counters collapsing to exact projected duplicate,
private plan separation and changed visible shape separation, minimum
3 medians/20 p95, independently calculated integer group metrics,
rare invalid reason suppression/no raw plan or timing output. Output
byte-equal under reordered inputs despite fresh per-invocation keyed
fingerprints. Actual released .24 Worker **schema parser only** matched
all87 focused synthetic/actual Python verdicts (35 accepted,52 rejected),
without invoking Worker/HTTP/DB or admitting .25. See aggregate
results/pass.txt. No physical device or performance verdict claim.

The historical WIP-SHA256SUMS pins the earlier smoke checkpoint, not
current final files. SHA256SUMS is the exact final study manifest.
