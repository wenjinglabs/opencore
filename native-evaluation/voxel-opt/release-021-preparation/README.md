# Exact prospective 0.21 version/local report release preparation

Source-only staged patch, not production edits or release. Current signed
0.20 source remains untouched. Root must separately authorize applying
release.patch, add independently reviewed original 3D Activity/generated
route/owner source and launcher entry, apply separately reviewed native
74-export/247-core-source closure, build/sign and verify actual 0.21 package
and Core. This preparation does **not** include new Activity, modified
launcher, native JNI, production permissions/network, APK signing, update
deployment, Worker/schema allowlist, remote account or user report.

prepare.py verifies exact 0.20 source file hashes and unchanged Worker
schema, permits only fresh empty scratch **outside repository**, copies
only relevant baseline source/tests and applies deterministic release.patch
with no fuzz. git apply --check validated against current baseline, not
executed in actual worktree. Patch changes 30 files (including local tests,
docs/fixtures); manifest versionCode21/versionName0.21.0 and exact seventh
internal .OriginalScene3DManualActivity (exported=false, singleTop, no
intent-filter). Existing six Activity entries/launcher sole exported,
SDK29/35, backup/network/permissions unchanged. This stage intentionally
does not supply the actual class, hence not a runnable 0.21 APK. Root
separately wires actual Activity/entry gate.

## Exact candidate version policy

Verified released local coded feedback 0.17.0/0.18.0/0.19.0/0.20.0 retain
identical encoding and consent behavior; exact 0.21.0 prospective
**local-only** drafts, 0.22.0/partial/beta/private-label/unknown rejected.
Canonical encoder, isolated template and staged Android class copies
byte-identical. FeedbackPanel current installed PackageInfo version
not spoofed, new 0.21 local candidate notice; old 0.20 not labeled
prospective. Manual preview/copy gate unchanged; only explicit consent,
nonfatal prior-unclean marker from actual typed retained local evidence,
no new automatic events/network. No actual event transmitted.
Worker schema bytes untouched hash f6eb4a567286ed400d92d741979a5146df78329b7dfd852dc50b2de405806234;
exact release allowlist still **rejects 0.21**. Prospective shape oracle
checks a separate synthetic 0.20 fixture projection, not emitted event or
ingress rewrite. Offline transport policy likewise released-only.

Root separately authorized **candidate-local offline triage** exact 0.21
for existing rolling/sustained callbacks and original read-only streaming
snapshot/plan replay only. Ongoing existing schema2/storage/renderer or
schema1 snapshot/replay validations unchanged, version grouping remains
distinct, unknown/hostile 0.22 denied. New owned EGL operation-window report
kind remains outside these parsers. New local-only candidate Java synthetic
snapshot/replay fixtures in triage folder (not Worker schema/test allowlist,
not actual phone observations or user benchmark plan corpus).
Actual 0.21 local reports accepted by exact offline parser but unchanged
Worker payload/envelope validators reject; no server acceptance or release
claim. Prior typed/finite/legacy/benchmark/editable UI grants unchanged.

## Verification

Scratch candidate actual:
- encoder 344 guards; 56 released synthetic Java envelopes accepted,
  280 hostile mutations including exact0.21/0.22 versions denied; 14 exact
  local 0.21 drafts shape-checked and **all rejected** by Worker.
- UI 741 consent/preview/retry/marker/lifecycle/enum assertions; 57 released
  synthetic envelopes (25 nonfatal prior markers) accepted, 285 hostile
  mutations denied; 9 exact local 0.21 drafts including one nonfatal marker
  denied unchanged Worker. No retained generated UUID/body.
- 33 independent old/candidate exact activity manifest cases across three
  actual gate scripts; candidate21-seven and old20-six accepted, missing/
  duplicate/renamed/extra scene, exported internal/filter/permission, old20
  with new scene all refused. Benchmark79+37 actual JNI/EGL, editable14+66
  actual JNI/EGL, existing read-only launcher25, slot34201, typed7137,
  finite14207+39 all pass current prior source (before new Activity entry
  integration). Shared typed entry test enumerates actual Mode.values,
  not claiming SCENE3D production already present.
- 37 candidate-local triage unit/integration cases passed including real
  Java synthetic candidate finite sustained, snapshot and replay encoder
  fixtures, invalid schema/version/type/kind groups and actual manifest
  source parity. Independent 9 local Java .21 snapshot/replay reports
  accepted offline and rejected unchanged Worker payload and envelope
  schema (8 replay cases including prescope, valid, max, partial; one
  snapshot). No remote ingestion. Existing offline transport retains
  released versions only.
- SDK35 Java8 target old existing source compilation, D8 min29 full DEX
  413,436 B and AAPT2 manifest-only package version21 min29 target35, sole
  Launcher intent; does not prove compilation of not-yet-integrated new
  Activity/owned scene or actual phone run.

Run run-stage.sh <fresh-empty-scratch> with HOST_JNI_DIR optional actual
combined host library/classes, ANDROID_JAR and BUILD_TOOLS optional SDK
paths. No network. The tool deliberately keeps explicit scratch directory
for root/reviewer, no production apply. Existing earlier manual version19
integration recipe remains historical only; updated template now exact
candidate version.

## Further exact gates after actual signed 0.21 verification

- Worker native-preview-telemetry/src/schema.mjs exact allowlists (feedback/
  prior marker, snapshot/replay) and corresponding released Java fixture/
  parity/worker tests: **unchanged now**, review only after signed proof
  and actual shape comparison. No new owned EGL report ingestion.
- Manual feedback client/local stage tests deliberately require prospective
  0.21 denied ingress; then transition exact post-release proof similarly to
  verified 0.20. Transport simulated reviewed-release policy still .17–.20,
  prospective .21 not eligible to send; separate owner review for actual
  deployment (none present).
- streaming-benchmark-corpus/run.sh, CorpusTest.java and plans-020 exact
  versions: prepare actual plans-021 only after signed 0.21, exact actual
  installed version checked by existing BenchmarkPlanDocuments, no version
  spoof. Current local Java fixture plans are temporary test data, not
  released benchmark corpus or user data.
- Native closure/export verification from separate approved 74-export
  recipe; release-audit/audit.py manifest version/activity set dynamically
  compares source vs APK; source manifest must match generated signed APK.
  Root additionally verifies real Activity source, exclusive SCENE3D entry
  gate, exact no-permission collection, SDK/D8/AAPT integrated and signer.
- Cold-update catalog only after actual verified signed APK/Core artifact
  and exact source hashes. No unverified candidate distribution or update.

Above is independent preparatory source validation, not Android physical
display, phone FPS, actual signed artifact or production installation.
