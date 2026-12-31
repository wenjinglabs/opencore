# Independent voxel slice headless checks

Run from the Dot cloud development workspace:

```
voxel-slice/qa/run.sh
voxel-slice/qa/run_jni.sh
```

The standalone Rust suites include exact source files under `../native`.
The 9 world tests and 15 game tests include 20 distinct tests (the four
world-module tests are included in both binaries). Independent additional
tests verify exposed-quad *sets*, triangle winding and exact diagonals
rather than counts alone, random edits, deterministic terrain bytes,
invalid block IDs, all save truncation lengths and corruption, an
independent table CRC, replacement spawn/reset, collisions/strafing/jump
and ceiling, world boundaries, camera projections, two ray axes/reach and
4,500 randomized bounded/nonfinite control steps.

The host JVM `-Xcheck:jni` compiles the actual JNI bridge and links the
actual Rust source against the installed desktop GLES library. It tests
native save/load without creating any GL context: exact round trips,
CRC-correct edits, invalid input preserves the old world, and not-ready
frame leaves the world unchanged.

Adversarial 32×24×32 checkerboard: 12,288 isolated solids, 442,368
nonindexed vertices, 10,616,832 bytes of vertex payload and 12,582,912 bytes
of actual host Vec capacity. This is **not RSS** and not a typical terrain
scene; repeated editing can retain high-water scratch capacity. A future
memory optimization should measure packed/indexed geometry or greedy
meshing against the exact exposed-surface oracle.

These are headless x86_64 correctness checks. They do not install the APK,
exercise Android lifecycle/user gestures/GPU rendering or measure actual
phone FPS, native memory footprint or power. EGL/render smoke tests are
separate. No networking, game assets or private files are used.
