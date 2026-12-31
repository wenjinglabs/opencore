# OpenCore original voxel preview 0.1.0

**A first playable engineering slice, not Minecraft or a modpack runner.**
Original finite 32×24×32 voxel world, simple original block colors, procedural
terrain/trees, first-person camera with collision/gravity/jump, 5-cell ray
interaction (remove/place), bounded versioned crash-safe private save/load.
No original Minecraft code, game assets, sounds, textures, world data,
network, old Java game engine, or external content downloads.

The world, mesh, camera/physics, ray traversal, serialization/CRC validation
and GLES3 commands are Rust. Java is a thin Android Activity and GLSurfaceView
for lifecycle, input snapshots and atomic app-private file IO; JNI C is a
narrow transport bridge, not a game engine. This first test uses OpenGL ES 3,
**not Vulkan**; no claim it is the final optimal render path.

## Build/test on Android
Separate package `io.opencore.voxelpreview`, minSdk29 target35, landscape
singleTask, OpenGL ES 3 required, zero permissions. Tested APK was privately
delivered, not committed or released; a new private test key is needed if
the previous one is lost. Use pinned official tooling from
`../phone-bench/tools/provision-linux.py` and `toolchain-lock.json`.

```sh
export TOOLS=/path/to/verified/tools
export RUSTC="$TOOLS/rust/bin/rustc"
export NDK="$TOOLS/sdk/ndk"
native/build.sh /tmp/voxel-native
export NATIVE_SO=/tmp/voxel-native/libvoxelpreview.so
export KEYSTORE=/private/voxel-preview-test.p12
# Set BENCH_KS_PASS securely in environment; never commit it or key.
./package.sh
```

Open the app; hold directions, drag view, jump, aim crosshair and tap
remove/place. Save world blocks locally or load; camera and player state
reset on explicit load. A successful context recreation preserves live
in-memory world and camera; one automatic startup load only per process.
Invalid existing saves disable automatic overwrite; manual save may
replace after warning. Pause clears held input and queues a best-effort
bounded snapshot. CRC detects corruption, not a cryptographic security
guarantee; no external original save is opened.

## Evidence
- World: seed deterministic, spawn clearing, edit revision, exact exposed
  faces/winding; 24,576 B block storage and 12,304 B save. Generated seed
  0x31415926 exposed 3,992 faces (23,952 vertices) in a host fixture.
- Game: gravity and AABB collision/slide, jump, 5-cell DDA, robust ray
  edits and safe respawn on load. 100,000 randomized control steps, 389
  save/load checks. Independently 9 world +15 game tests (20 distinct),
  exposed face set/diagonal/orientation, 12,304 truncation offsets, CRC
  corruption, bad blocks, camera and collision/ray edge cases.
- Renderer: actual software Mesa EGL/GLES3.2 pbuffer first-person image
  (3,371 of 4,096 non-sky pixels), depth/cull, revision buffer reuse,
  yaw changes image without changing mesh. Integrated actual C ABI
  test creates two EGL contexts and verifies exact frame after recreation
  with preserved world/view, save and corrupt-load rejection. This is
  **host renderer execution**, not physical ARM GPU performance.
- JNI: host C ABI malformed buffers and no-GL context rejection, real
  host HotSpot `-Xcheck:jni` save/load transport, no actual Android ART.
  Java/DEX/manifest and input hold/release/diagonal/action pulse tests pass.
- APK SHA256 `62ffcf932561a94f32bd005f83d189a82fa0c23c2a49f2686ecf841e796d4d48`,
  377,447 B. Native lib SHA256
  `eaa1b760d9d9c4f8a8849d85e92ee1189811a2318d4a5a099ec181bab6a6418c`.
  Signature verified, one AArch64 lib (five exact JNI exports), four ELF
  PT_LOAD p_align 0x4000 and 16KiB zip alignment. No Android real install,
  controls/display/save runtime or sustained performance verification yet.

## Next
Integrate with launcher preview only after actual phone interaction works;
add bounded chunk streaming, indexed/greedy mesh measured against exact
exposed-face oracle, Vulkan experiment after a comparable rendering scene,
playable original recipe/event and save-reload pilot. Current worst-case
checkerboard 442,368 nonindexed vertices, ~10.6 MB live payload (~12.6 MB
capacity), not device total RSS. Optimize that peak with explicit validation
rather than lower draw distance or omit exposed faces. No claim of Java mod
compatibility, actual game FPS, power/heat or FCL comparison.
