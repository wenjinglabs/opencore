# Prospective 0.25 local-only version preparation

Source-only candidate after restored finite Android source approval. No
production edit, appId transform, APK/signature, install, live endpoint,
network, Worker deployment, automatic upload, new report kind or migration.

## Exact candidate Android input and output

`prepare.py EXACT_FINITE_ANDROID EMPTY_OUTSIDE_SCRATCH` requires the exact
reviewed relative original-ID finite 0.24 tree: all 87 Java root paths/hashes
(from the approved .24 source set + reviewed finite gate), exact finite
manifest and full finite source manifest. It copies this tree and changes
only the manifest's versionCode24→25/versionName0.24.0→0.25.0, and two
actual Java roots: ManualFeedback (explicit prospective 0.25 local support,
preserve all old .17-.24), FeedbackPanel (honest 0.25 local-only draft
label). Existing MainActivity rolling/sustained export, streaming snapshot
and benchmark replay producers already read installed PackageInfo/version
or require the exact version-matched BenchmarkPlan.RuntimeTarget;
unchanged source. ExitPolicy marker export has no app_version, so never
relabel historical evidence. Exact manifest original ID and nine activities
unchanged; the separately reviewed .next package transform must qualify
relative classes without renaming Java/JNI namespaces. No packaging here.

## Separate prospective candidate-only overlay

`gate.json` lists original/new hashes of every path and exact unchanged
Worker handler/schema/storage-migration pins. `OUT/android` is the complete
product candidate source only. `OUT/overlay` is deliberately separate for
local diagnostics infrastructure and review, not required to package app:

- Canonical standalone ManualFeedback and mirrored ManualFeedback/
  FeedbackPanel source; actual local feedback/coded crash tests and test
  scripts preserving 8 released versions with exact .25 local-only draft
  and unknown .26 refusal.
- Four offline legacy rolling/sustained/snapshot/replay parser exact version
  additions only; their tests preserve old valid shapes and reject future
  .26/new owned EGL report kind. New prospective Snapshot025LocalFixtures
  and Replay025LocalFixtures actually invoke matching Java encoders.
- Existing benchmark/editable manifest source test gates accept only the
  exact 0.25 9-Activity shape, all prior scopes remain unchanged.
- One local Worker **test** extension demands genuine candidate drafts be
  rejected and zero added rows, while prior eight exact versions preserve ACK
  and duplicate semantics. Production Worker JS/schema/DDL never changed.
- Released corpus validator changes only the unknown-future negative from
  .25 to .26 (offline parser now supports .25). No released plans changed,
  no committed prospective corpus added.
- Released-only simulated manual transport policy is unchanged; candidate
  .25 remains denied. Never relabel a .25 actual payload to .24.

## Reproducible offline gates

`run.sh` takes TOOLS (restored JDK21/SDK35/BT35), FINITE_ANDROID (exact
reviewed stage), FINITE_HOST (selected actual combined126 host lib),
FINITE_HOST_HELPER (host-only test fixture classes and pbuffer helpers),
and OUT (empty scratch outside repository). It generates candidate,
compares exact version-only product delta, compiles all 87 Java roots under
SDK35/Java8 and D8 release compile-only. `run-tests.sh` constructs only a
scratch test tree from the exact generated candidate and overlays, runs actual
local encoding & strict candidate triage gates, existing legacy benchmark/
editable actual JNI regressions, direct in-process Worker/SQLite exact ACK
and .25 denial, unchanged simulated transport and restored finite controller
+ player host suite. Actual read-only corpus uses temporary .25 plan
documents authored by exact version-only change of the .24 route, then
executes two fresh real host session traces under version .25 from the start;
never rewrites emitted reports. No release corpus staged yet, repeat fresh
actual source before any future verified release handling.

Any in-process .invalid request is directly passed to the imported
Worker's handler with ephemeral SQLite and synthetic reports, never network.
No .25 ingress authorization changes until independent signed release
verification. Host Mesa pbuffer evidence and source-only compile do not
measure physical Android/ARM64 device, screen display, FPS, battery or PSS.
