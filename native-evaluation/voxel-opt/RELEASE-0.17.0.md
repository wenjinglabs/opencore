# 0.17.0 original signed streaming roam

Source: [13ddcbc1](https://github.com/wenjinglabs/opencore/commit/13ddcbc18e6923a00bf8615c4ad4d42917e384e8), tree 1c011a13660e53227597adbb9dc0ac3c07468fb5. Candidate branch only.

| Artifact | Bytes | SHA-256 |
|---|---:|---|
| OpenCoreVoxelPreview-0.17.0-arm64.apk | 954983 | a882885fbe57f9231bec0b1c302d168321960aebc8da6143a0e79df034221bba |
| OpenCoreNativeCore-0.17.0-arm64.zip | 1049153 | 4daf4e60c87a6f79a60e68a71773d4e0280b0503efad3449367b859807aaad96 |
| Shipped single JNI preview .so | 797056 | 7e1f7a2db0c2b7819d79a478b1fbecec8cb72b7192c3b4d53765bc1f268a9905 |

Version code17, ARM64 API29+, target35, same test signer, 37 JNI
defined exports (previous29+new8), 16 KiB alignment, zero permissions,
only launcher exported and three internal activities. APK contains sole
Rust JNI DSO, not separate legacy and streaming runtime libraries.
Combined canonical library increases 115,680 B (+17%) vs 0.16.
Naive separate libraries would total 1,728,000 B (file size only, not
process memory). Core ZIP has 180 exact source files, same prior reusable
typed C ABI/header/licenses. Two separate canonical extracted-source
rebuilds exactly equal shipped JNI bytes and independently rechecked.
Not full APK signing or physical install reproducibility.

## New original read-only streaming scene

Explicit launcher entry, independent from existing slots. Original
generated 3×3 signed section window, one 16-block Y layer, movement and
look with bounded controller, explicit validated nearby window shift
and teleport, same original Game/controller and GLES3 section-cache
renderer. Deterministic seed/section floor and pillars, no game assets.
Missing or unsupported is a hard barrier; no hidden unbounded generation.
No building, edits, inventory, world writes, Minecraft import, mods,
network or automatic saves in this scene. Finite creative and explicit
four-stock finite crafting slots remain available unchanged.

Exact native CPU session, monotonically accepted renderer generation,
GL-thread/current-context checks, retirement and close semantics:
never release names from recycled unrelated context, never close a live
generation without release/abandon proof, no stale UI metrics on failure.
Manual fresh successful native-draw diagnostic can be copied locally.
Includes bounded component logical bytes/cache/geometry counters, no
device/position/handle IDs and no timing/FPS; no upload. Separate strict
offline triage. Existing finite/legacy sustained reports remain separate.

Native per confirmed generated radius1 window: 73,728 B logical resident
u16 payload, bounded owner request ≤155,708 B; peak retained owner
payload ≤147,456 B, encoded incoming ≤74,268 B; ≤2 MiB cached logical
GPU payload, ≤294,912 B each transient and scratch. These bounds are
NOT total process RSS, GPU physical allocation, memory peak or power.
No display FPS measurement; rendering cap is a conservative generated
geometry bound, not imported arbitrary worlds.

## Actual verification

- Independent exact APK and ZIP source/native/signature audits.
- 36 existing +31 streaming Rust tests, actual JDK/EGL streaming 14,696
  assertions (same signed/late failure old/new, explicit window move,
  contexts/read-only, exact pixels), independent 719 actual JNI/EGL checks.
- Existing creative/typed/NMOD/inspector/viewer and finite pair two-JVM
  save/reload all pass. Same-JVM combined old/stream/old exact legacy
  save and material state confirmed in integration proof.
- Production path Activity route 143 checks plus exact snapshot field
  contract, 103 actual JNI/EGL checks (42 native draws, four moves), launcher
  reservation/rollback 25, 34,201 expanded fixed-slot, 7,137 typed and
  14,207 finite contract plus 39 actual GL route, all prior diagnostics.
- 29 offline parser groups, independent 24 actual JDK/Mesa native-draw
  JSON reports and 2,376 malformed field rejections; no phone reports.

The streaming source-only performance experiment preceding this release
found reduced CPU mesh backing and matched host edits/shift CPU time,
but draw calls/driver behavior, physical phone FPS, power, latency, and
sustained memory remain unverified. The isolated compact geometry, terrain,
palette intern and scheduling studies are not integrated by this release.
Original Rust engine preview only, not finished Minecraft compatibility,
not a Java modpack launcher. No original Minecraft game binary/assets/
music or private worlds/signing keys in APK or Core.
