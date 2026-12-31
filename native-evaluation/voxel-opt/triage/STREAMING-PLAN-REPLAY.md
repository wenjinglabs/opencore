# Offline streaming plan replay triage (0.18.0 through 0.20.0)

Only explicit local raw terminal exports from the exact
streaming_plan_replay schema 1, app_version 0.18.0, 0.19.0 or prospective 0.20.0, separately grouped by exact version, original generated
read-only fixed tick route. Kept separate from 0.17 point-in-time snapshots,
callback diagnostics, sustained tests, previous exit markers and Worker
envelopes. Future version must be explicitly audited and allowlisted.
Not a deployment, uploader, plan executor or automatic tuning signal.

    python3 -B streaming_plan_replay.py report1.json report2.json report3.json ...

The validator accepts 1..256 explicit POSIX regular files, each >0 and
<=160 KiB, O_NOFOLLOW/O_NONBLOCK and stable opened file identity, size,
mtime and ctime across read. No directory traversal, symlinks, FIFOs,
recursive glob search, network, or path/raw input in the output.
Platforms without the required POSIX open flags fail closed. Duplicate
keys (escaped equivalent included), malformed UTF-8, BOM, floats, NaN,
negative zero, oversized signed integers, unknown fields and bounded
nesting/node/array/field/string limits enforced. Files that cannot be
opened or do not validate increment rejected count; no exception text,
filename, path or partial invalid payload shown.

Exact plan SHA256 lowercase hex and length, native variant/contract,
version, fixed 20 ms policy, 1..128 steps/1..500 ticks each/6000 ticks
total/<=32 window calls. Start-to-final-verification monotonic wall <=120 s.
Valid report requires all exact verified steps, tick and move call counts,
positive duration and dispatch subinterval sums <= each step, exact step
wall sum = total. Each step includes actual checked last native draw and
bounded logical byte fields; same constraints as disabled Worker candidate
at ../native-preview-telemetry. Structural acceptance is not attestation
of native content, plan hash integrity, device or user consent.

Invalid reports contain only exact reason and bounded planned/observed
progress counts; no timing, draw/memory metrics, clock or partial step
array. If scope has not started, no callback target and zero observed
frame/verified step counts; reason one of start_proof, clock, interrupted,
deadline, native_status as the actual staged Android adapter can abort
before an active scope. Started failure carries callback target; the
start_proof reason is pre-scope only. Invalid observations never mix into
timing or draw groups, and do not indicate a full run or crash.

## Aggregation and limits

Duplicate file descriptors/inodes and exact typed report contents are
counted separately and conservatively collapsed, not deduced from
filenames, user IDs or a digest alone. The immutable typed representation
retains only allowed exact variable fields; other fields are fixed or
derived. Identical reports can come from genuinely separate runs and
cannot be distinguished from copies; numbers are **distinct submitted
report contents**, not unique devices, users, sessions, runs or events.
No retained raw JSON or content fingerprint in the output. Up to 256
distinct report contents x 128 steps retained; file reads sequential.
Valid and invalid content counts, duplicates and rejections reported
separately.

A valid group includes exact version, claimed manifest SHA256, native
variant/contract, callback target, planned counts **and entire ordered
visible step signature** (action, ticks, expected move). Even same claimed
hash with a differing visible shape is not pooled. Group emits per-report
elapsed wall and per-report dispatch-sum min/P50/P95/max, and per-step
same equal-report-weight nearest rank wall min/P50/P95/max plus last draw
counter/logical byte min/max. No pooling frame samples, no averaging rates,
no summing logical resource fields into physical memory. Valid steps
contain only protocol action/count/expected-status summaries, no control
coordinates or pose.

Invalid groups use same plan/count/target key but separate from valid,
reason-count and progress ranges only. No timing/resources. Both group
types suppress labels, hashes and summaries when fewer than 3 distinct
contents. A plan hash correlates claimed exact manifest bytes, not identity;
it is intentionally output only for qualifying groups. No raw feedback,
device, installation, account, session ID, file path, timestamp,
coordinates or source content is retained or output. This is a narrow
privacy-minimized offline analysis, not anonymity guarantees against
malicious reports.

Reported wall measurements are named dispatch/verification boundaries,
not GPU execution/presentation/FPS, CPU time, power or thermal history.
A matching claimed hash/visible shape does not show identical scene,
route, quality, device, display, timing policy implementation, temperature
or independent repetitions. No causal comparison, crash rate, physical
memory or performance winner inferred. Use an independently controlled
same-device paired trial if a real comparison is needed.

## Local verification

Run ../native-preview-telemetry/test/run-local.sh with Java21 and Node24.
Actual prospective staged Java BenchmarkRunner/BenchmarkSession,
BenchmarkReport encoder and authored synthetic native API emit 8 reports:
valid, partial invalid, max 128 steps/6000 ticks/32 moves, and one each all
five actual prescope reasons. App version actually 0.18.0 in synthetic
manifest/target, not a rewritten 0.17 report; no device evidence. Previous
0.17 encoder and optional canonical host software GLES3 report are tested
separately as historical shape parity, not admitted 0.17 replay.

2,479 generated replay mutation verdicts (209 accepted) match independent
Python and Worker strict validators, including exact pre-scope reasons,
typed counts, time sums, max caps, malformed and duplicate fields. Three
offline aggregation/security tests pass (group shape, exact duplicate and
inode collapse, distinct invalid reasons with no timing, small-group hash
suppression, symlink/FIFO/oversize/wrong-version/unknown-field rejection,
no file/path leakage). Includes actual staged Java fixture and max report,
no private raw reports bundled. Seven Worker+SQLite suites pass.

Full offline triage test discovery also works without a fixture environment
variable: test_streaming_plan_replay compiles the committed reviewed
repository Java sources (javac or Java compiler module) into an exclusive
temporary directory, generates these same bounded trusted synthetic outputs,
and removes the temporary directory. No separate staged checkout path is
required. All 32 triage tests passed without environment fixtures.

The 0.19 candidate retains the exact existing read-only replay code and schema.
Local triage generates actual synthetic Java 0.19 manifests and targets as
well as 0.18, keeping report version separate even if shapes match.
Worker ingress remains pinned to separately verified released versions;
this offline parser is not upload authorization or device evidence.

The prospective 0.20 manual-feedback-only candidate retains the same read-only replay encoder and native ABI; actual synthetic Java runtime targets are tested. The Worker remains restricted to independently verified release0.18/0.19 replay until 0.20 signed release proof.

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
