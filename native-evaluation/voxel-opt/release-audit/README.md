# Signed preview release gate

`package.sh` now invokes `audit.py` before moving its signed APK or audit
metadata to the output. This is a narrow policy for the original offline
ARM64 preview, not a general-purpose APK scanner, security guarantee,
reproducible compiler proof or physical Android install test.

The gate verifies APK signature and the supplied SHA-256 signer pin,
16 KiB ZIP native-library alignment, exact allowlisted entries and native
bytes, ZIP CRC and bounded sizes, binary manifest package/version/SDK,
GLES3, zero permissions, no backup/cleartext/debuggable/test-only/shared UID, only the known
launcher exported, internal activities matching the source manifest,
ELF64 AArch64 DSO, 16 KiB PT_LOAD, no writable-executable load, non-executable
stack, no text relocation/search path, current bounded native dependency
set and exact defined global FUNC DEFAULT JNI export set matching the checked source
map. Changes to dependencies, assets, permissions or components require
deliberate policy review, not widening the allowlist automatically.

`audit.json` records exact artifact/native hashes, sizes, public signer
digest and checked binary properties. It does not store or require access
to the private signer and explicitly leaves physical installation untested.
No credentials in JSON. A build gate failure leaves the previous APK intact. Check the audit SHA against
the actual APK if an output filesystem failure interrupts publication; a
set of separate output files is not itself transactional. The gate is not
a content/secret scanner for DEX or license files.

Reproduce on an existing signed APK (no private key needed):

    python3 -B audit.py --apk <signed.apk> --native <linked.so> \
        --tools <verified Android toolchain directory> --signer <public SHA256>
    python3 -B test_audit.py

Tests cover policy mutations for manifest, ELF, ZIP entry allowlist,
mismatched/unaligned native data. 0.11.0 exact signed artifact and separate
repackaging smoke were checked; no Android runtime/FPS assertion.

## Source-pinned native-core bundle

`bundle.py` packages a verified preview JNI library from the exact signed
APK and the separate previously verified typed-control C library (same
project, not another game engine). It checks the release audit hash, exact
local Git tree against the already verified remote tree, full source
commit IDs, explicit previous archive SHA-256, matching standalone typed
library hash and byte-identical standalone compilation source before reuse.
If those sources changed, rebuild the standalone library instead of
silently reusing it. The source allowlist contains only known library /
prototype directories, text source and the original NMOD demo, not
arbitrary checkout contents. No signer, private test input, world or official
MC binary included. Review source before publication; the allowlist isn't
a secret scanner. Uses deterministic ZIP timestamps/ordering and a unique
staging file, CRC and exact library hashes, publish without overwrite.

Example:

    python3 -B bundle.py --repo <checkout> --apk <verified APK> \
      --native <linked library> --audit <audit.json> \
      --previous-core <previous verified Core ZIP> \
      --previous-core-sha256 <pinned archive SHA256> \
      --source-commit <full local git commit> \
      --remote-commit <verified GitHub commit> --tree <matching tree SHA> \
      --out <new OpenCoreNativeCore-version-arm64.zip>

The GitHub commit and tree must be verified separately by the authorized
publication step; the tool does not query GitHub or infer them. 0.11 exact
artifact used for a positive test: two independent ZIP builds with equal
SHA-256 and source count 87; negative tests refused an existing output,
incorrect source tree and incorrect previous Core archive pin. The new
ZIP in that test is not substituted for the prior delivered artifact.
