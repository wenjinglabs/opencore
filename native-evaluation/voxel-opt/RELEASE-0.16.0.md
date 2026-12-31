# 0.16.0 native preview / finite exact mesh optimization

Source: [50312464](https://github.com/wenjinglabs/opencore/commit/50312464f8cea40ca666b47e968e116f821706ff), tree 99951b4683dfbbb5edb8cec4a5f178ec0526787c. Candidate branch only.

| Artifact | Bytes | SHA-256 |
|---|---:|---|
| OpenCoreVoxelPreview-0.16.0-arm64.apk | 823911 | 042d4bc431a6d07e389987b7468e6bd9fa5c0d74424f04fd8b8667753530ffe1 |
| OpenCoreNativeCore-0.16.0-arm64.zip | 943673 | af2743a8c1c19e64b49fce4351e48626f6e3561da1c215660a5ceea9da66bb48 |
| Shipped JNI preview .so | 681376 | b9a2934b70a1e9e319a27f9deca53986d0cf268069431970b77feeb3c1fba845 |

Version code16, ARM64 API29+, target35, same test signer, 29 JNI defined
exports, 16 KiB alignment, zero permissions, only launcher activity
exported. Exact package and 169 source files independently audited.

## Narrow performance optimization
Finite mode now uses a checked nine-material face table (684 B per
active finite world) rather than the previous reference mesh loop.
Existing typed8 and legacy paths unchanged; unsupported, foreign or
capacity mismatch rejects or uses the original reference as appropriate.
No geometry, material, draw distance, pacing, gameplay, save format or
quality change. Same explicit four slate stock / two slate to one amber
recipe / consumed placement / no removal drops as 0.15. Not survival.

Two CPU-pinned host runs (18 alternating AB/BA pairs each per case):

| Workload | CPU4 paired median | CPU7 paired median |
|---|---:|---:|
| Finite terrain | −61.3% | −65.7% |
| Finite placed | −58.6% | −61.6% |
| Finite edit | −60.0% | −63.4% |
| Synthetic checker | −26.4% | −31.9% |

Most pairs improve (35/36 for finite terrain, placed and edit); tails
can regress (e.g. finite edit CPU7 worst +113.7%). No universal P99
or device FPS/power claim. Checker retains identical 12,582,912 B
vertex capacity in both paths; table increases active retained memory
684 B and ARM library 2,672 B (0.15→0.16). Same exact ordered meshes,
522 cases/47,879,976 vertices and 410 independent cases/38,868,792
vertices verified; GLES3 source experiment 90 frames/1,728,000
RGBA and depth pixels exact.

Final integrated production 0.15 vs 0.16 independent two-JVM run:
68 actual rendered frames at 160×120 = 1,305,600 RGBA pixels,
legacy/typed/finite switching and exact VXL1/VXS2/NWP1 snapshots,
whole 5,445,036 B result identical. 36 native, all existing JNI/EGL,
UI gates/diagnostics, independent 82 finite checks and 20 exact triage
test groups pass. Actual Java-generated versioned schema 2 reports
stay separately grouped by app version. No auto upload.

This is an original Rust preview with limited original gameplay and
read-only inspection; not a Minecraft client, Java modpack runtime,
finished survival game or physical phone validation. No proprietary
game binaries, assets, music, private worlds or signing keys included.

Two separate canonical extracted-source rebuilds are byte-identical to
the shipped preview .so (independently rechecked). This does not claim
full APK signing reproducibility or new standalone typed-library build.
