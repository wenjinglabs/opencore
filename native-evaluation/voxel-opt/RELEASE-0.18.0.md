# 0.18.0 offline original streaming benchmark plan

Source: [4d30d468](https://github.com/wenjinglabs/opencore/commit/4d30d468a13c92db70e72ea8d140757af7c556c6), tree 5a40a3228510170ef25b0b036e375268012bae1e. Candidate branch only.

| Artifact | Bytes | SHA-256 |
|---|---:|---|
| OpenCoreVoxelPreview-0.18.0-arm64.apk | 971367 | 144fc10f6d7ef33284e95aeaa85723d6094ac314b8058723e46c3395725c86fa |
| OpenCoreNativeCore-0.18.0-arm64.zip | 1049153 | 75bfee372ce7f616260b24e9fc5b0db7540cdaa8ce4781094d74adc47f3f3b1a |
| Shipped single JNI preview .so | 797056 | 7e1f7a2db0c2b7819d79a478b1fbecec8cb72b7192c3b4d53765bc1f268a9905 |

Version code 18, name 0.18.0, ARM64 API29+, target35, same test signer,
16 KiB load and ZIP alignment, zero permissions. One exported launcher and
four internal activities. The same 37 JNI exports and exact native bytes as
0.17; the separate reusable typed C ABI in Core remains byte-identical.
Core ZIP contains 180 exact native source files; both isolated canonical
extracted-source rebuilds match the shipped native library byte-for-byte.
No APK installation or execution on a physical device verified.

## Explicit offline plan and feedback

Existing original finite creative, typed worlds, finite-stock crafting
and read-only one-Y-layer 3×3 roaming remain unchanged. The launcher
can explicitly select a local document via Android SAF, read at most 16 KiB
of validated versioned JSON, show a preview, and start a separate fresh
read-only original native streaming session. The bounded fixed 20 ms
simulation steps allow defined walk/look/idle/window-shift/teleport actions
only, never executable code. Maximum simulated/session route is 120 s;
setup has a separate monotonic 15 s bound, cancellation/resize/invalid
state/session retirement are checked. No persisted URI, existing world
access/write, hidden test start, code update or network permission.
A selected document provider may itself synchronize the document.
User may manually copy the report. Separate schema and offline triage
keep invalid or incomplete runs distinct from successful results.
The Worker source has a prospective exact replay gate; no endpoint has
been deployed or automatic report upload enabled.

## Verification

- Full previous 36 + 31 Rust host suites, original finite two-process
  durable pair and typed/creative viewers, 14,696 streaming JNI/EGL
  assertions, existing 143 + 103 route and 25 slot gate assertions.
- Production-path 79 SAF/one-use/session tests and 37 actual canonical
  JDK/JNI/EGL checks with two exact fresh pixel traces, plus explicit
  finish/cancel, resize/context-loss and retirement checks.
- All fixed-slot, typed, finite and diagnostics regressions rerun;
  32 self-contained offline triage test groups. Separately reviewed
  local Worker 7 suites, 2,479 replay and 1,113 snapshot parity cases.
- Independent exact APK signature/ABI/activity checks, no network
  permission; two canonical native rebuilds.

This is an installable signed original Rust-engine test APK, not the
Minecraft Java client and not an arbitrary Java-modpack launcher. This
release integrates the offline benchmark, not the new experimental 3D
owner, 3D meshing, durable streaming edits or scheduled snapshot code.
Actual ARM64 phone performance, energy, physical memory, Android
lifecycle and FCL comparison remain unverified.
