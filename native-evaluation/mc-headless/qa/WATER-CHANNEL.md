# Real vanilla 1.21.8 settled flat-water reference

`water_channel_fixture.py` is a standalone opt-in local reference, leaving
the shared marker/typed/redstone/block-light runner unchanged. It reuses
the pinned 1.21.8 size/SHA-1, explicit EULA acknowledgement, Java 21,
restricted child environment, isolated new work directory and
loopback/online-mode console lifecycle. It never downloads a game or
client assets; no players, sky-light interpretation or rendering.

## Controlled geometry

Clear the 48³ volume from (-16,176,-16) to (31,223,31) inclusive with six
slabs of 18,432 blocks (under vanilla's default fill limit); force-load
3×3 chunks and settle them. The target section is (0,192,0), dimensions
16³. A straight, level, 12-cell channel has:

- Continuous stone floor x0..13, y200, z7..9 (42 blocks).
- Side walls x0..13, y201, z7 and 9 (28) and end caps x0/13,
  y201,z8 (2): total 72 stone positions.
- Channel x1..12, y201,z8. One explicit water source at (1,201,8).
  No other fluids, no additional source, no falling route, no holes in
  the floor/walls.

Four successive clean server boots of the same fresh world are
`flowing → restart_flowing → removed → restart_removed`. The first
places the channel and source. The second does not edit any block.
The third confirms saved flowing state before removing only the source.
The fourth also performs no edits. Each phase settles 240 actual game
ticks and checks exact water-state predicates for all 12 channel
positions plus representative structural supports. The settle duration
is an experimental bound, **not** an observed minimum travel/drain time.

After each save-all flush and verified process exit, the existing strict
closed-region Anvil parser reads every block-state position in 9 chunks
× 3 sections, verifies all 72 floor/wall/cap cells and every outside
channel position as the intended stone or air, and collects actual
`minecraft:water[level=...]` or dry air at each channel position.
Missing sections, unknown states/properties, outside fluid, holes or
unrequested blocks fail closed. The expected levels are a hypothesis
compared against the actual saved observation, never a replacement
for it. If a valid controlled channel contains unexpected levels, the
private actual snapshot and mismatching levels are preserved and the
run is marked failed. Each complete target export remains private and
is checked against this separately decoded margin.

## Actual aggregate result

Official pinned Minecraft Java 1.21.8 / Linux Dot cloud / JDK 21.
All four actual boots completed, saved, and exited 0.

| Phase | Actual channel x1…12 (dry = air) | Source cells | Flowing cells | Falling cells |
|---|---|---:|---:|---:|
| Flowing | 0,1,2,3,4,5,6,7,dry,dry,dry,dry | 1 | 7 | 0 |
| Restart flowing | 0,1,2,3,4,5,6,7,dry,dry,dry,dry | 1 | 7 | 0 |
| Removed | all 12 dry | 0 | 0 | 0 |
| Restart removed | all 12 dry | 0 | 0 | 0 |

There were zero observed level mismatches. Each phase independently
audited all 110,592 controlled margin blocks and a 4,096-cell saved
target section. Total: **442,368 margin block states**, **16,384
target block states**. All 72 supports/walls remained exact; no
additional fluid or holes outside the channel. Both read-only restarts
preserved the expected settled states and the removal drained the
entire channel without regenerating a source.

This covers exactly the fixed horizontal, enclosed, single-source
Overworld channel. It does **not** establish general water mechanics
equivalence, falling fluid, source conversion, waterlogging, mixed
fluids, fluid tick scheduling/order or performance, client/mod
compatibility, actual Minecraft gameplay or phone GPU/FPS/power.

## Reproduction and synthetic regression

Use the same explicitly authorized local official JAR and a new empty
private work directory:
```sh
python3 -B water_channel_fixture.py --jar <local-pinned-jar> \
  --work-dir <new-empty-private-dir> --accept-eula
```
The resulting raw world and four exact target sections stay in that
private directory; do not commit any raw world, raw report/log/export,
proprietary JAR or private account data.

```sh
cd mc-headless/qa
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest -v test_water_channel_fixture
```

Five synthetic protocol/section tests passed in both development and
repository paths. Tests include actual command sequence and no
restart edits, absent consent/wrong pin/Java17, wrong flow or restart
property causing failed but clean-stop observation, exact levels and
mismatch preservation, and unexpected outside fluid/floor-hole/bad
property/missing section rejection. Fake fixtures are not game evidence.
