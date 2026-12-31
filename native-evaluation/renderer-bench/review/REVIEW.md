# Independent offline renderer APK review

Goal: package the two previously shipped Android ARM64 CLI mechanism probes
in a self-contained Android Activity. No full Minecraft workload, GPU or
game assets. Keep A/B Padding and A/B/C Sides fixture/output parity; do not
replace their algorithms with guessed simplified implementations.

## Required invariants
- Distinct package from prior Adaptive Bench; no Internet or runtime install,
  storage, device ID or background-service permissions. No hidden report upload.
  Native code embedded at build as the app's normal signed library only. No
  subprocess, downloaded executable, global stdout interception, source/fixture
  files supplied by external path, or dynamic loading besides own packaged JNI.
- One worker, one JNI suite invocation, fixed two profile values, no concurrent
  timing contamination, no UI work in timing, no cross-session circuit state.
  Either complete valid report with all rows or explicit failure/no valid data;
  catch native error at ABI boundary; no unwind into C. Bounded UTF-8 transport
  and free the native report exactly once even when JNI alloc fails.
- Cancellation/lifecycle: when native lacks cooperative cancel, say clearly
  that it completes in background and result is discarded/invalid if interrupted;
  do not unlock a new run prematurely. onPause during busy invalidates (screen
  off, switching apps/permissions, rotation conservatively treated interrupted).
  Recreate safely without Activity ownership leak. Report valid means structural
  consistency + completed in foreground, not device attestation or thermal pass.
  Thermal status available only as OS-reported ordinal, not temperature/power.
- Export JSON, copy or share only via explicit user UI; no implicit persistence/
  transfer. Clipboard/export errors do not claim success. No raw device IDs,
  tokens, unnecessary file/path or fabricated actual world claims.
- Padding expected 7680 oracle cases, 61440000 oracle cells each variant; 12
  cases, quick 192 fills and 6 AB/BA samples, full 1024 fills and 12 samples.
  Original pinned A/B blob IDs and per-scene digest must match shipped validator;
  each sample positive thread CPU, no nanosecond overflow; serial sum CPU <=
  (native elapsed wall milliseconds +1)*1e6. Synthetic 8000-cell fill timing only.
- Sides original three branches (not rejected later 4-way adaptation). Exact
  oracle mask/view/every counts and 14000 extra mixed fixtures; quick 32*2000
  queries/sample and 6 permutations (42 rows); full 256*2000 and 24 rounds (168).
  Preserve seven profile order, round IDs, checksums, callbacks, every schedule
  and deterministic fixture checksums from the committed old host artifacts.
  No FPS/energy inference or change default renderer.
- Signed artifact: AArch64 Android API29+, 16KiB page-compatible ZIP and ELF
  PT_LOAD, no W+X/executable stack, primary JNI export only; release package
  contains normal resource/dex/JNI and necessary licensing notices, no actual
  source input, benchmark data, secrets, extra ABI, process binaries or assets.
  Test signing identity is distinct and not assumed persistent across resets.

## Final acceptance
App quick deliberately selects the existing *earlier* 16-cycle/6-round Sides
fixture (32,000 queries per arm), distinct from the distributed CLI ZIP
32-cycle quick. This is exact legacy reference-data parity, not identical
ZIP workload. Full remains 256-cycle/24-round. Both validators use corresponding
reference fixture hashes, counts, order and timings. Native adaptation diff
was only CLI input/output, path wiring, fixed profiles, exception handling and
checked clock arithmetic. Found and corrected mismatched Sides UI required
fields (upstream, harness_sha256, elapsed_wall_ms); final validation binds
these to native data. One JNI call per worker suite, no executable/network
subprocess; user foreground loss marks result invalid, bounded computation
finishes before allowing new test. No physical ARM measurements yet.

Independent check_ui.py extracted actual pure Java verification methods and
created synthetic/host reference structures with Android labels deliberately
set only for validator testing. Four valid quick/full cases accepted and 58
mutations rejected (digest/order/query/timing/missing row/profile/architecture/
extra key/elapsed wall). This tests logic, not Android framework or handset.

APK SHA-256 93293b12d5d301e4b56827fe8eaecb3dbcfacf659e025afec79b0dec566f4f7d.
apksigner v3 verified for API29+, one independent test signer (default v2
result not used on min API29), package io.opencore.rendererbench 0.1.0.
aapt dump permissions reports only package line; no permissions.
APK ZIP contains manifest/resources/dex/only ARM64 JNI/6 license notices.
16 KiB zipalign succeeds; extracted ELF64 AArch64 has all four PT_LOAD
0x4000, no executable stack or W+X, only Android system libraries
liblog/libdl/libm/libc and public JNI nativeRun. Frozen Java/native binary
timestamps predate APK. No blocker for delivering as offline test tool.
