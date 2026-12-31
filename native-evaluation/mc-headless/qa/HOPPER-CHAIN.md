# Actual vanilla 1.21.8 two-hopper chain timing

Scope: isolated, playerless, loopback dedicated server on the Dot x86-64
cloud host, using previously authorized official 1.21.8 local server JAR
(SHA-1 `6bce4ef400e4efaa63a13d5e6f6b500be969ef81`, 57,555,044 bytes), Java 21,
explicit `--accept-eula`, fresh private directory. No client, graphics,
player input, modpack or phone performance measurement. No download logic.

## Controlled geometry and exact observations

- Force-load nine overworld chunks and clear six bounded slabs of the
  48³ volume `(-16,176,-16)..(31,223,31)`, with actual clear confirmations.
- Floor stones `(8,200,8)`, `(9,200,8)`, `(10,200,8)` support hopper A
  `(8,201,8)`, hopper B `(9,201,8)`, single dry chest `(10,201,8)`. Both
  hoppers face east and are enabled, chest faces north; above them is air.
  Container placement order is explicitly chest, A, B. This fixes the
  fixture sequence, not an inference about server-internal tick ordering.
- Freeze game time, observe all three inventories empty, insert four plain
  stones only in A slot 0 via `item replace block ... container.0 with
  minecraft:stone 4`. Confirm exact slot/count/ID while frozen, not merely
  the ordered command barrier.
- At every individual `tick step 1t`, query and verify the actual game time
  advances exactly one and refreezes. Check all fixture block controls and
  separately query A and B `Items`/`TransferCooldown`, plus chest `Items`,
  twice per sample. Parse only bounded typed plain-stone slot/count/ID lists
  and integer cooldowns. Reject malformed or missing data, changing reads,
  unsupported stacks/components or unexpected geometry.
- Require A+B+chest stone count = 4 at every offset, no more than one A
  decrement/chest increment per observed tick, and B's inventory balance
  `B_new = B_old + A_out - chest_in`. Record observed offsets for each
  edge. These are **between-sample deltas**, not claims of internal
  within-tick operation order. If two edges change in one tick, that does
  not itself establish which happened first.
- Observe complete drain and two additional stable frozen ticks. Unfreeze,
  settle, refreeze and verify both hoppers empty with cooldowns zero and
  chest containing all four stones. Save/flush and clean-stop before reading
  Anvil. On a read-only restart (no block/item changes), refreeze and repeat
  exact settled-state proof. Inspect both closed worlds' full 110,592 block
  margin cells and block entity lists; require six expected non-air blocks,
  exactly three known BEs, explicit saved Items and integer hopper cooldowns.
  Compare persisted inventories against the frozen final exactly; record the
  actual saved cooldown pair separately from live, with an explicit equality
  flag and any earlier temporal sample with identical items and cooldowns.
  Capture only private bounded target sections plus three typed container
  records; no raw assets or reports in the repository.

