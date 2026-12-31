# Independent exact 0.22 APK/Core artifact audit

Read-only source verifier for the already-built release. It reuses the exact
previous independent 0.21 AXML/DEX/ELF/ZIP parsers pinned by SHA256, compares
the entire binary manifest and native prototype set, verifies actual APK
signature and alignment with local SDK tools, verifies exact Git source blobs
and remote tree, and checks both already-completed canonical native outputs.

No build, signing key, install, upload, physical device, screen, timing,
external assets or network telemetry. Only this source and sanitized
aggregate are retained.

## Reproduce on existing artifacts

Provide the exact already-built signed 0.21 and 0.22 APK/Core files, verified
SDK build-tools directory, committed local source repo and already-completed
canonical A/B build directory. For independent remote provenance, use a fresh
separate bare repo and a read-only shallow/blobless fetch of this exact
public commit, without credentials or changing the project repository.

```sh
git init --bare "$REMOTE_PROOF"
GIT_TERMINAL_PROMPT=0 GIT_CONFIG_NOSYSTEM=1 git -C "$REMOTE_PROOF" \
  -c credential.helper= -c protocol.version=2 fetch --depth=1 --filter=blob:none --no-tags \
  https://github.com/wenjinglabs/opencore.git 48f8d53a746dd6edec5626112b262257081c5ace
git -C "$REMOTE_PROOF" rev-parse FETCH_HEAD 'FETCH_HEAD^{tree}'
python3 -B native-evaluation/release-022-independent-audit/audit.py \
  --repo "$SOURCE_REPO" --apk "$APK_022" --core "$CORE_022" \
  --old-apk "$APK_021" --old-core "$CORE_021" \
  --tools "$BUILD_TOOLS" --remote-repo "$REMOTE_PROOF" \
  --rebuild-dir "$ALREADY_BUILT_CANONICAL_A_B"
python3 -B native-evaluation/release-022-independent-audit/test_audit.py \
  --old-apk "$APK_021" --apk "$APK_022"
```

The verifier itself performs no fetch or other network operation. It checks
actual separate bare repo commit/tree objects, the immutable release hashes,
and the exact source closure; it does not accept an unchecked remote metadata
JSON assertion. The initial independent reviewer also used the read-only Git
Data API to confirm the same remote commit and tree.

## Independent observed final PASS

- APK 1,466,983 B SHA256
  `944be8dcc2bec22cd6a13c7ce09b44b8bace1b22b92485a2c9cfa1fce37a7c14`.
- Core 1,428,057 B SHA256
  `2f8623b1551b8c7588f7be7da0c991a8a1c4f92a06f1d11f56bd4eaacc531b61`.
- Exact unchanged ARM64 native 1,178,160 B SHA256
  `f3a1284309e0b518e1166eb46c4c587d1c61d7557ab38ea5c2955a238553a4b7`.
- Exact old typed ABI24 SHA256
  `69b7ef51aed687e831d659a8806184628df84f5d398d0342a026c655d9dce14a`.
- Actual APK v3 exact previous signer certificate/public key, official
  permissions none, zipalign 16KiB and independent stored native data offset
  262144. Exactly eight APK entries, CRC and prior licenses checked.
- Full independently decoded binary manifest is exactly prior 0.21 except
  versionCode22/versionName0.22.0. Likewise committed source manifest. Same
  application, min29/target35/GLES3, seven exact Activities, only Launcher
  exported MAIN/LAUNCHER, no new permission, intent, service, provider or
  debug/backup/cleartext behavior.
- DEX checksum/signature/header and native declarations verified: 527600 B/
  499 class names in 0.21, 557840 B/535 in 0.22; all prior class names retained,
  36 additions limited to approved interactive Activity, Session,
  controller/ticker/touch class namespaces. This is class-name preservation,
  not identical prior DEX method bytecode. All 74 prior native names and
  method prototypes unchanged, zero additive JNI. Exactly same native
  library bytes, ELF64 AArch64 with four 16KiB PT_LOAD, no WX, nonexec stack,
  no RPATH/RUNPATH/TEXTREL, exact prior dependencies and EGL imports.
- Core exact deterministic 255 regular entries, 247 source text files
  (1,642,051 B), zero native source changes vs prior 0.21. All exact Git blob
  IDs and modes, non-source library/header/license bytes equal. Only Core
  README/release manifest metadata may differ.
- Source local 17a198b04473656755be107c873d1ba0a3d351ab, actual independently
  fetched public remote 48f8d53a746dd6edec5626112b262257081c5ace, both exact
  tree 2021529bacda8c4c0c4e50fc8df219af49c9b890.
- Separate actual canonical A/B extracted source trees each exactly 247
  source paths, no symlinks/extras, distinct output files both byte-identical
  to unchanged native in Core/APK. Root's build logs show both invocations;
  this independent verifier checks exact inputs/output bytes, which alone
  are not process invocation attestation.

Local parser tests **5/5**: exact prior/candidate, hostile manifest version or
policy mutations, DEX checksum/endian/wrong class baseline, exact pin before
parsing, traversal. See sanitized `results/audit.json`. No physical Android
installation, interactive device presentation or performance claim.
