# OpenCore ARM64 original voxel launcher preview 0.5.0

A lightweight first-launch menu, explicitly for the existing finite original
Rust world, not a full Minecraft or Java modpack launcher. The game activity
and Rust renderer start only after the user chooses the world; returning to
the menu uses the existing pause/save lifecycle. No new-world deletion or
reset is introduced. Existing world storage and native JNI library are unchanged.

See [launcher and callback pacing](android/LAUNCHER-PACING.md): only the menu
is exported as MAIN/LAUNCHER; internal game activity. Continuous is the
default. Explicit 30/60 rendering callback target options avoid catch-up bursts
and pause/focus loss, separate diagnostic windows by selected target. No
automatic screen-resolution/quality change or presented FPS claim.
Rapid same-action taps can coalesce under existing pulse input semantics,
especially with an opt-in lower callback rate.

## Verified private artifact

`OpenCoreVoxelPreview-0.5.0-arm64.apk` (434,791 bytes), SHA-256
`ea0f93280f6aabcc0ce4a7a15b61734a6534f01e640a1a69c1784058be974013`.
VersionCode5, same package and public certificate as previous previews
`d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6`.
Launchable `io.opencore.voxelpreview.LauncherActivity`, API29+/target35,
ARM64, zero declared permission, signature/16 KiB ZIP and four ELF PT_LOAD
alignments validated. The same native component SHA-256
`1b3f1404f24be17d4f082c05169540aaf9ef89aa42e4a3abd3c7039d7f63dc20`
is used by 0.3.0–0.5.0.

13,783 pacing checks, 690 frame timing checks, 99 exit checks, input and
logical stats contracts, Java/D8/AAPT packaging passed. Independent pacing
oracle 2,358,420 checks covers 24–240 Hz synthetic refresh, skipped/jittered
callbacks, duplicate timestamps, backward resets and cap bounds. The
source-only oracle is under `android/tests/PacingIndependentOracle.java`.
No physical Android launch/GL lifecycle, display frame pacing, actual
thermals or power measurements.
