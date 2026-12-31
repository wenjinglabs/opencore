# Original Rust voxel launcher preview 0.6.0

Adds [non-destructive VXL1 backup export and inspection](android/WORLD-BACKUP.md).
Export existing committed or current in-memory original world to a manually
chosen document; inspect external backups with exact bounded length, header,
CRC and state validation. No restore/import mutation, automatic sync, save
deletion, or private slot replacement. Picker handoff and cancellation do not
trigger a private autosave as a side effect. Manual game save remains the
existing mechanism. No new runtime, renderer or save-format changes.

Verified private APK `OpenCoreVoxelPreview-0.6.0-arm64.apk`: 434,791 B,
SHA-256 `6ea4c720093e9e88619bcaa86e2c7d2f19795b36c91c8e9db03bfdf94d784f8d`.
VersionCode6, same package/cert
`d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6`,
ARM64, API29+/target35, only launcher exported, no permissions, signature
and 16KiB ELF/ZIP alignment passed, same native library as 0.3–0.5.

72 actual-native-fixture backup checks and independent 24,989 parser,
387,535 picker/cancel/symlink checks passed. Also 13,783 pacing, 690 timing,
99 exit checks and input/stats contracts. Independent source fixtures
`android/tests/BackupIndependentFixture.rs`,
`BackupIndependentOracle.java`, `BackupGateOracle.java` are reproducible
host tests; generated VXL fixture files not committed. Build checked Java/D8/
APK/manifest. Physical Android provider/chooser/process death not tested;
restore remains intentionally unavailable.
