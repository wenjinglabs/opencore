# Stone/oak plate controlled item presence

Pinned authorized local 1.21.8 dedicated server, no players/UI. Two
isolated supported stone/oak pressure plates. Explicitly summon one
tagged stick item (no gravity, zero motion) on each, prove exact type,
two tagged entities, and exact complementary powered states in each
frozen tick. Explicitly remove only tagged fixtures, count zero, observe
release. Random ticks disabled. Closed region audited after stop and
restart, not an actual client or collision-generalization test.

Actual item trace: both off initially/activation offset0; after offset1
oak powered while stone stayed off, through activation9. Removal at that
frozen tick leaves oak powered through removal offset11, off at12;
stone always off. Both clean exits0; each audit110,592 controlled
cells/4 nonair (two stone supports and two unpowered exact plates),
tagged entities count0 before each save. A prior inert armor-stand
and a prior NoAI pig exploratory run did not activate either plate
under those fixtures; expected activation was not confirmed and neither
is a definitive entity type/collision or ticking result. The successful
fresh item-only run is the only published relative aggregate, not a
general stone/living or weighted-plate model.

Source: pressure_plate_fixture.py, aggregate
../../pressure-item-reference/results/vanilla-item-plate.json.
No proprietary game binary, audio/assets, raw world/console logs/entity
UUID or private information included.

Reproduce with pinned local server and explicit EULA approval using an
empty private directory:

```sh
python3 -B pressure_plate_fixture.py --jar /path/to/pinned-server.jar \
  --work-dir /path/to/empty-private-dir --accept-eula
```
