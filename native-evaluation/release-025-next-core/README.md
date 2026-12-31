# 0.25 Next native Core gate (source-only; no final artifact)

This is an isolated assembler and verifier for a future **reviewed,
separately signed Next test APK** `io.opencore.voxelpreview.next`,
version 0.25.0, Android ARM64 API29+. It is not an update to the original
0.24 package, an installer, account/data migration, signing operation,
network action, or software/compatibility claim. No private signing key
is required or accessed. Current actual tests created **only a distinctly
named WIP private Core fixture**, without an APK, approved UI/source
review, signer, commit or remote binding. It is not a release or delivery.
Do not produce/deliver a final Core until the actual independent Android
UI/source review, signed APK audit and verified publication source are
available and the parent authorizes final assembly.

## Exact native and typed ABI content

* Native SHA256 `8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643`,
  1,873,544 bytes: selected separate D224/F256 archives in one actual
  DSO, exact126 JNI, actual independently rebuilt A/B bytes identical.
  Common52 measured study is not selected. A and B must be distinct
  regular files (not the same inode), both exact known hash, equal bytes.
  File identity/hash is not by itself proof of independent compilation;
  the previously audited actual native study provides that provenance.
* Exact prior released Core ZIP SHA
  `7cbdb3dc96cfecca995b4a9bf0ca22128b64045c1c6fa7879b01d2cf68ad9834`.
  Verify exact prior 272 native source paths/bytes/modes and 8 metadata
  entries, old100 JNI DSO hash, preserved typed-control header/library,
  every one of the 25 typed ABI compilation dependency bytes and exact
  set unchanged, original Rust license files unchanged. Standalone typed
  library SHA `69b7ef51aed687e831d659a8806184628df84f5d398d0342a026c655d9dce14a`,
  exact prior typed commit `0d9c9af8849346ea585ef0a0e67b8c7308a499a4`.
  New native code is the preview engine; typed C ABI is a reusable
  control ABI, not another active gameplay engine.
* Exact selected 331 source paths/bytes and 44 executable/287 regular
  source permissions from reviewed native preparation. Closure SHA
  `5208ee2fb795f83f2ed3dda6697e5799af3219d0c06dded8a56a91f15ef5d61d`;
  modes SHA `bd7d9076727a467a904d47ea322be18206241ad522cb1cb5fc989b10ff287ac8`;
  exports SHA `5ce0482733ebdade87138e06a2cadc5814b3efe8ac39da990de0b16280f6ea0c`;
  native preparation final manifest SHA `d6c60e866909a58cd93b79f4796ca797665a75b1338097a70d1e6cbc58bcec12`.
  Source stage must be **mode-correct** (fresh selected separate stage),
  not the earlier extraction that lost executable bits. All existing
  native source path names and builder script bytes remain exactly the
  selected build closure; only the previously reviewed builder/map
  changes vs 0.24 plus the 59 exact frozen dependency leaves. No broad
  suffix-based or recursive project allowlist. Extra dirs/files/symlinks,
  modes, wrong bytes or unexpected credential patterns in pinned text
  fail closed. This is a literal allowlist plus obvious credential
  checks, not a general-purpose secret scanner.

ZIP contains exactly **339 members**: README, manifest, two DSOs,
331 original-path source leaves, typed header, three original Rust
license files. No extra project files, APK itself, unlisted data, private
world, Minecraft assets, signer, telemetry data or generated logs are
included. ZIP fixed timestamp/metadata/order/DEFLATE level9, comparison
of actual raw bytes to deterministic serialization, then manually
re-extract into a fresh private directory, hash every regular file and
verify every source mode. Reject duplicate paths, embedded-NUL names,
traversal, symlinks, extras, wrong metadata, noncanonical compression,
trailing or hidden bytes. Deterministic byte equality is for this
Python/zlib implementation; different implementation output is not
silently accepted. New external scratch destination only, no overwrite.

## Actual WIP and hostile tests

Two independently assembled final WIP fixture ZIPs compare byte-for-byte
(1,964,962 bytes, SHA256
`e904a23dbe25babda2980bd460a1afab26b108b37d6d179065aeaf825b1dffed`); a
second independent fixture oracle (does not import the assembler)
re-extracts and checks all339 entries, all331 source bytes/permissions,
exact25 typed dependency bytes, header/library/license/native bytes.
WIP README visibly says not a release; all APK, reviewed UI/DEX, signer,
actual source commit, remote commit and tree fields are null.
The fixture is private scratch, not included in tracked source results
or delivered as a Core.

