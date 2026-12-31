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
