# Actual vanilla 1.21.8 isolated furnace timing

Scope: playerless, loopback, headless dedicated server on Dot's x86-64 cloud
host. The already authorized official local server JAR is pinned to 1.21.8,
SHA-1 `6bce4ef400e4efaa63a13d5e6f6b500be969ef81`, 57,555,044 bytes, Java 21,
with explicit `--accept-eula`. No client, graphics, player input, modpack, or
phone performance claim. No download logic.

## Controlled fixture and method

- Force-load nine overworld chunks, clear six bounded slabs of the 48³ volume
  `(-16,176,-16)..(31,223,31)`, verify every clear response, and place a
  stone floor `(8,200,8)` and north-facing initially unlit furnace
  `(8,201,8)`. The entire margin is independently checked after clean stop.
- Freeze game time. Query the initial actual full NBT data to confirm the
  four version-specific counter field names and their type (all short tags
  in this run). Subsequent bounded field queries verify those same types;
  no old `BurnTime`/`CookTime` aliases, absent-counter defaults or assumed
  fuel/cook-duration constants. The only Items accepted are plain,
  correctly typed count-one cobblestone in slot 0, coal in slot 1 and stone
  in slot 2, or a genuinely empty list. Unknown components, duplicate
  fields/slots, malformed types or unsupported items fail closed.
- Confirm empty and unlit, then insert one cobblestone and one coal with
  explicit `item replace block ... container.0/1 with ... 1` commands.
  The ordered barrier confirms processing order only: the actual offset-zero
  frozen observation verifies insertion succeeded. Use exact complementary
  `lit=true`/`lit=false` predicates with an ordered marker barrier.
- For each observed sample, bracket with actual `time query gametime`;
  repeat the entire Items plus four counter queries while stably frozen.
  The [official tick-command documentation](https://feedback.minecraft.net/hc/en-us/articles/21968446892173-Minecraft-Java-Edition-1-20-3)
  describes tick freeze/step. The observed clock and responses are from
  this actual pinned server. Initial ignition and near completion samples
  use one-tick steps. Larger batches (at most 64 game ticks) are derived
  from **observed** cook-total minus progress; verify exact batched tick
  count and stable refreeze before observing. No claim of sampling every
  intermediate tick in a batch.
- Input count plus output count must stay one following insertion. Actual
  consumed coal is tracked separately; verify ignition, the exact
  completion transition, and two ticks after output. For fuel exhaustion,
  unfreeze and sprint the last observed remaining fuel plus 20 ticks and
  refreeze: this establishes the final unlit settled state, **not an exact
  fuel-extinguish tick**.
- Save/stop with final frozen state. Read closed Anvil only, all target
  and margin block states and block-entity lists, including explicit saved
  Items, exact counter tag IDs and values, entity position/ID, absence of
  extra high-margin block entities and mismatch versus final observation.
  Reboot without item or block edits, settle, freeze and verify the
  persisted stone and complete idle counters, then save/stop and repeat
  the same strict audit.

## Actual observed results

The initial frozen gametime was **90**. Discovered fields and exact SNBT tags:

| Model field | Actual 1.21.8 NBT field | Type |
| --- | --- | --- |
| cook spent | `cooking_time_spent` | short |
| cook total | `cooking_total_time` | short |
| fuel remaining | `lit_time_remaining` | short |
| fuel total | `lit_total_time` | short |

All were initially zero. Inserting cobblestone and coal while frozen set
cook total to **200**, without ignition. Actual observed timeline:

| Offset ticks | Input / fuel / output | Cook spent / total | Fuel remaining / total | Lit |
| ---: | --- | --- | --- | --- |
| 0 | 1 / 1 / 0 | 0 / 200 | 0 / 0 | no |
| 1 | 1 / 0 / 0 | 1 / 200 | 1600 / 1600 | yes |
| 65 | 1 / 0 / 0 | 65 / 200 | 1536 / 1600 | yes |
| 129 | 1 / 0 / 0 | 129 / 200 | 1472 / 1600 | yes |
| 193 | 1 / 0 / 0 | 193 / 200 | 1408 / 1600 | yes |
| 198 | 1 / 0 / 0 | 198 / 200 | 1403 / 1600 | yes |
| 199 | 1 / 0 / 0 | 199 / 200 | 1402 / 1600 | yes |
| 200 | 0 / 0 / 1 | 0 / 200 | 1401 / 1600 | yes |
| 201 | 0 / 0 / 1 | 0 / 200 | 1400 / 1600 | yes |
| 202 | 0 / 0 / 1 | 0 / 200 | 1399 / 1600 | yes |

After the observed remaining-fuel +20 sprint (1,419 requested ticks),
final frozen gametime 1713: unlit, slot 2 stone count 1, no input or fuel,
spent 0, total 200, remaining fuel 0, fuel total 1600. The same idle counter
and storage values were verified after a read-only restart and in both
closed Anvil snapshots. Twelve frozen temporal observations (initial + ten
sample offsets + final), nine exact sampled/batched steps, two clean boots,
8,192 saved target cells, 221,184 margin cells and two saved furnace block
entity records validated. No claim about recipe selection for other items,
fuel remainder containers, output-full behavior, multiple input items,
player XP, modded recipes/furnaces, active-burning persistence or all
intermediate unobserved ticks.

## Reproduce and verify

Use an authorized local official JAR and new empty private directory:

```sh
mkdir -m 700 /path/to/new-empty-private-run
python3 -B furnace_timing_fixture.py \
  --jar /path/to/authorized-server.jar --accept-eula \
  --work-dir /path/to/new-empty-private-run > /private/report.json
python3 -B qa/verify_furnace_timeline.py \
  --report /private/report.json --private-dir /path/to/new-empty-private-run
python3 -B qa/test_furnace_timing_fixture.py
```

Independent validator checks actual pin/scope, exact clock brackets and
batched step counts, ignition/completion observations, typed inventory and
counter consistency, complete saved target state, and margin/hash linkage.
Five synthetic groups include explicit EULA/pin, eleven adverse protocol
modes, malformed SNBT/NBT and mutated report validation. The fake fixture
uses different synthetic times and is labeled synthetic; the real verifier
rejects that scope. Private world, server JAR, logs, raw report/snapshots are
not in source control. Only authored code/tests and aggregate proof.