73 hostile cases rejected. Tests exercise actual selected source/native/ZIP inputs,
source path/mode drift, wrong old Core or A/B bytes and same inode,
archive duplicates/traversal/NUL/noncanonical compression/trailing bytes,
review/audit strict keys/types/hash/old app/version/signer mismatches and
a local **synthetic** Git repository with exact native331 plus invented
Java87 and source manifest. Synthetic Git positive proves the commit
binding implementation, not actual UI review; wrong tree/Java/native
bytes/mode/extra committed Java reject. No signed APK or final Core
created by tests. See sanitized aggregate results. Earlier interim WIP
fixture bytes were superseded by final expanded null review metadata.
A static schema check independently compares the actual QA gate signed
return key set (21 base +13 review binding fields) to assembler exact34
keys; no signed gate invocation in this test.

## Future exact reviewed Next binding

The real signed APK gate is `../release-025-next-package/gate.py signed`.
Before final Core assembly, require independently reviewed exact
record and its separately approved SHA (not generated here), actual
signed Next APK SHA, and exact signed audit SHA. Consume the exact
signed audit schema, including its additional review binding fields:
source commit/tree, source manifest/Java list, DEX SHA/bytes/classlist,
selected native closure/modes/exports, approved review SHA, public
signer key SHA, actual Next binary manifest SHA. Every field must
match the reviewed record/actual APK, no permissive old-schema fallback.
The original signed 0.24 signer certificate and public key are refused.
The Core tool repeats actual read-only APK signature (new public cert
and key), 16KiB alignment/native stored-byte offset, .next package/version
and zero-permission checks with the verified Android tools, and compares
actual exact APK entries, licenses, DEX, binary manifest and native bytes.
No signing operation or private key.

The source commit from the review record is verified using local Git
objects, not current worktree/HEAD: exact commit tree, all331 pinned
native source paths/bytes/modes, exact reviewed Java87 source listing,
Java blobs/modes and committed original source manifest. The approved
APK gate has already separately checked the complete source and signed
archive. External authorized publication must independently verify the
remote commit/tree; the assembler requires explicit remote commit/tree
and exact reviewed tree equality, records both local and verified
remote commit/tree, and never contacts GitHub or asserts that a supplied
remote claim is independently verified by this tool. Do not use a later
unreviewed HEAD or mismatching publication tree.

Manifest records exact APK/review/audit hashes, DEX/Java/source/AXML
bindings, public signer certificate and key, exact selected native
A/B SHA/source closure/modes/exports, prior Core and typed ABI hashes,
all source/remote commit/tree bindings; explicitly no original package
upgrade, data migration or physical device install/performance claim.
An explicit `--explicit-reviewed-next-assembly` switch is required in
addition to the actual reviewed and signed inputs; it is not an
approval generator.

## Reproduce WIP only (actual performed)

Use exact recovered prior Core ZIP, actual selected native A/B and a
fresh mode-correct source stage from
`../voxel-opt/release-025-native-preparation/prepare.py ... separate`.

```sh
python3 -B assemble.py fixture \
  --stage MODE_CORRECT_SEPARATE --native-a SELECTED_A_SO --native-b SELECTED_B_SO \
  --previous-core EXACT_024_CORE_ZIP \
  --out PRIVATE_SCRATCH/WIP-NOT-A-RELEASE-OpenCoreNativeCoreNext-0.25.0-arm64.zip

python3 -B assemble.py verify-fixture \
  --stage MODE_CORRECT_SEPARATE --native-a SELECTED_A_SO --native-b SELECTED_B_SO \
  --previous-core EXACT_024_CORE_ZIP \
  --bundle PRIVATE_SCRATCH/WIP-NOT-A-RELEASE-OpenCoreNativeCoreNext-0.25.0-arm64.zip
```

Create a second private fixture directory, use the identical WIP name,
and compare outputs. Run `test_gate.py` and
`verify_fixture_independent.py` with `--stage --native-a --native-b
--previous-core --fixture-a --fixture-b --scratch`. No true signed
Next APK or approval record needed by these tests.

## Future final assembly (not executed)

Only once approved actual final inputs exist, invoke
`assemble-reviewed-next` with the same native/prior Core inputs plus
`--apk --apk-sha --audit --audit-sha --review --review-sha --java-list
--repo --tools --public-key --remote-commit --remote-tree`,
`--explicit-reviewed-next-assembly` and exact new external output name
`OpenCoreNativeCoreNext-0.25.0-arm64.zip`. The APK name must be
`OpenCoreVoxelPreviewNext-0.25.0-arm64.apk`; public-key is the approved
public SHA digest only. Re-run `verify-reviewed-next` with identical
inputs and `--bundle` for read-only independent content verification.
No final signed APK or final Core operation has been exercised yet;
actual final verification remains mandatory. Artifact publication and
delivery are separate parent actions.
