# Independent 0.23 candidate release gate preparation (not a release)

Separate source-only preparation over the exact previously signed 0.22 APK/Core
and already-built reviewed SWD2 native A/B candidate. No production source change,
manifest application, signing, APK installation, remote push, new diagnostic
observer, Worker version allowlist change, account/credential access, report
upload or physical device/MC/Java/mod compatibility claim.

## Actual already-built native prep proof

- Prior APK SHA `944be8dcc2bec22cd6a13c7ce09b44b8bace1b22b92485a2c9cfa1fce37a7c14`,
  Core `2f8623b1551b8c7588f7be7da0c991a8a1c4f92a06f1d11f56bd4eaacc531b61`.
  Actual prior DEX535 class definitions and74 exact JNI names/prototypes,
  prior native `f3a1284309e0b518e1166eb46c4c587d1c61d7557ab38ea5c2955a238553a4b7`.
- Independently checked already-completed distinct A/B native file bytes:
  **1,456,488 B** each, SHA
  `8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1`.
  Exact 100 dynamic `GLOBAL DEFAULT FUNC` JNI symbols, old74/new26 disjoint,
  no host/test helpers, same six dependencies, four ARM64 16KiB-aligned PT_LOAD,
  non-WX/nonexec stack and no RPATH/RUNPATH/TEXTREL. This is ARM link evidence,
  not Android runtime or ARM performance. Root built A/B; this gate reads them.
- 272 bounded textual native source paths,1,807,149 B total: exact prior245
  untouched plus specifically reviewed 2 changed and25 additions. Pin manifest
  covers exact bytes/mode and no symlinks/extras. Additions independently matched
  the actual reviewed source files and actual prior Core bytes. Candidate binder
  bytes are exactly the reviewed26-method standalone source except sole
  `System.loadLibrary("voxelpreview")`; candidate transformed binder SHA
  `14622d09371a4daacb8f7f9bc9d8493a8d16ef266c28904befefc3e7a6251e22`.

## Hostile contract fixture tests (not an APK release)

`run-prep.sh APK022 CORE022 REVIEWED_NATIVE_A REVIEWED_NATIVE_B REVIEWED_B_SOURCE_DIR SDK_BUILD_TOOLS ANDROID_JAR NEW_OUT`.
Run from isolated Dot cloud scratch, using current pre-release reviewed Worker
source and exact immutable 0.22 manifest from local Git commit. Fresh output only.
Compiles synthetic AAPT2 binary manifest fixtures (valid expected versionCode23,
versionName0.23.0 and exact eighth internal `.EditableScene3DManualActivity`,
`singleTop`, no intent-filter; plus malicious exported/permission fixtures),
and D8 binder-only DEX fixtures from exact reviewed Java declaration source;
one wrong native return type and actual extra HostTest class are explicitly
rejected. These are **test-only** binaries, not app candidates/admissible release
DEX. Actual D8 parser proves all 26 JVM signatures, independent explicit table.
Further typed full-manifest mutations (SDK, bool vs int, exported, launcher,
process, permission, app backup/cleartext/debug, additional components),
missing/altered old/new native prototypes/class, missing/extra ELF symbol,
real corrupted PT_LOAD p_align, wrong source bytes/mode/extra/missing closure
fail. Six host unit groups pass. No test keys or signing needed.

## Candidate ingress remains disabled locally

Pins exact reviewed released0.22 schema/Worker source; no `.23` admission or
`owned_egl_operation_window` schema added. Local real Java snapshot + eight
valid/invalid replay encoder fixtures under released0.22 validate; code-only
feedback/crash likewise (11 synthetic accepted controls into disposable in-memory
SQLite/D1 adapter). Version-only hypothetical .23 payloads derived from those
exact released encoders and all mixed outer/inner versions rejected; typed .23
feedback/crash denied. Actual prior controlled owner-window report attempted as
raw report, wrapped under both versions and relabelled old kinds also rejected.
**42** candidate-or-owned attempts returned400, zero denied DB adapter operations,
unchanged row count. Disabled ingress returns503. Synthetic/local only, no actual
.23 encoder/device result claimed by these version mutations; root's separately
prepared actual .23 candidate source encoder gate complements this. No Worker
deployment, data retained outside process, network or report publication.

## Strict real signed APK/Core gate after UI freeze (not yet executed)

Complete manifest equality compares typed full AXML tree against 0.22, changing
only version and exactly the eighth internal Activity. This preserves all seven
prior Activities, sole Launcher export and intent, zero permissions, app
security/SDK/GLES settings. Candidate must contain exact eight APK members,
only one DEX and one arm64 DSO, prior license bytes, official apksigner v3 exact
previous cert/public key, aapt2 zero permissions, zipalign16KiB and independently
checked uncompressed native offset. Actual DEX retains old535 class names and
all74 prior native prototype declarations, new26 exactly as explicit table.
No claim old DEX method bytecode is unchanged. The exact approved new top-level
classes from reviewed editable Activity/glue all present, no test/host/fixture/
observer/third-party helper scope. **Full gate requires independently approved
exact sorted new DEX descriptor list and its separately known SHA256**; a
namespace alone is insufficient. Do not generate that approval from an
unreviewed final APK simply to satisfy the gate. Optional read-only diagnostic
observer classes remain excluded until a separate reviewed shared-owner merge.

Example once exact signed candidate and independently approved class list exist:

```
python3 -B gate.py apk --old-apk APK022 --old-core CORE022 \
 --apk SIGNED_CANDIDATE --apk-sha APPROVED_SHA --tools SDK_BUILD_TOOLS \
 --approved-classes APPROVED_ADDED_DEX_LIST --approved-classes-sha APPROVED_LIST_SHA \
 --repo SOURCE_REPO --manifest CANDIDATE_XML --binder CANDIDATE_BINDER_JAVA
```

`core` subcommand additionally requires exact approved Core SHA, both actual
committed source local/remote commit identifiers, common tree, independent
read-only public bare fetched remote proof, and after final release Core
extraction actual A/B rebuild directory (`A/source`, `B/source`, `A-out`, `B-out`).
Verifies all exact Core280 entries, native bytes equal APK and both canonical
outputs, unchanged prior separate typed ABI24/header/licensing, exact source
closure committed Git SHA/mode, source manifest/binder equal actual committed
source, no premature committed Worker protocol change, and exact manifest.json
version/hash/tree metadata. See `gate.py core --help`. This code does not fetch,
compile, sign, install, push or publish. Requires parent-provided artifacts and
reviewed class-list pin; until then only `prep` and controlled hostile test
fixtures have been independently run. No final 0.23 APK/Core approval implied.
