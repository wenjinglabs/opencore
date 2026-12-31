# Actual vanilla 1.21.8 ordinary piston push/retraction timing

Scope: isolated, playerless loopback dedicated server on Dot's x86-64 cloud
host. Previously authorized official local server JAR 1.21.8, SHA-1
`6bce4ef400e4efaa63a13d5e6f6b500be969ef81`, 57,555,044 bytes, Java 21,
explicit `--accept-eula`. No client, graphics, mods, player input or phone
performance measurement. No download logic.

## Fixed fixture and exact observation protocol

- Force-load nine overworld chunks and clear all six bounded slabs of a
  48³ region `(-16,176,-16)..(31,223,31)`. Place only an ordinary east-facing
  retracted piston at `(8,201,8)` and stone at `(9,201,8)` directly in front.
  Destination `(10,201,8)` and west adjacent power-source position
  `(7,201,8)` initially air. No other blocks in the closed audited margin.
- Freeze, verify exact initial state and source air. Place a redstone
  block at the source in the same frozen game tick. Observe the source
  predicate plus base/front/target block states through complementary
  exact-property choices and ordered barriers. Require exactly one known
  state per position; do not interpret an absent predicate as a state.
- Advance individual `tick step 1t` and verify actual `time query gametime`
  increased by exactly one and refroze; every observation is bracketed by
  actual clock queries. See [official tick command documentation](https://feedback.minecraft.net/hc/en-us/articles/21968446892173-Minecraft-Java-Edition-1-20-3).
  Observe actual transition states until the piston is stably extended,
  regular head exists, stone has moved to destination, and two further
  stable samples. Remove source in the same last frozen game tick and step
  each tick across retraction until retracted base, air in front, stone
  still at destination, and two extra stable samples.
- For each actually observed `moving_piston` block, query bounded full
  block-entity data twice while frozen. Accept only verified identity and
  coordinates, exact typed `facing` byte, `extending` and `source` byte
  booleans, finite `progress` float with preserved decimal, empty
  `components`, and recognized moved block-state ID and full properties.
  Unknown or ambiguous field formats or inconsistent reads become explicit
  **unverified** BE observations; a partial report exits nonzero. No raw
  NBT text or game data is embedded in the public artifact.
- Verify non-sticky piston has not pulled back stone; unfreeze/settle/freeze,
  flush/save and clean-stop. Use the strict closed-region Anvil reader to
  audit all 110,592 margin blocks per phase and all block-entity identities,
  requiring precisely resting retracted east piston and stone at destination,
  no remaining moving blocks or high-margin block entities. Read-only reboot
  (no edits), verify same settled state, save/stop and repeat. Private
  section snapshots contain exact target states plus explicit empty BE list.

## Actual measured transition

First local run used an intentionally strict initial parser expecting facing
an integer. Real 1.21.8 emitted **`facing: 5b` (byte)**; its exact block-state
and closed-save/restart checks succeeded, but all six moving BE observations
were marked partial and the CLI returned nonzero. This original partial
report is retained privately. The fresh run uses a strict byte-tag parser,
not an untyped coercion, and independently repeats the full procedure.

| Phase-relative offset | Base | Front | Destination |
| ---: | --- | --- | --- |
| Extension 0, source just placed frozen | Retracted piston | Stone | Air |
| Extension 1 | Extended piston | Moving piston | Moving piston |
| Extension 2 | Extended piston | Moving piston | Moving piston |
| Extension 3–5 | Extended piston | Full piston head | Stone |
| Retraction 0, source just removed frozen | Extended piston | Full head | Stone |
| Retraction 1 | Moving piston | Air | Stone |
| Retraction 2 | Moving piston | Air | Stone |
| Retraction 3–5 | Retracted piston | Air | Stone |

Fresh rerun: initial frozen game time 89, power-off at the same frozen
game time 94, final frozen game time 122. The actual moving BE fields at
offset1 and offset2 of each corresponding phase:

| Role | `extending` | `source` | Moved block state | Progress at offsets1,2 |
| --- | --- | --- | --- | --- |
| Extension front / head | true | true | `piston_head`, east, normal, short=false | `0.0f`, `0.5f` |
| Extension destination / stone | true | false | `stone` | `0.0f`, `0.5f` |
| Retraction base | false | true | `piston`, east, extended=false | `0.0f`, `0.5f` |

Facing = byte 5 in all six twice-verified typed moving BE observations.
All fourteen temporal frozen observations (initial, six extension, six
retraction, final) were verified. Both extension and
retraction first stably settle at phase offset3, and the stone remains one
block east after the ordinary piston retracts. These are actual sampled
post-tick states; the progress field is the observed stored float, not an
inference about unobserved renderer interpolation or internal event order.
Two clean boots, 8,192 target cells, 221,184 margin blocks and closed empty
margin block-entity lists; independent verifier `actual_reference_exact`. No sticky piston, multiple pushed blocks,
obstruction limit, collision, quasi-connectivity, rapid pulses, slime/honey,
entity pushing, moving-phase save/restart, or modded behavior is claimed.

## Reproduction

Use already authorized local JAR and a fresh empty private directory:

```sh
mkdir -m 700 /path/to/new-empty-private-run
python3 -B piston_timing_fixture.py \
  --jar /path/to/authorized-server.jar --accept-eula \
  --work-dir /path/to/new-empty-private-run > /private/report.json
python3 -B qa/verify_piston_timeline.py \
  --report /private/report.json --private-dir /path/to/new-empty-private-run
python3 -B qa/test_piston_timing_fixture.py
```

Independent verifier checks actual pin/scope, exact time/phase/source
markers, state choices, typed moving BE records/completeness, final
settlement, complete saved target states and margin/hash linkage. It returns
nonzero for partial typed evidence rather than silently calling it exact.
Five synthetic groups cover pin/consent, eight adverse failed protocol modes,
two explicit partial-BE modes, typed SNBT parser mutations, report mutations
and malformed/occupied raw closed margin BE lists. Synthetic fake protocol
is labeled synthetic and rejected by actual verifier. Only authored code,
tests and aggregate proof are retained in the repository; private raw
logs, world, report, snapshot and server/client artifacts are not published.
