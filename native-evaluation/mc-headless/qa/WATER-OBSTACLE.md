# Actual vanilla 1.21.8 isolated branch around a removable water obstacle

Scope: previously authorized local official 1.21.8 dedicated server JAR,
SHA-1 `6bce4ef400e4efaa63a13d5e6f6b500be969ef81`, 57,555,044 bytes, Java 21,
explicit `--accept-eula`, isolated playerless loopback Dot x86-64 cloud run.
No client, UI, rendering, mods, player input or phone performance result.
No download logic and no published raw game data.

## Controlled geometry

All coordinates are in a 48³ cleared high-air margin
`(-16,176,-16)..(31,223,31)`. Stone floor is the rectangle x1..11/z6..10 at
y200 (55 blocks). The same rectangle at y201 is stone except for the 15
channel positions:

- Main channel x2..10, z8, y201 (nine positions).
- North branch x4..6, z7, y201 (three positions).
- South branch x4..6, z9, y201 (three positions).

The 40 remaining top cells plus 55 floor stones are permanent. Single
source is `(2,201,8)`. The center blocker `(5,201,8)` is initially stone.
The floor is continuous underneath all channel positions and the top
boundary is closed, so no hole, falling water or outside fluid input is
allowed. This is a deliberately small level horizontal topology, not a
free-world simulation.

## Actual evidence, not assumed path length

Four successive clean boots in the same experiment:

1. **Blocked**: clear six bounded slabs, create both 55-stone rectangles,
   open 14 channel positions but leave the center blocker, set one source
   `water[level=0]`, settle 240 requested actual game ticks.
2. **Open**: after restart and preload, independently observe all 15 prior
   channel states equal the preceding closed snapshot. Remove only the
   center blocker; retain the source. Settle 240 ticks.
3. **Removed**: restart and confirm the preceding open-channel state.
   Remove only the source, settle 240 ticks.
4. **Restart removed**: no block edits; confirm the prior drained state,
   settle another 240 ticks and read all states.

For each live channel cell, issue complementary exact predicates for air,
stone and each `water[level=0..15]`, with ordered marker barrier; require
exactly one actual match. Do **not** assume BFS, shortest path, a particular
attenuation pattern or expected branch shape. Require only the controlled
fixture contracts: known occupancy, active single source, no additional
level-0 cells, no falling levels, and complete drain when source removed.
Save, flush and clean-stop before reading Anvil. Verify every saved margin
block, the exact fifteen observed cells and their live/saved parity,
permanent stone geometry, absence of other fluids, holes or hidden blocks,
then export a bound private target section with exact properties. No live
region read or inferred absent section as air.

## Actual observed channel levels

Channel order is the nine main x2..10 positions, then north z7 x4..6,
then south z9 x4..6. `–` is actual air; `#` is actual stone. Integers are
actual parsed `water[level=...]` properties.

| Phase | Main x2..10 at z8 | North branch | South branch |
| --- | --- | --- | --- |
| Blocked | 0, 1, 2, #, 6, 7, –, –, – | 3, 4, 5 | 3, 4, 5 |
| Open blocker removed | 0, 1, 2, 3, 4, 5, 6, 7, – | 3, 4, 5 | 3, 4, 5 |
| Removed source | –, –, –, –, –, –, –, –, – | –, –, – | –, –, – |
| Restart removed | –, –, –, –, –, –, –, –, – | –, –, – | –, –, – |

With the blocker, both available side routes exhibit symmetric levels3/4/5,
and the main rejoin at x6 has level6; the level-7 water at x7 is the last
wet main cell. Removing the obstacle produces level3 at x5, changes
main x6/x7 to levels4/5, and extends wet cells to x8/x9, levels6/7. Wet
cell counts: blocked 11 (1 source, 10 flowing), open 14 (1 source, 13
flowing), removed and restart 0. Zero falling levels, regenerated sources,
other fluids or missing support within the audited fixed geometry. These
observations are compatible with a level shortest-path model for this
fixture, not a general claim of the actual internal flow algorithm. No
proof about fluid scheduling, sloped/falling water, source renewal, lava,
waterlogged blocks, multiple sources, open-world or modded fluids.

Four clean stops and starts, 16,384 target cells (4×4,096), 442,368 margin
cells (4×110,592), all live/saved state parity exact. Stone counts
blocked 96, open/removed/restart 95. The independent verifier checks the
actual observed vectors and saved target states without using an algorithm
that predicts water levels.

## Reproduction

Already authorized local JAR only and a fresh empty private directory:

```sh
mkdir -m 700 /path/to/new-empty-private-run
python3 -B water_obstacle_fixture.py \
  --jar /path/to/authorized-server.jar --accept-eula \
  --work-dir /path/to/new-empty-private-run > /private/report.json
python3 -B qa/verify_water_obstacle.py \
  --report /private/report.json --private-dir /path/to/new-empty-private-run
python3 -B qa/test_water_obstacle_fixture.py
```

Four synthetic groups check explicit consent/pin, ten adverse protocol
modes, typed geometry/state decoding, preceding-state and report mutations.
A deliberately non-BFS synthetic level vector proves the observation
validation does not force a particular shortest-path prediction; fake
scope is never accepted as actual evidence. Only authored source/tests
and aggregate proof are kept in the repository. Raw server JAR, logs,
worlds, report and section snapshots stay private-local.
