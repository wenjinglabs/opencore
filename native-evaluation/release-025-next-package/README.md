# 0.25 Next: isolated side-by-side packaging preparation, no signed candidate

The original 0.24 signing private key is no longer available. **Do not use a
new signer for the existing package ID** `io.opencore.voxelpreview`, do not
uninstall the existing app, and do not present this as a 0.24 upgrade.
The original verified .24 APK (SHA256
094d43352c5c072d3221261594df71136cb8f6138b35a1a997a087c6e439ae36)
and Core (SHA256
7cbdb3dc96cfecca995b4a9bf0ca22128b64045c1c6fa7879b01d2cf68ad9834)
remain the original immutable fallback. This directory has **no key, signing
operation, full 0.25 APK, install, delivery, or production modification**.

## Explicit side-by-side identity

Provisional test package/applicationId: **io.opencore.voxelpreview.next**,
version code25/name0.25.0, visible distinct launcher label **OpenCore Voxel
Preview Next (Test)**. Future filename
`OpenCoreVoxelPreviewNext-0.25.0-arm64.apk` (unsigned internal staging
`OpenCoreVoxelPreviewNext-0.25.0-arm64.unsigned.apk`). No confusing existing
package artifact or same-label update. Java/source/DEX/JNI namespace **remains
io.opencore.voxelpreview**, not .next. All Application/Activity class names
are individually fully qualified in the staged manifest; the launcher points
to original `io.opencore.voxelpreview.LauncherActivity`, not a class in the
new appId namespace. Same one JNI library `voxelpreview`, unchanged old100
JNI declarations, proposed exact new F256 binder26 (Craft not Select),
ARM64 only, min SDK29/target35, one stored16KiB-aligned DSO, previous
licenses unchanged.

`next-manifest.provisional.xml` is the deterministic **manifest-only
proposal**, generated from pinned signed .24 source plus the proposed
ninth internal `FiniteScene3DManualActivity` (singleTop, configChanges
orientation|screenSize|keyboardHidden, no orientation constraint). Only the
original launcher exported with MAIN/LAUNCHER filter. No new permission,
provider, service, receiver, package query, shared UID, process/task
affinity override, backup, cleartext, debug/test flags or install/update
path. The source gate compares the complete typed AXML tree against the
exact old signed package, changing only package, version, visible label,
fully qualified class names and this exact internal Activity. A separate
actual final UI review remains mandatory; the provisional manifest is not
permission to build or sign.

### User-facing test (only after an independently verified signed artifact)

The user should see **two different installed app identities**: original
OpenCore Voxel Preview 0.24 and Next (Test) 0.25. Keep .24 installed and its
worlds intact; install Next separately, not an update, make a new test world
with Next, then verify .24 still opens its original world unchanged. Never
uninstall .24 to install Next or offer manual copying/automatic migration of
existing saves. Android package/UID isolation and app-private filesDir
semantics are expected, not yet verified on a physical phone. No shared UID,
backup, actual storage migration/cross-package context, broad storage or
network permission. No auto-update/download, report upload or endpoint.
Independent exact source review is required to confirm no hidden
cross-package storage or installer path. The source validator also refuses
explicit known cross-package/installer/network path constructions, but a
text scan alone is not a general proof of app behavior.

## Source-only fail-closed gate and actual local evidence

`gate.py native-proof` checks exact old fallback APK (official v3 signer,
public key, zero permissions and alignment), Core, separate A artifact
1,873,544B SHA8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643
and exact old100+new26 exports/dependencies/16KiB loads. Exact **331 source
files = old272 +59**, only two old source bytes differ (build.sh and exports.map).
Separate source closure SHA5208ee2fb795f83f2ed3dda6697e5799af3219d0c06dded8a56a91f15ef5d61d;
full 331 modes SHA bd7d9076727a467a904d47ea322be18206241ad522cb1cb5fc989b10ff287ac8.
An initial native extraction stripped 31 old executable flags; strict gate
now requires the separately rebuilt `mode-correct-separate` stage with full
exact 331 file bytes/modes. Actual A/native proof only, not a final .25
signed APK/Core or B/reproducibility claim. The actual final native B
independent output is required for all future stage/assemble/signed modes:
different closed files/inodes, exact same pinned bytes. Reviewer independently
verifies the rebuild process rather than inferring it from bytes alone. No
auto-switch to common or later native variant; revising the provisional pin
requires separate review.

