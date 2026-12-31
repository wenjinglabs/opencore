# Vanilla 1.21.8 direct-lamp temporal reference

The standalone lamp_timing_fixture.py uses the existing local pinned
official 1.21.8 server artifact, Java 21, explicit operator EULA
acknowledgement, loopback-only dedicated server, no players or client
assets, and a fresh empty private work directory. No shared runner is
changed. The official [Java Edition 1.20.3 command documentation](https://feedback.minecraft.net/hc/en-us/articles/21968446892173-Minecraft-Java-Edition-1-20-3)
describes freezing normal gameplay and stepping a specified count before
freezing again; the actual pinned **1.21.8** console responses and
integer game-time samples establish this reference.

## Fixture and temporal proof

Isolated air volume 48³, target (0,192,0), one redstone block at
(8,200,8), direct adjacent lamp at (9,200,8). Clear six bounded fill
slabs, force-load 3×3 chunks, place/settle initially powered lamp.
No wire, repeater or other power sources.

- Actual INFO response "The game is frozen" plus stable integer
  "time query gametime" establishes the frozen boundary.
- Source removal/restoration command is bracketed by the same game time.
  Each lamp observation runs exact complementary lit=true and
  lit=false predicates, then an ordered unique say barrier. Exactly
  one predicate and the source state must be confirmed, and before/after
  game-time samples must be equal. Silence is never treated as false.
- For each step, actual "tick step 1t" produces response
  "Stepping 1 tick(s)". Game time must advance by exactly one and remain
  stable on the refreeze check before the next observation. Sleeps only
  allow the server to process commands; wall durations never count game ticks.
- After restoring the source and observing a lit lamp, unfreeze,
  settle, save-all flush and stop. A separate read-only restart confirms
  source/lamp persisted, then saves and stops. Both closed target
  snapshots undergo exact independent block-state and margin checks.

## Actual aggregate result

Final fresh real run **passed** with official 1.21.8, both boots saved
and exited 0. Initial frozen game time was 83. Source removed at game
time 83, with these actual exclusive predicate observations:

| Ticks since removal | Actual game time | Lamp |
|---:|---:|---|
| 0 | 83 | lit |
| 1 | 84 | lit |
| 2 | 85 | lit |
| 3 | 86 | lit |
| 4 | 87 | unlit |
| 5 | 88 | unlit |
| 6 | 89 | unlit |

Source restored while frozen at game time 89: observed lit immediately
(offset 0, same game time). Additional remove/re-power trial at game
time 89, repowered at tick 90 (offset 1), then observed lit through
ticks 91…95 (including original due tick 93 and two ticks beyond).
The observations are consistent with a delayed-off event being
rechecked or cancelled when power returns. They do not distinguish
these internal mechanisms or identify the queue implementation.

All **17 frozen samples** had intact game-time brackets; every stepped
sample had verified exact +1 and stable refreeze. Final saved and
restart target snapshots were SHA-matched and all **8,192 exact saved
target block states** confirmed. Runner audited **221,184 margin block
states** (two 48³ closed worlds). The earlier attempt failed final
report serialization due to a corrected import error; it was discarded
as complete evidence. This report refers only to the fresh successful
rerun and its independent verifier.

This proves one isolated adjacent lamp's observed temporal transition
and re-power-before-due case, **not** queue ordering generally, other
redstone components, pending-event serialization across restart,
full Minecraft/client/mod behavior, actual gameplay FPS, power or
mobile performance. A restart of the settled powered state is the only
reload assertion; no pending scheduled tick is claimed to have persisted.

## Reproduce

Use the already authorized local official artifact and a new empty
private directory. Never pass the explicit EULA flag unless authorized.

```sh
python3 -B lamp_timing_fixture.py --jar <local-pinned-jar> \
  --work-dir <new-empty-private-dir> --accept-eula > <private-report.json>
python3 -B qa/verify_lamp_timeline.py <private-report.json> \
  --snapshots <new-empty-private-dir>
```

The independent verifier rejects malformed/failed/synthetic report scope,
wrong source pin, command/step/tick/marker inconsistencies, nonexclusive
or incomplete samples, false delay claims and saved-target SHA/state
differences. Raw private snapshots contain only the controlled synthetic
world section; do not publish them, real world files, game binaries,
raw logs or report files in source control.

Synthetic-only regression:
```sh
cd mc-headless/qa
PYTHONDONTWRITEBYTECODE=1 python -B -m unittest -v test_lamp_timing_fixture
```

Three test groups passed, including pinned/EULA gates, clock advance
while frozen, skipped ticks, source-command clock mutation, both/no
predicate markers, incorrect re-power and restart observations, valid
CLI serialization and independent timeline mutations. These fake
subprocesses never run official Java/Minecraft or accept its terms;
they are protocol/negative-input tests, not game evidence.
