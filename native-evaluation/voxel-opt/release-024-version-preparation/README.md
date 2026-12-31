# 0.24 local-only legacy version preparation

Exact source-only candidate version patch over the reviewed 0.23
post-release source-policy changes. **No Worker handler, schema, migration,
permissions, new report kind, endpoint or real upload change.** The
released local Worker source accepts exactly previous approved legacy
versions through 0.23; all 0.24 candidate legacy payloads/envelopes
remain unadmitted. The signed 0.23 artifact is immutable.

The 34 text paths are 29 exact modifications (including only two
Android manifest version attributes) and five new source/data fixtures.
No native source, other Activity policy, Launcher, GL or edit behavior
change. Separately approved editable interactive Activity changes are
not included in this version patch. Apply only to a private candidate
tree, after its own prior source and UI hash gates.

Verify the exact base pins relative to repository:
sha256sum -c native-evaluation/voxel-opt/release-024-version-preparation/base.sha256
and git apply --check .../version.patch. Explicit
run-version-gates.sh PRIVATE_STAGED_REPO requires verified combined
host JNI in HOST_JNI_DIR and pins the exact unchanged .23 Worker
schema/handler/migration before tests. It does not build/sign/install
or contact an endpoint.

Actual staged source tests (same canonical 0.23 host JNI DSO):
- 533 Java manual-feedback assertions, 98 exact older coded envelopes
  accepted locally and 14 actual .24 candidate envelopes denied.
  784 hostile mutants including .25 and malformed candidate tags.
- UI 1,008 assertions, 84 earlier accepted/9 exact candidate local
  coded drafts denied, 651 hostile. Prior exact marker/copy consent
  preserved. Candidate source manifest exact same eight internal/export
  policies as signed .23 with version-only change.
- 46 local triage tests; nine exact actual .24 snapshot/replay Java
  fixtures strict local acceptance but exact Worker payload/envelope
  refusal. 95 actual read-only host corpus assertions, six .24 terminal
  reports matching prior version-only plans, exact repeated
  step pixels/digest/count and all six denied at the current Worker.
- Worker regression eight Node tests: exact Python snapshot
  7833 cases/833 accepted, replay10559/582, old .22 and released .23 host
  corpus12 accepted, 98 prior coded accepted with exact duplicate ACK,
  14 actual .24 denied, 72 owned EGL report kind rejects. Existing
  invalid input/cap/idempotency/retention checks unchanged in scope.
- Legacy benchmark79/37 actual and editable32 typed handoff/66 actual
  checks, released-only transport 41661 offline assertions/58 in-memory
  ACK/error bodies; explicit .24 draft denied even if .23 grant exists.

No endpoint, permission, automatic sampling, upload, deployed change,
APK installation, phone performance or new game compatibility is implied.
