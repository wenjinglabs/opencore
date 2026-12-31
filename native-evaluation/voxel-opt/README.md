# Original voxel preview 0.2.0 — optional compact chunk renderer

Same original 32×24×32 finite world, game controls, save format and Android
package as [0.1.0](../voxel-slice/README.md). It is not infinite streaming,
Vulkan, Minecraft or a Java modpack engine. This step introduces four 16×24×16
X/Z render chunks, chunk-local dirty tracking and an **opt-in experimental**
mesh algorithm alongside the original path in the same Rust engine.
No second game runtime, no external assets or network.

## Implementation
- Each successful change invalidates its own chunk and the touching
  face-neighbor chunks only at x/z inner boundaries. Corner edits may touch
  three chunks, not the diagonal. Invalid/no-op edits do not rebuild.
  Load resets revisions and explicitly invalidates all cached meshes. Original
  world save bytes and gameplay preserved.
- Greedy coplanar rectangle merge only for matching solid ID and face normal,
  with exact exposed-face coverage and original per-face palette. Neighbor
  blocks across seams are checked. Each vertex: xyz integer byte + palette/
  face index, 4 bytes instead of six f32 (24 B). No index buffer: with four-byte
  vertices, six nonindexed vertices are 24 B per quad, cheaper than four
  vertices plus six u32 indices (40 B). Same GLES3 shaders use uniform exact
  original CPU palette. One VBO/VAO per chunk, upload only changed revision.
- Native mode switch on GL owner thread destroys prior GL resources and frees
  old CPU mesh buffers once new renderer initializes; no both-mesh retention.
  Same CPU world/player/camera. Process startup defaults original baseline;
  explicit test opt-in only, can turn off. Context recreation keeps mode and
  game state; load invalidates baseline and packed revisions.
- UI samples local packed vertex count/active CPU bytes/retained capacity/
  cumulative and last-frame rebuilt chunks at most once per second. They
  are logical CPU mesh counts, not GPU physical memory, PSS, FPS, or power.

## Measured host results (not phone)

| Fixture | Original vertex bytes | Packed vertex bytes |
|---|---:|---:|
| Seed 0x31415926 terrain | 574,848 | 25,392 (−95.58%) |
| Seed 2 terrain | 584,064 | 24,648 |
| Extreme checkerboard | 10,616,832 | 1,769,472 (−83.33%) |
| Fully solid world | 737,280 | 384 |

Independent aggregate retained Vec capacity across **all four** cached chunks
on five normal test seeds is 30,720–36,864 B vs original 786,432 B
(95.3–96.1% less). Checkerboard capacity 12,582,912→3,145,728 B (−75%).
The single-chunk scratch profile in mesh-qa is not total retained memory.
Host paired benchmark seed91: repeated interior edit time −62.7% (8/8),
seam −35.6% (6/8), double seam corner −1.7% (4/8, no robust win). Other
seed full terrain rebuild ~108→200 μs, slower; one dirty chunk ~45 μs.
Empty full rebuild also slower. No global claim of higher speed.

## Correctness gate and the reason for the opt-in toggle

120,000 randomized operations, 120 exact save+baseline mesh checkpoints
equal, dirty revisions exhaustively validated at boundaries. Independent
unit-face expansion of greedy rectangles equals original exposed surface,
material and normals across 12 scenes, exact f32 palette, plus random
and targeted edits. Actual software Mesa GLES3 initial 5 views at
160×120: 95,998/96,000 pixel colors identical, coverage masks equal, two
adjacent face-edge shade choices. **Expanded 29-view test** at 320×240:
2,227,180/2,227,200 exact pixels, 20 differed, including 16 sky-vs-solid
coverage differences and max channel Δ200. Geometry oracle passes but this
shows rasterization/order/edge precision is not guaranteed pixel-identical.
Do not default-enable based on geometry or memory alone. Retain original
renderer as direct control; user must explicitly enable candidate. Phone
visual/performance gate remains open. Integrated real host EGL C ABI test
baseline↔packed switching, context recreation, exact save and rejected
corrupt load passed; no actual handset run.

## Builds
Use the same pinned official toolchain as previous slice, Rust1.97.0,
NDK r27c/SDK35. `native/build.sh` and `package.sh` same interface.
Use prior **private** test key only if authorized and still present;
this delivered update uses the *same* signer as 0.1.0, versionCode2.
Do not uninstall merely to work around signing; retain world saves.
APK privately delivered 402,023 B SHA256
`d33a247205386b5961236f2d6275d70deeba0f93b3bd2da8e302fb1e1fb02d60`;
native lib SHA256
`5430dcad3ff90d17fcd96ab2c5d8dfd77eddbdd7d5ae3b3c69fcdddc9b702a42`.
APK signature/zero permissions/ARM64 7 JNI exports, 16KiB ELF and stored ZIP
alignment validated. No binary APK or signer committed. Host test results
and source-only reproductions included. All data here generated locally
with synthetic world inputs; not actual phone FPS or user device reports.

Future: resolve raster seams/T-junctions with alternative nonmerged packed
path or consistent chunk edge tessellation, then compare full rebuild and
single/seam/corner edits on equal geometry. Extend bounded chunk residency
and streaming later. Do not claim current four fixed render chunks are
general streaming.

### Update signing guard

A compatible update requires the existing private key and the SHA-256
certificate fingerprint of the installed APK, passed as
`EXPECTED_SIGNER_SHA256`. The packager rejects missing keys, mismatched
signers, malformed pins and unpinned signing; the artifact filename derives
from the Android manifest. No secret belongs in the repository.
For a separate first-install test only, `ALLOW_NEW_TEST_SIGNER=1` explicitly
permits creating a new test signer (not a compatible update). If the old
signing key is unavailable, do not uninstall a user's app or silently sign
with a new key. Back up the save and obtain authorization for any migration.
