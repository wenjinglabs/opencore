# Original creative material palette, same native finite game

Narrow player-control addition, not an inventory, resource system, Minecraft
block behavior, mod adaptation or a second game engine. The six existing
original opaque full-cube IDs are selected explicitly. No new block ID, no
texture/model import, and no changed collision/raycast, movement, action
priority, renderer, world layout or VXL file format.

- Rust `Game` owns a private u8 selected material, default 1 on new
  process/Game. Valid IDs are 1..6 (world's authoritative MAX_BLOCK);
  invalid negative, 0, >6 and large integers fail before any cast.
- Selection is process-only, retained when a world is loaded or EGL/Activity
  recreated within the process. It is not stored in VXL or preferences.
  Selection alone does not touch world cells, revisions, meshes, inventory,
  camera or save bytes. Only the existing successful normal place pulse
  writes that selected ID. Remove priority, no-hit and overlapping-player
  rejection remain unchanged.
- JNI `MainActivity.nativeSetMaterial(int)->boolean` and
  `nativeGetMaterial()->int` are only valid on the initialized game GL
  thread (renderer thread-local slot + exact current EGL display/context
  pair captured on successful game surface creation; clear on failed/new
  generation). A different current context on the same thread fails.
  Getter 0 / setter false if inactive/error. No additional EGL query,
  lock, branch, allocation, or material selection per gameplay frame except
  reading the selected byte where the successful place operation already
  occurs. Existing mutex serializes this control with frame/other state.
- UI must query actual native selection on context recreation and preserved
  surface re-entry; update displayed selection only on successful native
  confirmation. It is never an instruction to place or alter a block.

Palette order is original `world.rs` base colors (directional face shading
preserved): 1 grass-like green, 2 dirt brown, 3 stone gray, 4 sand ochre,
5 wood brown, 6 leaf green. All are equivalent original opaque cubes for
physics/rendering, not Minecraft textures or properties.

## Exact default behavior gate

```sh
RUSTC=/path/to/rustc ./run.sh /tmp/material-replay
```

Baseline is immutable 0.10 game source from commit
`f2e32e92c27c1ae0f3841bca155c3fb60f4ab548`. Script retrieves that file with
`git show`, uses same current world module (only MAX_BLOCK visibility changed)
and compiles both exact game files as Rust modules. No copied edited baseline.
100,000 deterministic steps across eight seeds, randomized movement/look/
action/dt (including invalid controls), directed placements/removals, periodic
world replace/reload. Every step agrees bitwise on private vertical speed,
position, yaw/pitch, view-projection, every voxel and revision/chunk revision;
1,672 exact serialized VXL comparisons, 2,887 successful place and 6,824
successful remove edits. Six selected IDs and 54 invalid values checked
directly, invalid/save/reload/no-hit/player-overlap/remove-priority exact.
Host Game struct 96→104 bytes due alignment, not process memory. See
`replay.txt`.

## Actual JNI / EGL and ARM64 checks

```sh
RUSTC=/path/to/rustc NDK=/path/to/ndk JAVAC=/path/to/javac \
  ../typed-inspector-qa/run-host.sh /tmp/material-jni
```

This builds actual production JNI native code with the test-only host EGL
helper and exercises JDK -Xcheck:jni. Independent Java VXL fixture and CRC
oracle verify all six exact placed IDs, selection-only and invalid save bytes,
54 invalid IDs, remove priority, exact reload, default 1, both original and
experimental packed renderer paths, wrong-thread, different unshared EGL context and no-context/failed initialization
rejection, EGL recreation preserves current selection, old save restored exactly.
Existing Rust/NMOD1/typed inspector and typed viewer gates rerun. No
Android test-only helper shipped. See `host-jni.txt`.

Official Rust1.97/NDK r27c API29 ARM64 stripped library 521,432 B versus
0.10 518,368 B (+3,064 B/+0.591%), 15 JNI-only exports retaining all prior
ones, 4 LOAD 16KiB and unchanged system libraries. See `android-elf.txt`.

No physical phone performance, power, end-to-end compatibility or FPS
comparison is claimed by host correctness or cross-compilation.
