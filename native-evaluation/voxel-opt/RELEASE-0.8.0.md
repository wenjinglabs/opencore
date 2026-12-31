# Original Rust voxel launcher preview 0.8.0

Adds [read-only MCSR v1 typed-section inspection](android/TYPED-INSPECTOR.md)
to the existing launcher. The actual unified safe Rust section core is
linked into the same JNI library, not a second gameplay engine and not the
standalone staged C control handle table. No live world replacement.

Select an exact 4,120-byte MCSR v1 file. The native inspector uses an
ephemeral bounded core, validates CRC/registry/origin, returns exact state
counts and an independently checked 72-state histogram. Supported cube
geometry reports known unit quads and deferred boundary faces separately;
unsupported states remain data and report an error rather than being replaced
with air or ordinary blocks. No Minecraft world or modpack import/launch,
no VXL1 or gameplay state mutation, no network. All prior preview launcher,
pacing, backup, and local diagnostic options remain.

Verified private APK `OpenCoreVoxelPreview-0.8.0-arm64.apk` 471,655 B,
SHA-256 `1bdfa4df7c9c1be3f44c75eb1a4f857d38283163a1e4aafb8653ef37ddd5b166`.
Native library SHA-256
`86e99f26f7eec9c0b31c9e328a9bdd4393ff2daa541df1b3a081ecada4a96906`.
Same package, signer v3
`d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6`,
versionCode8, API29+/target35, only launcher exported, zero permissions,
16KiB ZIP/four ELF LOADs, seven prior game JNI + one inspector export only;
no tc_* staged control global symbols. Native artifact +18,032 bytes
relative to 0.7 (about 5%); no physical PSS or speed impact measured.

17 integrated native tests, all prior Java tests, real JDK JNI with
-Xcheck:jni, 80 Rust report vectors and 360 Java consistency/rejection
assertions, independent 481,494 JNI assertions pass; original game save
byte-for-byte unchanged. Actual ARM64 cross-link and signer verified by
root/reviewer. Physical phone install/UI/provider/presentation not tested.
