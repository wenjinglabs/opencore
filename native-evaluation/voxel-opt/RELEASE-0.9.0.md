# Original Rust voxel launcher preview 0.9.0

Adds a [read-only 3D MCSR typed section viewer](android/TYPED-VIEWER.md)
inside the same original Rust/GLES engine. User selects a precisely bounded
MCSR v1 file and explicitly opens a preview only after native validation.
Original abstract colors, known UNIT quads, unknown boundary faces deferred
and unsupported shapes rejected. No fake Minecraft textures or geometry,
no live world import, no VXL1/save mutation. Empty known geometry is
truthfully shown as an empty/deferred view. Nonexported viewer Activity,
draw-on-demand orbit/zoom, bounded transient payload and GL-thread context
release, not a second gameplay engine. Existing launcher/menu/game, manual
backup and local reporting remain.

Verified private APK `OpenCoreVoxelPreview-0.9.0-arm64.apk` 479,847 B,
SHA-256 `48b04ebea6df93a171b5209f0e16d39bb77bdbaf55f53fd192a9fc11520f6526`.
Native library SHA-256
`4446133e186f498bc9896ca3430985ff2052cb71d3606913974ca24d6f9b72f0`.
Same public cert `d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6`,
versionCode9, API29+/target35, only launcher exported, game/viewer internal,
no permissions; ARM64, 12 JNI exports (seven game + inspector + four viewer),
no staged C ABI globals. Signed APK and ZIP/ELF 16KiB alignments verified.
Native size 386,760 B, +9,200 B over 0.8 (2.44%). Worst bounded viewer
vertex payload 3,538,944 logical bytes during building/upload, not PSS or
driver memory; no retained game state in viewer.

Verified actual integrated Java/JNI/EGL pbuffer, same camera output,
zoom/context recreation/other thread isolation, wrong context/unsupported
rejects and original VXL bytes unchanged. Native source oracle 70 EGL frames
and 1,344,000 RGBA/quantized depth pixels exact vs independent baseline.
Additional independent 1,782,000 exact UNIT vertices and 15 lifecycle
frames/537,600 pixels rerun by root. All previous 17 native and Java input/
stats/exit/timing/pacer/backup/inspector tests pass; viewer host pure36 and
additional integrated gate41 assertions. Independent reviewer APK/manifest
audit passed. Actual phone installation, Android lifecycle, sustained
FPS/power and in-place upgrade remain unverified.
