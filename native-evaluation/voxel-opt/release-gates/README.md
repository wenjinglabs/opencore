# Local original preview release gate runner

This is a local orchestration helper for the already reviewed exact
0.21/0.22 original preview test workflows. It deliberately rejects unknown
versions and requires explicit **candidate** (local Worker refuses the
target version) or **released** (local legacy Worker accepts only the
already reviewed schema) state. An in-process check of one coded envelope (no HTTP) preflights the selected state; the respective full candidate snapshot/replay or released local Worker suites provide the schema gates.
An independently verified expected native digest is required; a changed
native engine needs its own review and expected pin rather than silently
relabeling a build as correct. It creates an exclusive private output
directory and stops on first failure; never replaces or cleans an existing
directory. It rejects output inside the source checkout, selects a committed tree (SOURCE_COMMIT, default HEAD), archives only native-evaluation into the exclusive output, records the commit/tree, and runs generators on that disposable copy. The original checkout is never generated into. Existing exact package signing, source tree binding, Core
bundle, two canonical extracted rebuilds, independent audit and artifact
delivery remain separate actions.

```sh
SOURCE_COMMIT=<reviewed-local-commit> TOOLS=/trusted/local/root RUSTC=/trusted/rustc NDK=/trusted/ndk \
JAVAC=/trusted/javac ANDROID_JAR=/trusted/android.jar \
  ./run-preview-gates.sh 0.22.0 candidate "$VERIFIED_NATIVE_SHA256" /private/new-gate-out
```

Select the earlier reviewed committed tree for historical candidate mode;
a later released Worker tree cannot claim prior candidate refusal. A
released tree must have matching local test fixtures. Uses the committed
source and existing native/composite host, original
read-only/typed/finite/editable, explicit EGL, interactive (v22), legacy
local report and exact release source gate tests. Scope remains host
correctness and ARM64 compilation, not installation/physical phone data,
GPU display, sustained device FPS, energy or memory measurement. No deploy,
sign, key access, upload, install or automatic data submission.

The full local candidate sequence was run from exact historical 0.22 source
17a198b04473656755be107c873d1ba0a3d351ab, tree
2021529bacda8c4c0c4e50fc8df219af49c9b890: native digest
f3a1284309e0b518e1166eb46c4c587d1c61d7557ab38ea5c2955a238553a4b7,
all 20 phases passed, including native, composite host/JNI, source/legacy
feedback, candidate ingress, simulated transport, triage, interactive
and source release gates. Output-inside-repo and wrong-ingress-mode
refusals were verified. This does not attest a device or a released-mode
run of that prior candidate tree.

A separate complete released-mode run from exact locally reviewed post-release
source f60630f37a7c7d652f69f408a245c700126563b6, tree
bf5802cef4f2dcc1baed5aabc6bb8a8073b13617, produced the identical 0.22
native digest and passed all 20 phases. The actual local Worker suite
passed all eight tests, including canonical 84 coded reports (14 exact
0.22), 63 rejected owned EGL envelopes, released UI feedback 75 drafts
and 525 hostile rejects. This is in-process/simulated local transport only,
not deployed endpoint behavior or a production upload.