`test_gate.py` executes actual AAPT2 **manifest/resources-only** link in
disposable temp, with zero code, native library or signature. Actual
AAPT2 badging reports package .next, version25, distinct label and original
fully qualified launcher; official permissions output zero. Exact typed
AXML equals expected old tree + approved changes. Three actual hostile
binary manifests wrong old appId, relative class namespace, and injected
INTERNET permission rejected, even though AAPT2 can link them. Standalone
actual D8 of exact reviewed F256 binder source verifies 26 prototypes and
old Java class name. Hostile source/typed/signer-model/mode/hash/extra
native/symlink denials, explicit build denied without switch. No actual
new certificate, signer, complete DEX, signed/unsigned test APK, install
or physical performance claim. See aggregate results only.

Current reviewed **.24 Worker stays exact and disabled**. Previous full
postrelease proof rejected29 future .25 events (1 snapshot,8 Java replay,
6 actual host replay,14 coded; synthetic .25 negative relabels only) and
owned/phone-process reports with zero DB operations. New local
`ingress-probe.mjs WORKER_ROOT VERIFIED_024_JAVA_FIXTURES` reran17 actual
.24 Java accepted controls and67 synthetic .25/new-kind/version mismatch/
extra appId-field denials; each denied request zero DB operations, disabled
503. No endpoint/network/deploy/automatic reporting and no actual .25 app
or device telemetry. Future appId must never be added to payload as a
device identifier. Positive and negative reports are generated only in
private local scratch; repository results contain aggregates, not IDs.

## Future explicit assembly, currently blocked pending reviewed record

There is deliberately **no approved UI review record** in this directory.
After independent source/D8 review, parent must supply exact record SHA and
closed files: selected source commit/tree, original package .25 source
manifest and candidate reviewed Java list SHA, exact full independently
compiled D8 SHA/bytes/classlist SHA/count, exact reviewed native SHA/source
closure/modes/exports, mode `separate_next_test`, package .next/version
0.25.0/schema1. Required field names are in `gate.py review()`—no permissive
default, no arbitrary caller-supplied class namespace approval. Expected
source scope provisional old74 +13 finite classes, exact old100 JVM
prototypes unchanged, finite26, prior642 DEX classes retained, exact
full reviewed list mandatory. If actual reviewed sources/classes differ from
these conservative assumptions, revise the gate **explicitly and rerun
the independent review**; never loosen a failed check or auto-accept a
name-prefix. Complete Git blob evidence and exact 331 modes required.
Actual final UI freeze and native B review are pending.

- `stage`: only prepares fresh scratch source manifest transformed to .next
  and **byte-identical** reviewed Java source; original tree untouched.
- `assemble-unsigned`: future opt-in ONLY after approval, additionally
  requires explicit `--authorize-unsigned-build`, actual trusted SDK
  jar/javac/build-tools, exact independently compiled D8/class list, distinct
  A/B native files and all review/source gates. Constructs only
  `.unsigned.apk` after checking package/manifest/DEX/native/permissions/
  alignment and that signature verifier does **not** accept it. Does not
  generate a key, sign, install, publish, migrate or transmit. This command
  has NOT been run.
- `signed`: read-only future verification of actual separate signed artifact,
  no signing. Requires exact final candidate SHA, expected separately
  reviewed **new** certificate AND public-key SHA (both must differ from old
  signer), actual v3 single signer, absolute .next package and explicit
  actual artifact filename, exact old licenses/DEX/source/ELF/native A/B
  and official permission/alignment tests. No inference of successful
  physical install or updates to the old package.

Do not invoke original `voxel-opt/package.sh` with its new-test-signer
override for the original package; the original package remains an immutable
same-signer release family. Any separate next signing and eventual user
delivery needs explicit parent decision and independent review after actual
finite UI/native B final tests. Keep new key material outside the repository
and do not print, record or commit credentials. No key generation/signing is
provided by this source.

Reproduction for source-only tests uses the restored SDK35/JDK21 builds and
the independently verified old24 artifact, old manifest source, actual
separate A/mode-correct stage and exact generated finite production binder
source. Use `python3 -B test_gate.py --help` for closed input arguments.
All retained result files are small aggregate proof metadata only.

See `FINAL-WORKFLOW.md` for the final independent D8/source/commit review and
exact command inputs. `old-024-manifest.xml` is the immutable, byte-identical
pinned old manifest source retained for verification after the next source
commit. An actual prospective versioned stage manifest and independent
separate A/B native equality passed preflight; no approved UI review record
was created. Future accepted signed audit includes exact review/source/
Java/DEX/native closure/modes/exports/binary-manifest and actual public-key
hash binding for the independent Core assembler.
