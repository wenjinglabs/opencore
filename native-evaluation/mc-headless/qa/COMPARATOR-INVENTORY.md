# Actual vanilla 1.21.8 chest inventory comparator signal

Scope: isolated playerless loopback dedicated server on Dot's x86-64 cloud
host, previously authorized official local 1.21.8 server JAR, exact SHA-1
`6bce4ef400e4efaa63a13d5e6f6b500be969ef81`, 57,555,044 bytes, Java 21,
explicit `--accept-eula`. No client, rendering, mods, players or device
performance measurement. No download logic.

## Controlled fixture and orientation calibration

Force-load nine overworld chunks and clear all six bounded slabs of 48³
volume `(-16,176,-16)..(31,223,31)`. Four stone floor blocks at Y200 x8..11,
z8, supporting the following physical west-to-east sequence at Y201:

| X | Block / property |
| ---: | --- |
| 8 | Single dry north-facing chest |
| 9 | Comparator, `facing=west`, `mode=compare` |
| 10 | Straight redstone wire, east/west side, north/south none |
| 11 | Redstone lamp |

There are no side input blocks or other circuits in the audited margin.
First actual orientation calibration used `facing=east` instead, with the
same physical chest/wire positions. Although the chest edits succeeded
and the initially consistency-only runner returned a clean run, all ten
output observations were zero. The independent validator explicitly
rejected it as an inert comparator; this is **not** successful fullness
reference evidence. The original private calibration is kept separately.
The fresh run uses `facing=west`, based on observed orientation behavior,
and the runner now rejects an all-zero nonempty-input experiment. No
claim about every possible orientation or comparator topology is made.

## Actual observation method

- Initial frozen sample verifies empty chest, comparator output, wire and
  lamp states. A bounded full actual comparator block-data query discovers
  the real 1.21.8 field `OutputSignal` with NBT integer type.
- Each stage edits only changed slots via explicit console `item replace
  block 8 201 8 container.N with minecraft:stone count` or `minecraft:air`
  to empty a slot. The ordered marker is not a success proxy: query exact
  authored slot contents while still frozen and verify game time unchanged.
  Fill the first slots up to 64 per slot, 27 slots max, plain stone only.
- Unfreeze, request 40 settled game ticks, refreeze and bracket each sample
  with actual game-time queries. Verify the complete chest/dust/comparator/
  lamp controls. Complementary exact predicates establish comparator powered
  state, straight wire power 0..15, and lamp lit state. Read typed chest
  `Items` and comparator `OutputSignal` twice with stable time. Exact byte
  slot, integer count, stone ID and output tag are enforced; unsupported or
  ambiguous NBT/SNBT fail closed. [Official tick command documentation](https://feedback.minecraft.net/hc/en-us/articles/21968446892173-Minecraft-Java-Edition-1-20-3)
  describes freeze; no timing or internal update-delay prediction is claimed.
- Check actual comparator BE output equals actual wire power, with powered
  and lit state consistent for this topology. No assumed fullness formula;
  the exact observed output table is the reference.
- Final stage has 124 stones in slot0=64, slot1=60. Save/flush/clean-stop
  before Anvil read. Audit all 110,592 controlled margin blocks per stage;
  require exactly eight non-air blocks and the two known block entities.
  Strict closed NBT reads explicit typed chest Items and comparator OutputSignal,
  verifying exact parity with the last live frozen observation. Read-only
  restart (no block/item edits), settle/freeze, confirm same inventory and
  output; flush/stop and repeat closed audit. Intermediate observations are
  live only; only final and restart are closed snapshots.

## Actual reference table

| Stage | Stone item count | Observed comparator BE + wire power |
| ---: | ---: | ---: |
| 0 | 0 | 0 |
| 1 | 1 | 1 |
| 2 | 64 | 1 |
| 3 | 123 | 1 |
| 4 | 124 | 2 |
| 5 | 864 | 8 |
| 6 | 1727 | 14 |
| 7 | 1728 | 15 |
| 8 | 0 | 0 |
| 9 | 124 | 2 |

At each positive output, comparator `powered=true` and lamp `lit=true`;
all empty samples output 0 with both false. The 123→124 and 1727→1728
thresholds, the full-to-empty transition, and repeat 124 are directly
observed with equal inventories for the repeat. Ten settled frozen
observations plus one settled restart observation. Two clean starts and
stops, exact saved target 8,192 cells, reported margin 221,184 cells,
four typed block entity records, final 124 stones and output 2 persisted.
The closed target proof includes exact comparator `facing=west`, power and
full storage states. Output values are compatible with a chest fullness
formula on this controlled plain-stone fixture, but no formula is used in
the actual runner or independent reference verifier. No claim about
nonstackable items, other stack limits, double chests, container chains,
side input/subtract mode, update ticks, active save timing or modded blocks.

## Reproduce and verify

Use an already authorized local pinned official server JAR, explicit EULA
acceptance and a new private empty directory:

```sh
mkdir -m 700 /path/to/new-empty-private-run
python3 -B comparator_inventory_fixture.py \
  --jar /path/to/authorized-server.jar --accept-eula \
  --work-dir /path/to/new-empty-private-run > /private/report.json
python3 -B qa/verify_comparator_inventory.py \
  --report /private/report.json --private-dir /path/to/new-empty-private-run
python3 -B qa/test_comparator_inventory_fixture.py
```

Independent verifier checks actual pin/scope, authored slot edits, exact
frozen clock brackets, typed observed outputs and controls, non-inert
geometry, repeated inventory parity and full final/restart target snapshots
with margin/hash linkage. Five synthetic groups include explicit EULA/pin,
12 adverse protocol modes (including inert setup), report mutations,
malformed SNBT and raw inventory/output NBT. Synthetic output values
intentionally differ from vanilla to prove no formula is forced; fake
scope is rejected as actual evidence. Only authored code/tests and
aggregate proof are retained in source control; private server JAR, worlds,
logs, raw report and snapshots are not published.
