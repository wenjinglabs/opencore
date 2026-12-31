# Real vanilla 1.21.8 saved block-light reference

`mc_server.py --fixture block-light` is an opt-in reference using the
previously authorized **local pinned official server JAR**, Java 21, an
explicit EULA acknowledgement, fresh private run directory and a no-player
loopback dedicated server. It does not download client assets or test
Minecraft rendering. Existing marker, typed-state, and redstone fixtures
remain separate.

## Controlled topology

Target section origin (0,192,0), 16³ block positions. The controlled box
from (-16,176,-16) to (31,223,31) inclusive is a 48³ air volume. Six clear
slabs of 18,432 cells stay below the default fill limit. Force-load 3×3
chunks. Every side has a margin of 16 clear cells around the target, so
outside luminance cannot reach the target from the margin boundary at
the maximum light level 15 with at least one attenuation per step.

A single glowstone at (8,200,8), then an opaque stone wall of 81 cells
at x9, y196..204, z4..12, then the source removed (wall remains), then
a read-only restart of the removed state. Each phase is a separate
clean boot of the same fresh world, settles 80 ticks, confirms controlled
blocks, flushes save and exits normally before any Anvil read. Intermediate
boots also confirm the previous saved block state before editing.

## Strict stored-light evidence

`anvil_light_probe.py` reuses the existing bounded, strict closed-region
sector/decompression and NBT/block-state parser. It requires the actual
reference version DataVersion 4440, full chunk status and isLightOn=true.
The new parser checks exact 2,048-byte BlockLight and SkyLight byte-array
sizes, rejects duplicate/malformed/truncated light tags, and retains
the separate explicit raw hex + decoded nibble values. Even indices are
low nibbles; order is x-fastest, z-next, y-last. Missing arrays are
represented as null data/values with present=false, **never** silently
expanded to measured zero values. SkyLight is a separate field and
is excluded from the block-light comparison.

The fixture reads all 9 chunks × 3 sections after every clean stop,
independently verifies every block ID/property in the 48³ volume, and
compares direct **explicit** stored BlockLight nibbles in the target
section against bounded independent propagation through air only.
A missing emitting array fails closed; an omitted post-removal layer
would be identified as absent/no numeric evidence, not a measured pass.
Each raw target snapshot remains a private file with restrictive
permissions. No raw Anvil, sections, logs, reports or server binary
belong in source control.

## Actual aggregate result

All four actual dedicated-server boots passed, saved and exited 0.
All four stored target BlockLight arrays were explicitly present, even
after removal and the cold reload, and contained 2,048 bytes each.

| Phase | Non-air blocks in 48³ margin | Explicit verified light cells | Stored nonzero cells in target | Sample behind wall (10,200,8) |
|---|---:|---:|---:|---:|
| Open | 1 | 4,096 | 2,958 | 13 |
| Blocked | 82 | 4,096 | 2,754 | 3 |
| Removed | 81 | 4,096 | 0 | 0 |
| Restart removed | 81 | 4,096 | 0 | 0 |

Total **442,368 controlled block-state cells** audited and **16,384
actual stored BlockLight nibbles** matched, zero mismatches. Removed and
restart-removed zero results are direct explicit-byte observations,
not omission-based inference. SkyLight was present and separate in all
target exports, not compared. This verifies the finite isolated block
light case only; it does not establish general Minecraft light engine
equivalence, translucent blocks, fluids, lighting scheduling performance,
mod compatibility, GPU rendering, whole-world or phone performance.

## Tests

```sh
cd mc-headless/qa
PYTHONDONTWRITEBYTECODE=1 python -B -m unittest -v \
  test_anvil_probe test_block_light_fixture.LightNBT test_block_light_fixture.LightFixture
```

Eight added synthetic tests cover low-even nibble order, separate sky,
absent vs explicit zero, malformed sizes/types/metadata/duplicate tags,
exact high-volume geometry, independent Manhattan/BFS/opaque wall checks,
unknown margin state, wrong nibble and missing source/restart controls.
The complete 37-test existing + new headless regression suite passed.
Synthetic inputs are only protocol/parser checks and do not represent
actual Minecraft lighting or device evidence.
