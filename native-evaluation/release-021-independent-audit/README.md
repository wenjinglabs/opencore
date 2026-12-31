# Independent exact 0.21 APK/Core artifact audit

Source-only independent package verifier, no build/sign/install. It checks the exact
signed candidate bytes, independently decodes APK binary XML, DEX class/native-method
descriptors and binary ELF, verifies the official v3 certificate/public key and
zipalign, exact Core source/typed ABI and the two actual already-built canonical native
outputs. No user data, signing key, device, external assets or network telemetry.

## Reproduce

Use the exact released0.20 and signed0.21 APK/Core, a verified SDK build-tools directory,
the actual canonical rebuild directory (A/source, B/source, A-out/libvoxelpreview.so,
B-out/libvoxelpreview.so), and a fresh remote verification bare repo. We independently
fetched the exact public commit shallow/blobless, no project refs, credentials, checkout
or raw blobs changed, about312KiB in scratch. GitHub connector fetched exact remote commit
but omitted its tree; direct blobless read-only Git fetch provided actual tree object proof.

    git init --bare "$FRESH_REMOTE_PROOF"
    GIT_TERMINAL_PROMPT=0 GIT_CONFIG_NOSYSTEM=1 git -C "$FRESH_REMOTE_PROOF" \
      -c credential.helper= -c protocol.version=2 fetch --depth=1 --filter=blob:none --no-tags \
      https://github.com/wenjinglabs/opencore.git 13a0ebe8752ac1a6a88a1583b6fc0079ef52fd87
    git -C "$FRESH_REMOTE_PROOF" rev-parse FETCH_HEAD 'FETCH_HEAD^{tree}'
    python3 -B native-evaluation/release-021-independent-audit/audit.py \
      --repo "$SOURCE_REPO" --apk "$CANDIDATE_APK" --core "$CANDIDATE_CORE" \
      --old-apk "$RELEASED_020_APK" --old-core "$RELEASED_020_CORE" \
      --tools "$BUILD_TOOLS" --remote-repo "$FRESH_REMOTE_PROOF" \
      --rebuild-dir "$ALREADY_BUILT_CANONICAL_A_B" \
      --source-commit 9b4612696167e3691a7fe35c4ec9af4711d2cace \
      --remote-commit 13a0ebe8752ac1a6a88a1583b6fc0079ef52fd87 \
      --tree 40ef0fbb5456587450ea4ac1326a4086f99fc46f

The verifier checks real Git fetched commit/tree in separate bare repo, exact same local
source tree, and all source bytes via committed Git blob IDs/modes. No reply data, paths
or unchecked JSON assertions substitute for actual fetched objects. Source-only parser
independent of existing release builder/gate.

## Actual independent final PASS

- APK1,450,599B SHA256 bdd749b60a370779b8b20679f026faa13077623b3ef7d0ce59e09ce4208deb91.
- Core1,428,055B SHA256 77e755a5b161b298634e578b18f3554144f421bbedc57f5c65cc16bcd52c5d04.
- ARM64 native1,178,160B SHA256 f3a1284309e0b518e1166eb46c4c587d1c61d7557ab38ea5c2955a238553a4b7.
- Exact prior24-export typed library SHA256 69b7ef51aed687e831d659a8806184628df84f5d398d0342a026c655d9dce14a.
- APK actual verified single v3 exact prior signer cert/public key, official zero permissions,
  16KiB zipalign and independent local stored native header offset245760. Exact eight APK files,
  duplicate/unsafe path/local name/CRC/method/size checks and prior license bytes.
- Actual binary manifest versionCode21/versionName0.21.0,min29,target35,GLES3, only application,
  SDK/feature root children, no debug/test/cleartext/backup/shared UID. Seven exact Activity
  definitions, new OriginalScene3DManualActivity singleTop nonexported/no filter, only Launcher
  exported MAIN/LAUNCHER. All seven actual DEX class definitions.
- DEX checksum/header and independent class-data native declarations: all400 prior classes retained,
  499 total, old52 JNI method prototypes unchanged plus exact22 additive (74). Actual ELF64
  AArch64 dynamic symbol export74 same DEX JNI declaration set,4 PT_LOAD each16KiB, no WX, nonexec
  GNU_STACK, no TEXTREL/RPATH/RUNPATH; exact expected dependencies and actual
  eglSwapBuffers/eglQuerySurface/glBlitFramebuffer imports. No host test ABI leakage.
- Core255 entries =247 exact source files+8 fixed meta/lib/header/license; previous198 plus approved49
  extra, total1,642,051 source text bytes, exact Git blob/mode match. Only prior native build.sh
  and exports.map changed, approved source recipe; prior typed source/library/header/licenses and
  provenance unchanged. Source root local exact commit9b4612696167… and direct remote actual
  fetched13a0ebe8752a… both tree40ef0fbb5456….
- Separate actual A/B canonical extracted source dirs each exact247 Core source files, no symlinks
  or extras. Distinct output files both byte-identical shipped preview/Native Core/APK. Root actual
  completed two build runs verified output equality; independent verifier checks exact source and
  output bytes (file equality alone is not attestation of process invocation).

Final sanitized independent report in results/audit.json, no local directory paths or raw binary
dumps. No Android physical install, actual screen/FPS/performance proof or claim of other UI gates.
Previous/approved candidate parser regression test_audit.py 5/5, real old20 binary AXML/DEX52/ELF
+ typed24 and reviewed candidate A/B ELF74 exact. Synthetic scratch rejects XML wrong version/SDK/
backup/cleartext/export/truncation, ELF wrong machine/type/align/WX/size/headers/RPATH/truncation,
DEX checksum/endian/truncation, archive traversal/local name mutation. The test defaults refer to
existing Dot scratch release files (no build or download).
