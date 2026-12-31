# Actual vanilla 1.21.8 mixed-item chest comparator observation

Scope: isolated playerless loopback dedicated server on Dot's x86-64 cloud
host, previously authorized official local server 1.21.8 JAR (SHA-1
`6bce4ef400e4efaa63a13d5e6f6b500be969ef81`, 57,555,044 bytes), Java 21,
explicit `--accept-eula`, fresh private directory. No client, graphics, mods,
players or phone performance measurements. No download logic.

## Geometry and explicitly authored mixed inventory

Reuse the **validated** physical orientation from `COMPARATOR-INVENTORY.md`:
chest `(8,201,8)` single dry north-facing; comparator `(9,201,8)` with
`facing=west,mode=compare`; straight wire `(10,201,8)` east/west side,
north/south none; lamp `(11,201,8)`. Four stone floor blocks at x8..11,
y200,z8. Entire 48³ high-air margin `(-16,176,-16)..(31,223,31)` cleared
and checked; no side input or other circuit.

The authored slot caps are plain stone = 64, egg = 16, wooden shovel = 1.
Every actual stack is required to have the exact `minecraft:stone`,
`minecraft:egg` or `minecraft:wooden_shovel` ID, typed byte Slot 0–26,
integer count within its authored cap, no explicit item components or
unknown stack fields and no duplicate slots. This fixture does not probe
illegal overstacks or derive stack limits independently; the actual valid
stack identities/counts and comparator outputs are measured.

Each successive stage edits only changed slots with explicit console
`item replace block ... container.N with ...` commands, checks exact
resulting inventory while still frozen and verifies unchanged game time.
Unfreeze, settle 40 requested server ticks, refreeze, and read actual
chest Items and comparator typed OutputSignal twice with stable clock
before/after. Verify exact block controls and complementary powered-state,
wire power and lamp-state predicates. Comparator BE signal must match the
actual dust power; powered and lamp state must agree in this isolated
geometry. No predicted fullness formula, shared item count scalar, or
tick-delay assumption. [Official freeze/step documentation](https://feedback.minecraft.net/hc/en-us/articles/21968446892173-Minecraft-Java-Edition-1-20-3)
describes the controls; actual samples come from the pinned server.

## Actual measured mixed inventory and signals

| Stage | Exact occupied slots (summary) | Total items | Stacks | Actual signal |
| --- | --- | ---: | ---: | ---: |
| Empty | none | 0 | 0 | 0 |
| Stone two | stone2 | 2 | 1 | 1 |
| Egg two | egg2 | 2 | 1 | 1 |
| Shovel two | shovel1, shovel1 | 2 | 2 | 2 |
| Stone64 + egg14 | stone64, egg14 | 78 | 2 | 1 |
| Stone64 + egg15 | stone64, egg15 | 79 | 2 | 2 |
| Mixed triple | stone64, egg16, shovel1 | 81 | 3 | 2 |
| Mixed near full | all 27 mixed slots full except slot1 egg15 | 728 | 27 | 14 |
| Mixed full | 9× stone64, 9× egg16, 9× shovel1 | 729 | 27 | 15 |
| Empty again | none | 0 | 0 | 0 |
| Mixed triple again | stone64, egg16, shovel1 | 81 | 3 | 2 |

Eleven exact frozen settled inventory observations. Comparator
`OutputSignal` is actual NBT integer, and dust power equals it for every
stage. At all positive signals the comparator was powered and lamp lit;
empty stages gave signal 0 and both false. Equal raw item count of two
produced different outputs: two single-slot stone/egg items gave 1 while
two nonstackable wooden shovels in two slots gave 2. Another directly
measured threshold is stone64+egg14 → egg15; full mixed inventory reached
15 at 729 total items rather than 1,728 stones. The repeated mixed triple
returned 2. These observations are consistent with capacity-weighted slot
fullness in this topology, not a claim that the internal calculation has
been reverse-engineered or that arbitrary inventory/component rules are
covered. No weighted formula is used by the actual runner or independent
reference verifier.

Final live state: slot0 stone64, slot1 egg16, slot2 shovel1, all other
slots empty, signal 2. Save/flush/clean-stop before strict closed Anvil
read. Exact block-state margin audit (eight non-air blocks), both known
block entities, explicit typed Items and comparator signal tag/value, no
other side inputs/hidden blocks. On read-only restart no item/block edits;
settle and verify same exact identities/counts/output2, save/stop, and repeat
closed audit. Two clean boots; 8,192 saved target cells, 221,184 margin
cells and four saved block entity records. The two final closed snapshots
are identical; intermediate states are live observations only, not closed
snapshots. Final inventory 81 items in three typed stacks and signal 2
persisted. Independent `actual_reference_observed_exact`.

## Reproduce and verify

Already authorized local pinned server JAR, explicit terms acceptance, new
empty private run directory:

```sh
mkdir -m 700 /path/to/new-empty-private-run
python3 -B mixed_comparator_fixture.py \
  --jar /path/to/authorized-server.jar --accept-eula \
  --work-dir /path/to/new-empty-private-run > /private/report.json
python3 -B qa/verify_mixed_comparator.py \
  --report /private/report.json --private-dir /path/to/new-empty-private-run
python3 -B qa/test_mixed_comparator_fixture.py
```

Independent validator checks actual pin/scope, every exact authored item
slot and edit, typed item fields, frozen clock brackets, signal/indicator
parity, repeated mixed inventory, full exact final/restart target snapshots
and margin/hash linkage. Five synthetic test groups cover explicit
pin/consent, twelve adverse protocol modes, typed SNBT/NBT stack limits and
identity errors, and mutated reports. Fake outputs deliberately differ
from actual vanilla; this proves observation validation does not enforce
a fullness formula. Synthetic scope is rejected as actual evidence.
Only authored source/tests and aggregate proof are retained; private
server JAR, world, raw reports, logs and snapshots are not published.
