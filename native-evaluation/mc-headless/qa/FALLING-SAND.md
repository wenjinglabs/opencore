# Actual vanilla 1.21.8 single vertical falling sand

Scope: one isolated, playerless, loopback dedicated server on the Dot x86-64
cloud host. Uses the previously authorized official local server JAR (exact
SHA-1 `6bce4ef400e4efaa63a13d5e6f6b500be969ef81`, 57,555,044 bytes), explicit
`--accept-eula`, Java 21, and a fresh disposable private directory. No client,
UI, rendering, player movement, modpack, or phone performance result.

## Exact fixture and observation method

- Force-load 9 chunks in the overworld and clear the 48×48×48 block volume
  `(-16,176,-16)..(31,223,31)`, checking each of six bounded clear responses.
- The floor is stone `(8,200,8)`. A temporary stone at `(8,204,8)` supports
  original sand `(8,205,8)`. The landing position is `(8,201,8)`. Confirm
  supported original sand, air landing, empty intermediate cells and zero
  falling-block entities in the controlled volume before removing support.
- Freeze game time, remove only the temporary stone, and run `tick step 1t`.
  Verify the actual game-time query increased **exactly one** and refroze
  before reading state. The [official tick-command documentation](https://feedback.minecraft.net/hc/en-us/articles/21968446892173-Minecraft-Java-Edition-1-20-3)
  documents freeze/step; the observed clock here is from 1.21.8 itself.
- At each sample, verify floor/intermediate air; use complementary original
  and landing block predicates with an ordered barrier. Count falling-block
  entities in the fixed 48³ overworld volume through `execute store result
  score ... if entity` and complementary score-0/score-1 predicates. The
  score starts at -1, so a missing store cannot be mistaken for an empty set.
- Where count is one, assert `BlockState.Name` is `minecraft:sand` and query
  `Pos` and `Motion` separately. Preserve the exact SNBT double decimals as
  strings and parsed finite values. Re-check count and game time after data
  reads. Any ambiguous/wrong predicate, multiple entities, unexpected state,
  clock drift, malformed data or conservation failure causes nonzero exit.
- Require exactly one of original block, falling entity, landed block per
  sample. Record the actual transition without hardcoding its tick. Observe
  two stable ticks after landing. Unfreeze, settle, verify exact final block
  predicates and zero entities, flush/stop, then read **closed** Anvil data.
  On the second boot, no block edits: verify persisted sand/floor and no
  falling entity, then flush/stop and check the complete saved state again.
  The scoreboard is only a scratch query mechanism.

## Actual result

| Observation | Exact result for this fixture |
| --- | --- |
| Frozen initial game time | 88 |
| Original sand after support removal | offsets 0 and 1 |
| Unique falling sand entity | offsets 2–15 inclusive (14 samples) |
| First observed position / velocity Y | `204.96` / `-0.0392` |
| Last observed position / velocity Y | `201.14308973545965` / `-0.48286179470919194` |
| Horizontal X,Z / motion X,Z | `8.5, 8.5` / `0.0, 0.0` in all entity samples |
| First sand block at landing | offset 16, game time 104 |
| Stable landed sand samples | offsets 16,17,18, zero entities |
| Closed save / restart verification | 2 clean boots; 8,192 target cells, 221,184 margin cells |

Twenty frozen samples (one pre-edit supported sample and 19 offset samples)
were bracketed by actual game-time reads. The decimal trajectory is
consistent with a per-tick gravity/drag recurrence; this observes this one
vertical fall only, not the internal implementation, every falling-block
material, collision shape, entity scheduling, fall timing across unloaded
chunks, or persistence of a midair entity. The final report and snapshots
remain private-local; repository contains only source, tests and aggregate
proof, no proprietary server/world/logs or game assets.

## Reproduction and tests

Use an existing local authorized pinned JAR and explicit terms acceptance.
No download logic is in this runner.

```sh
mkdir -m 700 /path/to/new-empty-private-run
python3 -B falling_sand_fixture.py \
  --jar /path/to/authorized-server.jar --accept-eula \
  --work-dir /path/to/new-empty-private-run > /private/report.json
python3 -B qa/verify_falling_sand.py \
  --report /private/report.json --private-dir /path/to/new-empty-private-run
python3 -B qa/test_falling_sand_fixture.py
```

The independent validator checks actual pin/scope/clean boot provenance,
exact frozen ticks, count and data consistency, all 8,192 target snapshot
states, and the saved-margin count/hash linkage. Synthetic protocol tests
use a separate fake executable and fake pin, explicitly labeled synthetic;
including ten adverse modes, they cannot be mistaken for actual game data.
