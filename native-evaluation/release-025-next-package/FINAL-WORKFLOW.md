# Final review handoff procedure (still no approval or key)

This is an execution checklist for a future independently reviewed .25
Next test. It does not automatically generate approval, sign, or publish
anything. Use only the **selected separate** native build; no common-path
substitution. Keep old .24 installed and immutable.

## 1. Before committing, independent candidate-source and D8 review

The reviewer must work from the actual versioned 87-Java original-ID source
stage (version25/name0.25.0, relative finite ninth Activity). The UI stage
code pins and complete original + new tests must be independently approved.
The candidate manifest currently preflights the deterministic .next source
transform; `results/version-stage-preflight.json` is not an approval record.
The exact old .24 source manifest is retained separately as
`old-024-manifest.xml` (SHA6114c0c7..., byte-identical to original source).
Do not substitute a reconstructed old manifest from a changed checkout.

Use a fresh independent scratch directory, pinned JDK21 and SDK35/build
tools; compile **all** reviewed candidate Java, not only new classes:

    javac -source 8 -target 8 -classpath "$ANDROID_JAR" -encoding UTF-8 \
      -d "$REVIEW_DIR/classes" <all 87 reviewed source files>
    d8 --release --min-api 29 --lib "$ANDROID_JAR" \
      --output "$REVIEW_DIR/dex" <all compiled class files>

Sort source and class paths deterministically (the future builder does so).
Exactly one classes.dex. Use the existing independent binary parser in
`gate.py` to check the exact unchanged100 + new26 JVM native **prototypes**,
not just symbol names; prove every prior642 class remains, every new class
belongs to exact independently reviewed finite/shared roots, and no
host/test/diagnostics helper or new appId Java namespace is emitted. Retain
the complete sorted descriptor list as ASCII lines with newline, exact
independent DEX byte SHA/length, exact class count. Retain the exact Java
source hashes as lines `<sha256>  io/opencore/voxelpreview/<Class>.java`
covering all87 and no extras. These lists are authored by the reviewer;
do not extract “approved” lists from a candidate APK after assembly.

The final manifest must pass `source_manifest` and transform to
`next-manifest.provisional.xml` byte-for-byte. The independent AAPT2
**manifest-only** link should match full typed expected AXML; fully
qualified old class names, appId .next, label Next (Test), version25,
nine exact Activities, sole launcher export, no permission. No full
APK or signing step at this stage.

## 2. Select exact source commit and separately observed remote tree

After independent source/D8 tests, parent applies only the reviewed
separate native builder/exports and exact UI/version files, then commits
source locally and pushes selected Git branch. Check the actual commit/tree,
not an inferred SHA from a patch. All331 selected native source paths,
bytes and modes, original-ID candidate manifest and exact complete87 Java
source blobs must match that commit. Verify the separately fetched remote
commit/tree matches; Core assembly checks this independently. Current
separate A and independent B files are distinct and exact byte-identical
SHA8e4e1144… (the gate checks both actual files in every future stage).
The actual independent build process is reviewed separately, not attested
by byte equality alone.

Only **after** those checks, the independent reviewer/parent may provide a
closed `approved-review.json` plus its independently communicated exact SHA.
No review record is present in this directory. The record must have exactly
these keys (values not pre-filled here):

    schema_version = 1
    package = io.opencore.voxelpreview.next
    version = 0.25.0
    mode = separate_next_test
    source_commit, source_tree = exact Git40
    source_manifest_sha256
    java_list_sha256
    dex_sha256, dex_bytes, dex_classlist_sha256, dex_class_count
    native_sha256, native_closure_sha256, native_modes_sha256, native_exports_sha256

All hash fields exact lowercase SHA256. DEX and Java hash/list pins from
independent *final* versioned source analysis, never previous provisional
.24 or self-generated unchecked output. External review means reviewer
verifies source/host gates and sends exact SHA; passing a caller-chosen
hash to a tool by itself does not authorize building/signing.

## 3. Stage only, after exact review/commit

Common closed inputs (fill in actual verified local paths and exact
review SHA only when independently available):

    COMMON=(
      --old-apk "$OLD_APK" --old-core "$OLD_CORE"
      --tools "$BUILD_TOOLS"
      --native "$SEPARATE_A" --native-rebuild-b "$SEPARATE_B"
      --native-stage "$MODE_CORRECT_SEPARATE_SOURCE"
      --android "$REPO/native-evaluation/voxel-opt/android"
      --old-manifest "$GATE/old-024-manifest.xml"
      --repo "$REPO" --review "$APPROVED_REVIEW"
      --review-sha "$APPROVED_REVIEW_SHA" --java-list "$APPROVED_JAVA_LIST"
    )
    python3 -B "$GATE/gate.py" stage "${COMMON[@]}" --out "$FRESH_STAGE"

Only exact reviewed manifest and unchanged Java bytes copied; new scratch
with distinct applicationId, no full build/sign. Any missing/mismatched
record, source/native leaf/mode, class/prototype, selected candidate, source
commit/tree, or distinct A/B proof must stop rather than auto-substitute.

After explicit parent decision, future unsigned assembly is separately
gated using those same exact inputs and independently approved DEX classlist.
The WIP gate's `assemble-unsigned` command requires an explicit flag,
exact final DEX from recompile, proven source/native lineage and a fresh
private output; unsigned output is not delivered, installed, or signed by
this code. A separately chosen new test certificate is appropriate only
for .next (never original .24 appId), with signed verification later using
explicit expected *both* new certificate SHA and new public-key SHA.

## 4. Binding a verified separate APK to the independent Core assembler

After separate authorized signing, read-only `gate.py signed` accepts only
the exact final named `OpenCoreVoxelPreviewNext-0.25.0-arm64.apk`, explicit
final APK SHA, new signer/public-key SHAs distinct from earlier signer,
and all common/source/D8/classlist pins. The signed mode must not be invoked
on a provisional stage or with a synthetic review/approval.

In addition to package/version/artifact/native/signer/permissions/size
alignment/class counts, accepted audit includes exactly thirteen explicit
identity-binding fields:

    review_sha256, source_commit, source_tree,
    source_manifest_sha256, java_list_sha256,
    dex_sha256, dex_bytes, dex_classlist_sha256,
    native_closure_sha256, native_modes_sha256, native_exports_sha256,
    signer_public_key_sha256, next_manifest_axml_sha256

The Core assembler independently verifies those values against the exact
approved record, actual APK bytes, public v3 signer and public key, native
A/B, complete Git source tree, and separately observed remote source tree.
Never reuse a previous audit/report from another artifact/review/commit.
The final APK and `OpenCoreNativeCoreNext-0.25.0-arm64.zip` would be a new,
independent first-install test only. No original-app upgrade or migration,
no automatic upload/deployment, no actual phone result until the user
explicitly tests a separately approved APK. Default local-only feedback/
diagnostics and exact released .24 Worker denial of .25 remain unchanged.
