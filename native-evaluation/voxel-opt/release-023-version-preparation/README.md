# 0.23 exact local-only candidate version preparation

Source patch only, independent of reviewed new Activity / manifest and native
100-JNI link patch. The source files in this directory are **not applied**
to the signed 0.22 package. The proposed 0.23 local legacy report tag is
recognized only for existing checked report kinds, never a new owned-3D
or finite-pair telemetry kind. The same released Worker .22 schema, route
implementation and migrations remain byte-identical; no endpoint, deployment,
permission or auto upload is introduced. Transport stays configured only
for the released prior versions. Older candidate/source archives remain
unchanged.

The patch has 33 text paths: 28 exact changed source/doc/test files and
five new actual encoder/corpus fixtures. It explicitly does **not** change
the manifest, Launcher or native code. The all-eight-Activities tests
require precisely the old seven names and the reviewed non-exported
`.EditableScene3DManualActivity` when version=0.23. Test-only provisional
manifest in a disposable source archive used that exact version/name to
exercise legacy source gates; this is not proof of final Activity or
package. The final reviewed Android integration must rerun these gates.

In the repository root verify
`sha256sum -c native-evaluation/voxel-opt/release-023-version-preparation/base.sha256`
and `git apply --check .../version.patch`, then apply **only in a private
candidate tree** together with the reviewed Activity/version changes. The
included run-version-gates.sh accepts an explicit staged repository path
and actual host JNI path; it never changes the source tree, builds/signs
an APK, or enables a network endpoint.

Actual isolated proof on archived local source
`676d9bc4a437b999e9a37f94893470807b8087da` plus these exact edits and
provisional manifest; native host was the canonical 100-JNI source candidate:

* Canonical actual Java 470 draft checks, 84 prior exact coded envelopes
  accepted locally, 14 actual candidate .23 denied by unchanged Worker,
  686 hostile mutants (future .24, malformed versions, fields, types) denied.
* UI 919 assertions, 75 earlier synthetic drafts accepted, 9 exact
  candidate .23 local drafts denied (including one nonfatal marker),
  588 hostile mutations; unchanged permissions/source privacy and consent.
* Actual local triage 43 tests; nine exact Java .23 snapshot/replay
  fixtures accepted offline but payload+envelope denied by Worker.
* Three exact prior .22 version-only plan copies; actual host 92 corpus
  assertions and six independently repeated exact per-step pixel traces,
  action/count/digest verification; local .24 rejected, all six actual
  .23 replay payloads/envelopes denied by unchanged Worker. Old .22 corpus
  still accepted with exact same traces by that Worker.
* Actual local Worker eight tests (6708 snapshot/708 accepted,
  8792 replay/496 accepted, six prior actual .22 host reports,
  84 canonical prior accepted incl14 .22, 14 actual .23 denied,
  63 owned EGL envelope refuses). The separately simulated local
  transport remains released-only, 41619 offline assertions and 50
  in-memory ACK/error bodies. No network.
* Legacy benchmark 79 +37 actual host, editable22 shared handoff +66
  actual JNI route assertions pass with old gate. A future combined
  gate includes one additional mode; it is verified independently.

These are local, synthetic/host JNI correctness and rejection tests.
No physical device test, real telemetry, performance claim or
release-authorization of 0.23.
