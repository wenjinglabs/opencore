# Actual vanilla 1.21.8 powered hopper lock and resume

Scope: previously authorized pinned local official 1.21.8 dedicated server
(SHA-1 `6bce4ef400e4efaa63a13d5e6f6b500be969ef81`, 57,555,044 bytes), Java 21,
explicit `--accept-eula`, fresh disposable private directory on Dot's x86-64
cloud host. Playerless loopback run; no official client, UI, assets,
rendering, mods or on-device performance measurement. No download logic.

## Fixed geometry and observation method

- Force-load nine overworld chunks; clear six bounded slabs of a 48³ volume
  `(-16,176,-16)..(31,223,31)`. Stone floor beneath hopper `(8,201,8)` and
  chest `(9,201,8)` at Y200. Hopper faces east, single dry chest faces
  north. Temporary redstone block source `(7,201,8)` is adjacent on the
  west of the hopper and starts absent. Above both inventories is air.
- Freeze and verify both inventories empty, source air, `enabled=true`.
  Insert exactly four plain stones into hopper slot0 via `item replace
  block ... container.0 with minecraft:stone 4`. Check actual frozen
  insertion, not merely ordered command completion.
- Advance exact individual `tick step 1t` until the first stone transfers.
  Place the redstone block in the same frozen game tick and explicitly
  assert source and hopper `enabled=false`. No inferred source state.
  Step until the observed hopper cooldown becomes nonpositive, then two
  further ticks, requiring inventory unchanged for the full disabled phase.
- Remove source in the same last frozen tick; confirm `enabled=true` and
  immediate observed cooldown/state, then step each tick until complete
  natural drain plus two stable ticks. Actual resume offsets are found from
  item-count deltas, not hardcoded.
- At every frozen sample check exact block controls, twice read actual
  typed `Items` and hopper `TransferCooldown`, verify stable before/after
  gametime, and check total item conservation. Reject ambiguous/malformed
  typed stacks/counters, unexpected power state, transfer while locked,
  clock drift, mutation clock advancement, item loss, or failure to resume.
  [Official tick-command documentation](https://feedback.minecraft.net/hc/en-us/articles/21968446892173-Minecraft-Java-Edition-1-20-3)
  describes freeze and step; this is real measured 1.21.8 game time.
- Final unfreeze/settle/refreeze, exact enabled hopper empty and chest4.
  Save/flush/clean-stop; only then read closed Anvil. Audit the complete
  110,592 margin cells per stage, exact four remaining non-air blocks and
  two known block entities, explicit Items lists, exact typed cooldown.
  Repeat with a read-only restart (no item/block edits). Saved cooldowns
  are independently read and compared against live final; the flag/matching
  sample linkage remains explicit, never normalize different values or infer
  the internal save mechanism. Only private, bounded target sections and
  typed container records are exported locally.

## Actual measured timeline

Frozen initial game time = **91**. Offset = elapsed game ticks since frozen
insertion; phase offset resets to zero after each instantaneous source edit.

| Global offset | Phase / offset | Hopper / chest count | Cooldown | Enabled |
| ---: | --- | --- | ---: | --- |
| 0 | Before / 0 | 4 / 0 | 0 | yes |
| 1 | Before / 1, first transfer | 3 / 1 | 8 | yes |
| 1 | Locked / 0, source placed | 3 / 1 | 8 | no |
| 2–8 | Locked / 1–7 | 3 / 1 | 7→1 | no |
| 9 | Locked / 8, cooldown expired | 3 / 1 | 0 | no |
| 10–11 | Locked / 9–10, additional hold | 3 / 1 | 0 | no |
| 11 | Resume / 0, source removed | 3 / 1 | 0 | yes |
| 12 | Resume / 1 | 2 / 2 | 8 | yes |
| 20 | Resume / 9 | 1 / 3 | 8 | yes |
| 28 | Resume / 17, drained | 0 / 4 | 8 | yes |
| 29–30 | Resume / 18–19 | 0 / 4 | 7→6 | yes |

Power-on occurred at game time 92, power-off at the same frozen game time
102 after ten locked ticks. No transfers while disabled even after cooldown
reached zero. The resumed first transfer was the next game tick, and later
transfers were eight ticks apart. The first drain was game time 119.
There were 35 temporal frozen observations (initial, 2 before power, 11
locked, 20 resumed, final) plus a settled restart observation. Final game
time 143, exact hopper enabled and empty, chest retains the four stones,
power source absent. Both closed snapshots preserve the expected typed
block and inventory states. Live final/restart cooldowns were 0/0, saved
phase cooldown values also 0/0 **in this run**, `saved_cooldown_persistence_exact=true`.
The independent status is `actual_reference_live_timeline_inventory_exact`.
This is not a general saved-cooldown guarantee; the separate two-hopper
chain observed a discrepancy and uses its own classification.

Two clean boots, 8,192 saved target cells, 221,184 margin cells and four
closed container records. This does not establish all neighboring power
configurations, mid-lock restart, multiple hoppers, pull behavior, filters,
stack components, modded inventories or arbitrary tick ordering. No internal
dirty-flag or serialization mechanism is inferred.

## Reproduce and verify

Authorized local pinned server JAR, explicit TOS/EULA acceptance and fresh
empty private directory:

```sh
mkdir -m 700 /path/to/new-empty-private-run
python3 -B powered_hopper_fixture.py \
  --jar /path/to/authorized-server.jar --accept-eula \
  --work-dir /path/to/new-empty-private-run > /private/report.json
python3 -B qa/verify_powered_hopper.py \
  --report /private/report.json --private-dir /path/to/new-empty-private-run
python3 -B qa/test_powered_hopper_fixture.py
```

The independent verifier checks actual pin/scope, phase/tick brackets,
source/enable predicates, no movement during lock, expiry/extra hold,
resume transfer deltas, typed storage and exact saved target/linked margin
proof, with actual saved-vs-live cooldown comparison. Four synthetic test
groups cover explicit pin/consent, 13 adverse protocol modes, report
mutations and discrepancy-classification mutations. Synthetic cadence is
four ticks, deliberately different from the actual result; fake scope is
never accepted as actual evidence. Closed raw NBT parser of the single
hopper fixture is reused; its typed stack/BE malformed-input tests are in
`qa/test_hopper_timing_fixture.py`. Private server JAR/world/logs/raw reports
and snapshots are not included in source control; only authored code,
tests and aggregate proof are retained.
