# Android ARM64 preview 0.3.0

Original finite Rust voxel game/update to preview 0.2.0, not a full Minecraft
client or an arbitrary Java modpack launcher.

- Same package and test certificate as 0.1/0.2; versionCode 3, min API 29,
  target API 35, ARM64 only. Source package and save compatibility preserved.
- Experimental packed renderer remains explicitly opt-in. Its chunk scan now
  specializes safe row traversal, producing byte-identical packed geometry.
  See [mesh-scanning experiment](mesh-scan-qa/README.md) for full paired host
  CPU results and two observed P99 regressions. No mobile FPS/power claim.
- [Local exit diagnosis](android/EXIT-DIAGNOSTICS.md): conservative Android
  process-exit categorization, bounded private retained report, manual export
  or clear; no automatic networking.
- Updated packaging enforces explicitly pinned signer, versioned artifact
  name, and verification before publication.

## Verified Android artifact (private test delivery)

`OpenCoreVoxelPreview-0.3.0-arm64.apk` (418,407 bytes),
SHA-256 `daed1d5558b98311136d948c284aa79b34596407a7cedea189477a1f41193a65`.
JNI library SHA-256
`1b3f1404f24be17d4f082c05169540aaf9ef89aa42e4a3abd3c7039d7f63dc20`.
Same certificate SHA-256 as the previous delivered preview:
`d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6`.
Signature verification and ZIP alignment check passed; all four ELF PT_LOAD
segments align to 16 KiB. No Android permissions. Official pinned Rust 1.97,
Android NDK r27c and SDK35, source-only repository; no APK or key committed.

Independent actual repository build: 14 Rust core tests; Android Java input
and stats contract tests pass; 99 exit policy/correlation/persistence/privacy
assertions pass. These are host-side tests and ARM64 cross-build, not physical
device install, GPU performance or actual Android crash classification.
