# Android ARM64 preview 0.4.0

This update adds [local frame timing and manual performance/feedback export](android/FRAME-DIAGNOSTICS.md) to the original finite Rust voxel preview.
It uses the same verified native JNI library as 0.3.0; no renderer or gameplay
changes. It is not a complete Minecraft client or Java modpack launcher.

- Separate sampled callback work CPU, callback wall, and adjacent callback
  interval P50/P95/P99, bounded 128-sample buffer, one-in-four sampling,
  publication at most once/second. Epoch reset for invalid size, pause,
  focus and path/load/save changes. These are callback metrics, not displayed
  FPS, GPU time, sustained power or a comparison against FCL.
- Optional performance/feedback JSON through manual Android document export:
  model/API and categorical thermal status optional; separately optional
  single process PSS, Java and native allocation readings (do not sum);
  1000 UTF-16 character feedback and 16 KiB report limits. No automated
  networking or server deployment. Existing local exit diagnosis maintained.

## Verified private build

`OpenCoreVoxelPreview-0.4.0-arm64.apk` (418,407 bytes), SHA-256
`e96731a9f6a4a91ff2629491d0cdd80bcbc8f5b9b2badad4da6436ed19c42b6a`.
Embedded JNI library SHA-256
`1b3f1404f24be17d4f082c05169540aaf9ef89aa42e4a3abd3c7039d7f63dc20`.
APK cert digest `d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6`,
same package and signer as previous preview, versionCode4, Android API29+
target35, ARM64, v3 signing, ZIP and four ELF PT_LOAD 16 KiB alignment
verified; APK declares no permissions. DEX is updated (63,668 bytes,
FrameTiming class present); ziparchive CRC valid.

Actual host tests: 688 sampling/ring/quantile/reset/invalid-data checks,
independent 140,790 ring checks and 31 reset windows, 99 exit diagnostics,
original input and stats contracts; Java/D8/AAPT packaging passed. No
physical Android install, measured phone overhead, GPU time, thermal
effect or performance improvement claim.