[Official tick command documentation](https://feedback.minecraft.net/hc/en-us/articles/21968446892173-Minecraft-Java-Edition-1-20-3)
explains the controls. Actual tick brackets and cooldowns here come from the
pinned 1.21.8 server, not that documentation or assumed constants.

## Actual result

Fresh rerun initial frozen game time **94**; both hoppers had cooldown 0. Post-insert
offset 0: A4, B0, chest0. Observed transfer and cooldown boundaries:

| Offset | A, B, chest stone counts | A, B cooldowns |
| ---: | --- | --- |
| 0 | 4, 0, 0 | 0, 0 |
| 1 | 3, 1, 0 | 8, 7 |
| 8 | 3, 0, 1 | 1, 8 |
| 9 | 2, 1, 1 | 8, 7 |
| 16 | 2, 0, 2 | 1, 8 |
| 17 | 1, 1, 2 | 8, 7 |
| 24 | 1, 0, 3 | 1, 8 |
| 25 | 0, 1, 3 | 8, 7 |
| 32 | 0, 0, 4 | 1, 8 |
| 33 | 0, 0, 4 | 0, 7 |
| 34 | 0, 0, 4 | 0, 6 |

A observed outgoing transfers at offsets 1,9,17,25; chest incoming transfers
at 8,16,24,32. No coincident edge changes in this actual fixture. Each B
receive observation in the fixed topology has cooldown 7 while A has 8;
B's first chest transfer occurs seven ticks after A's first outgoing
transfer. B's chest transfer observations reset its cooldown to 8, and A
is at cooldown 1. These are end-of-tick observed values, **not proof of
which internal block entity tick happened first**, nor a guarantee of the
same ordering if block placement/activation changes or other neighboring
hoppers feed/pull.

A drains at offset25; complete chain drains at offset32. Stable offsets
33/34 preserve all four stones. Final/restart live: both hoppers empty and cooldown 0, chest holds four
plain stones slot0. Closed cooldown persistence is a separate observation.
Two clean boots and 8,192 target cells, 221,184 margin cells, six stored
block entity records.
The fresh rerun has 37 frozen temporal observations (initial + offsets
0–34 + final), plus a read-only restart observation. The private report
preserves every per-tick sample, not just the boundary rows. This does not establish other hopper orientations, multiple sources,
stack components, blocked outputs, redstone toggles, different placement
orders, chunk unload ordering, or arbitrary large automation chains.

## Saved cooldown discrepancy, not normalized

The first isolated actual run completed all live frozen transfers and a clean
save/stop. The final live frozen state was both cooldowns 0 and exact
inventory A empty, B empty, chest4. The strict closed Anvil read, however,
observed A cooldown 1 and B cooldown 8 with those same inventories. The
original runner's live-equals-saved assertion returned **failed**, with no
restart performed; that run remains separately private. The saved pair
matches the earlier offset-32 frozen sample at the final chest transfer.
This is an observed discrepancy; it does **not** identify the internal
implementation (e.g. a dirty flag, serialization timing, or tick scheduling),
which was not instrumented.

The fresh independent rerun keeps exact live and saved inventory checks,
strict typed closed cooldown reads, and separately reports saved cooldown
comparison status. Its temporal clean-stop saved cooldowns were A0/B6,
matching frozen offset34 rather than the first run’s offset32 pair; the
final live pair was again 0/0. Thus the two isolated runs have matching
live transfer trajectories but different saved counter snapshots. It does not coerce either value or require them equal
for the timeline/inventory result. Read-only restart confirms settled live
state; closed restart values are A0/B0. The exact verifier result is
`actual_reference_timeline_inventory_exact_saved_cooldown_discrepancy`,
with `saved_cooldown_persistence_exact=false`; it does not label cooldown
persistence exact merely because the second saved state matches live.

Final classification for the fresh rerun:

| Phase | Live frozen A/B cooldown | Closed saved A/B cooldown | Equality |
| --- | --- | --- | --- |
| Temporal final | 0 / 0 | 0 / 6 | no |
| Read-only restart settled | 0 / 0 | 0 / 0 | yes |

Independent result: `actual_reference_timeline_inventory_exact_saved_cooldown_discrepancy`;
`saved_cooldown_persistence_exact=false`. This confirms item persistence and
live settled restart behavior only, not the immediate cooldown on boot.

## Reproduce and verify

Authorized local pinned JAR only, explicit terms acceptance, new empty
private directory:

```sh
mkdir -m 700 /path/to/new-empty-private-run
python3 -B hopper_chain_fixture.py \
  --jar /path/to/authorized-server.jar --accept-eula \
  --work-dir /path/to/new-empty-private-run > /private/report.json
python3 -B qa/verify_hopper_chain.py \
  --report /private/report.json --private-dir /path/to/new-empty-private-run
python3 -B qa/test_hopper_chain_fixture.py
```

The independent verifier checks actual pin/scope, every exact clock bracket,
all typed values and edge balance, observed offset lists, final settled
state and complete target snapshots with margin/hash linkage. Five synthetic
test groups include eleven adverse protocol modes, malformed raw container
NBT, report mutations, and explicit saved/live cooldown mismatch validation. Fake protocol deliberately moves on both edges in
the same tick using a different cadence, verifying that the validator does
not manufacture a preferred order. It is marked synthetic and rejected by
the real-evidence verifier. Private server JAR/world/logs/raw reports/snapshots
remain local; only authored source/tests and this aggregate proof are saved.
