# Actual vanilla 1.21.8 hopper-to-chest transfer timing

Scope: one isolated, playerless, loopback dedicated server on the Dot x86-64
cloud host. Previously authorized local Mojang server JAR, version 1.21.8,
exact SHA-1 `6bce4ef400e4efaa63a13d5e6f6b500be969ef81`, 57,555,044 bytes;
Java 21 and explicit `--accept-eula`. No official client, UI, rendering,
mods, player input, or phone performance measurement.

## Isolated geometry and method

- Force-load 9 overworld chunks and clear all six slabs of a 48×48×48 block
  volume `(-16,176,-16)..(31,223,31)` with bounded clear confirmations.
- Floor stones `(8,200,8)` and `(9,200,8)` support a hopper `(8,201,8)` facing
  east/enabled, and chest `(9,201,8)` facing north/single/dry. Above both
  containers is air. No other block entities, power sources, item input or
  adjacent inventories in the audited margin. Exact control predicates
  are checked at every frozen sample.
- Freeze game time and verify both inventories are empty. Issue the explicit
  console command `item replace block 8 201 8 container.0 with minecraft:stone 4`.
  Confirm ordered command completion and actual inserted plain stone count,
  slot and ID while the clock is still frozen. The barrier itself is not
  interpreted as insertion success.
- Advance exactly one game tick using `tick step 1t`, confirm the actual
  game-time query incremented by one and refroze. Query the actual bounded
  `Items` SNBT of both containers plus the hopper `TransferCooldown`.
  The whitelist parser accepts exactly `[]` or one plain stone stack with
  typed byte `Slot`, integer `count`, string `id`; no duplicate fields,
  unknown components, multiple stacks or implicit numeric conversion.
  The cooldown must be a finite typed integer. All three queries are
  repeated, and game time is checked before/after. All four stones must
  be conserved and only one item can move in a single observed tick.
- Observe the actual transfer offsets and two ticks after the source
  naturally drains. Unfreeze, settle, confirm hopper empty/chest four,
  flush and clean-stop before any saved Anvil read.
- Independently read all nine closed chunks' block states and block-entity
  lists. Audit 110,592 margin cells per phase, exactly four non-air blocks,
  exactly two known block entities, correct properties, explicit saved
  `Items` lists (empty is not inferred from absent), exact stack and typed
  `TransferCooldown`; reject loot tables, unexpected block entities in the
  volume, malformed item NBT or unsupported tags. Export a private bounded
  target section plus its two typed container records. Second boot performs
  no block or item edits, verifies persisted content, flushes/stops and
  repeats the same audit.

The [official tick-command documentation](https://feedback.minecraft.net/hc/en-us/articles/21968446892173-Minecraft-Java-Edition-1-20-3)
explains freeze/step; actual clock values come from the pinned 1.21.8 server.

## Actual reference results

| Observation | Exact result |
| --- | --- |
| Frozen initial game time | 90 |
| Initial and post-insertion cooldown | 0 |
| Frozen offset 0 | Hopper 4, chest 0, cooldown 0 |
| Transfer offsets | 1, 9, 17, 25 |
| Observed transfer spacing | 8 game ticks each |
| On each transfer | Chest count +1, hopper count -1, cooldown 8 |
| Between transfers | Cooldown decreases 7,6,5,4,3,2,1 |
| First drained offset | 25, game time 115; hopper 0, chest 4, cooldown 8 |
| Two later frozen samples | offsets 26/27: same inventories; cooldown 7/6 |
| Settled saved state and restart | hopper empty, chest 4 plain stone in slot 0; cooldown 0 |
| Closed block/inventory audit | 2 clean boots, 8,192 target + 221,184 margin cells, 4 block-entity records |

29 frozen observations (one pre-insert + 28 after insertion) cover the
complete process. This is an actual single-enabled-hopper timing reference,
not proof for hopper chains, pull behavior, powered/toggled hoppers,
filters/sorting, stack components, different items, chunk unload scheduling,
large modpack automation, or in-flight inventory persistence. It establishes
observed cadence for precisely this geometry/state; it does not reveal all
implementation details and no synthetic result substitutes for actual data.

## Reproduce and verify

Authorized local JAR only, no download logic; use a new empty private run.

```sh
mkdir -m 700 /path/to/new-empty-private-run
python3 -B hopper_timing_fixture.py \
  --jar /path/to/authorized-server.jar --accept-eula \
  --work-dir /path/to/new-empty-private-run > /private/report.json
python3 -B qa/verify_hopper_timeline.py \
  --report /private/report.json --private-dir /path/to/new-empty-private-run
python3 -B qa/test_hopper_timing_fixture.py
```

Independent report validator checks pinned version/scope, all clock brackets,
observed cadence, typed inventory consistency, conservation, complete target
snapshots and the saved margin count/hash linkage. Five synthetic test groups
include pin/consent, eleven adverse protocol modes, malformed SNBT and
closed-container NBT, and mutations of the report; fake protocol output
is labeled synthetic and rejected by actual verifier. The private world,
server JAR, logs/raw report and snapshots are **not included** in source
control. Only code, test fixtures we authored and aggregate proof are kept.
