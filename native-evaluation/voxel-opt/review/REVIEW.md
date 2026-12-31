# Independent compact greedy chunk candidate review

Four horizontal 16×24×16 chunks, exposed opaque-face greedy rectangles only
within chunk, actual neighbor read at seams. A 4-byte global integer xyz and
block*6+face palette tag replaces six f32 position/color components. Palette
uniform holds original CPU f32 products, unnormalized unsigned byte attribute
converts integer coordinates/tags exactly. GPU draws up to four chunks instead
of one original batch. No claim global minimum rectangles or actual phone
FPS/RSS/watts: wider draw-call count and three plane sweeps may cost cold build.
Capacity counters are logical CPU Vec allocation only; retained high-water and
driver allocations differ. No unconditional shrink claim.

Independent geometry_oracle.rs: 12 complete scenes (5 seeds plus empty,
full solid, checkerboard, flat, mixed-color checkerboard, seam slab, random).
Expand each greedy rectangle to unit-face owned coordinates; compare against
actual original mesh with exact color bit patterns, winding and triangle
areas, shared diagonal, no duplicate face and correct owner chunk. All pass.
Seed 1168734145 vertices 25008→6240; full 30720→96; checkerboard
442368→442368; random 129744→120216. Packing 4B vs24B helps even when
no rectangle merge. Invalid chunk returns empty. Independent save_oracle.rs:
10,000 randomized edits across 5 seeds; exact VXL1 serialized bytes, both
load directions, original 12,304B layout and CRC, invalid inputs; dirty
generation changes exactly owner's plus valid face-neighbor chunks.
On world replacement all CPU cached revisions reset; independently increasing
upload revisions ensure GPU refresh even loaded world revisions restart at 1.
Each GL context/thread has own non-Send packed renderer with no GL Drop,
independent VBO/VAO/revision per chunk, initial None uploads all. Validate
dirty payload before any upload; unsuccessful buffer upload not marked valid;
empty chunk clears buffer and skips draw. Same revision altered data is
caller-contract violation; count changes rejected, unchanged count not
rehash/scan for performance. Native incremental state enforces revision contract.

Visual gate: developer Mesa software EGL/GLES3 smoke at 160×120,
5 views: 95,998/96,000 exact pixels, 2 localized shade differences, sky/solid
coverage difference zero in that limited series. Independent camera_smoke.rs
uses same actual renderers, 320×240, 24 additional headings plus 5 controls:
2,227,180/2,227,200 exact pixels; 20 RGB deviations >2; 16 sky-vs-solid
coverage differences; 6 did not satisfy the smoke's immediate-neighbor
two-sided match and max channel difference 200. This is a tiny fraction of
software pixels, but mathematically identical exposed faces do not guarantee
pixel-identical rasterization (possible T-junction/order precision).
Do not claim universal zero coverage difference or production default.
An explicitly optional experimental preview update may be useful if the
tester understands tiny pixels can differ and physical phone visuals remain
a gate; old renderer should be kept as control and future fallback. New
same-package APK replaces old renderer on upgrade; not itself a reversible
runtime toggle.

Final APK SHA256 787112ad5fefde4dc1ac20c18d2e192aec77632094aee1f52f4bbf1a51184ca8.
Verified v3, exact same signer certificate digest as old 0.1 artifact,
same package io.opencore.voxelpreview versionCode 2/0.2.0 API29+,
GLES3 required, zero permissions, licensing assets only; all four ELF
PT_LOAD 0x4000 + 16KiB zipalign, nonexec stack, 6 JNI exports incl stats,
system dependencies GLESv3/log/dl/m/c. Packaged native SHA
378d2d7cf0f6b9c0151ace29167d6db611942242aec7ecb5f01a9ded30843f39
matches final native build, source timestamps precede signed APK.
Same signer/version means package is eligible for ordinary upgrade preserving
app-private files, not proof of device installation. No release key disclosure
or claim durable signing key after cloud reset. No Minecraft/mod compatibility,
actual handset frame/memory/thermal measurements or game asset usage.

## Superseding final toggle build
Prior same-package candidate-only APK is superseded. Final deliverable SHA
d33a247205386b5961236f2d6275d70deeba0f93b3bd2da8e302fb1e1fb02d60.
Source now defaults packed_enabled=false and creates original renderer.
User must explicitly confirm experimental packed option; both modes use the
same Rust world and VXL1 storage. GL-thread switch constructs new renderer
and dimensions first; on initialization failure leaves old path. On success
destroys old context-owned GL resources then replaces TLS enum, clears
both CPU mesh allocations and invalidates revisions. No dual mesh high-water
retention (temporary shader/VAO/VBO handles during construction only; allocator
and driver may retain physical memory). Context recreation drops obsolete
handles without GL calls; packed initialization failure falls back to baseline.
Stats only for packed mode; no misleading zero RAM claim. This resolves
earlier concern about candidate-only default with observed raster differences.

Re-audited final SHA above, v3 signature and original v0.1 signer certificate
digest equal, same package/io.opencore.voxelpreview, versionCode2/0.2.0,
API29+ GLES3, zero permissions, only four license assets. 16KiB ZIP alignment,
four AArch64 LOAD segments align 0x4000, nonexec stack, seven JNI globals
incl nativeSetPacked and nativeStats. Actual packed DSO SHA
5430dcad3ff90d17fcd96ab2c5d8dfd77eddbdd7d5ae3b3c69fcdddc9b702a42
matches final build. Frozen Java/native source/build timestamps precede APK.
Keep both original and experimental paths; do not publish perfect pixel
parity, actual Android installation, phone FPS, power or RSS claims.
