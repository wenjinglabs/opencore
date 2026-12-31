# Reviewed finite-only production integration candidate (0.16, source gate)

After exact 0.15 source ZIP reproduction and explicit root approval, applied
`production-0.16.patch` to only `voxel-opt/native/finite_runtime.rs` and
`voxel-opt/release-audit/bundle.py`. The existing generic9 candidate bytes
(ac770d54…) unchanged. Old typed8 source and all old gameplay, renderer,
save, JNI and UI code untouched; no version bump, APK creation, user-device
installation or commit performed in this test step. The new immutable
table is active finite slot4 only. New activation initializes table from
validated same fixed original catalog; explicit same-policy reload retains
it and existing caller mesh revision invalidation; every build rechecks
identity. Reference fallback exact for odd capacity or >9 validated catalog.

## Actual production verification

Host toolchain Rust 1.97 optimized, JDK, llvmpipe GLES3:
- 36 Rust native tests passed, all existing Java/JNI typed inspector,
  typed viewer (real EGL), NMOD inspection, creative palette, VXS2 slot
  control and finite two-JVM regression passed. Includes stock conservation,
  real slate/amber placement/destruction, actual amber pixel, explicit
  reload, dirty/conflict/recovery errors, foreign/stale EGL generation,
  persisted save pair no refill, independent VXL1 and VXS2 bytes.
- Additional actual JNI full RGBA framebuffer differential against old
  frozen 0.15 host DSO, separate JVMs/private synthetic directories,
  same Java class and original fixture, all 68 ×160×120 RGBA8 pixels
  bit-identical (1,305,600 total pixels) and exact recorded VXL1, VXS2,
  NWP1 saves and finite info snapshots. No samples discarded; bytewise cmp
  of 5,445,036-byte output equals SHA256
  2f6d39552f0cc446f548200e27c6bcdd29cefd8b607e755dbf404c337299c6da.
  Includes original legacy, creative typed8 and finite9 actual play,
  slate and amber placement/destruction, save/reload/slot switch. This
  actual production differential is RGBA-only; isolated 90-frame
  earlier comparison also covers exact quantized depth24. No image,
  world or raw captures published.
- Reproducer: `JAVAC=<verified javac> ./run-production-parity.sh
  <frozen-0.15-host-dir> <new-host-dir> <nonexistent-out-dir>
  <new-host-dir>/include`. Both host dirs from
  `voxel-opt/finite-qa/run-host.sh` on their corresponding source pins.
  Only host-test helper, not packaged.

## ARM64 actual build and source dependency closure

NDK r27c API29 Rust static+JNI shared build and strip:
- Old frozen ARM DSO 678,704 B, SHA
  b92b4a9a3d676518b184d4003abace4a5da89976885f6bc6e18e1d71cb2958ae.
- New ARM DSO 681,376 B (+2,672 B, +0.394%), SHA
  b9a2934b70a1e9e319a27f9deca53986d0cf268069431970b77feeb3c1fba845.
  All four PT_LOAD alignment 0x4000; all 29 defined dynamic exports exactly
  identical to old. Existing active table +684 B once, caller Vec retained
  capacity identical incl 12 MiB checker stress. No extra renderer or DSO.
- Independently reconstructed allowlisted source-only directory from
  current committed source tree a731e40676eba7ba520ebc2b0b20089253c2fb8f
  plus exact two pending compile-source paths (finite_runtime.rs and
  finite-mesh-study/candidate.rs). 169 allowlisted source files, all
  byte-equal to working tree files. Only candidate.rs included from this
  study; existing unified-slot-game/faces.rs included. All 25 standalone
  typed dependency paths and bytes exactly equal to previous 0.15 Core ZIP.
  Building same native DSO from that isolated directory independently
  reproduced SHA b9a2934b… byte-for-byte. This is source-closure proof,
  not creation of a new final release ZIP or APK.

Compile source SHA:
- finite_runtime.rs 2d1bd25075194f1d41ce7ac54bbdf4a466ab1e0bd61e6a5d6e5bd87dffc15ae8
- unchanged typed_runtime.rs 38c4f88f69f77e7ea0ba1c932a734c80c413dc99faf2f74ffdf5edff9fcc158e
- candidate.rs ac770d54430f5215234cf025d67676797e80368066228ffe8b615a94db33b480
- bundle.py 611d48ab4298f0c5f6fae9f6a62564da2a7dd76e9a33811339f762d98d1171d4
- new actual host DSO 78167b668ec0e5b29eafe777e0cb858f09958d477b120fc39cc1f592d07dcded

The measured improvement is exact same-geometry median mesh rebuild CPU
on x86 host, not a whole-game FPS/phone ARM performance, thermal, power,
battery or every-frame tail guarantee. Full-frame colors preserve quality;
same save and gameplay behavior. No physical Android installation tested.
