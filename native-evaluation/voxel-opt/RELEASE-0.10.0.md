# Original Rust voxel launcher preview 0.10.0

Adds [read-only NMOD1 declarative original mod package inspection and
sample export](android/NMOD-INSPECTOR.md) to the existing Rust launcher.
The same native library validates the exact bounded single-file manifest,
registry-v2 state declarations, item/recipe limits, dependencies and
canonical SHA-256 fingerprints. A missing dependency fails without network
resolution. Does not execute Java/external code, install packages, apply
recipes to live gameplay, or modify saved worlds. The optional original
example is manually exported; no copyrighted mod assets.

Verified private APK `OpenCoreVoxelPreview-0.10.0-arm64.apk` 610,919 B,
SHA-256 `f6b13e9a1fe4c98151e40d873898aafe2646320c7d387e9271376449a3b515ba`.
Native library SHA-256
`219bb9b26f16c2ad7c56a12b8e4c92005ba433fc49b839716d3aa405e84e98bf`.
Same original signer `d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6`,
versionCode10, API29+/target35, ARM64 13 JNI exports, only launcher
exported/game and viewer internal, 16KiB ZIP and all4 ELF LOAD, no Android
permissions. Same Rust engine, no additional runtime library/provider.
Stripped native code/data +131,608 B (+34.03% vs0.9, 128.5 KiB absolute);
not an application PSS or runtime memory gain. No retained manifest after
inspection.

24 integrated native checks, actual Java/JNI/EGL suite retained, new real
NMOD1 JNI exact example fingerprints, 65,536-byte accepted / larger rejects,
512 parallel inspections and same VXL bytes, 2,668 actual production Java
report assertions, prior viewer/inspector/backup/pacer/frame/exit/input/stats
contracts pass. Independent reviewer host and APK audit, no physical phone
install/presentation/power claims. Example manifest is original content.
