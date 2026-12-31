# Actual iron door pair direct power across vertical section seam

Pinned authorized local 1.21.8 dedicated server, no players/client/rendering.
The 1.21.5 official [release notes](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-21-5)
document exact strict setblock placement without block/shape updates. The
fixture uses strict only to author two initial matched door halves across
y207/y208 seam with a stone support. No general placement mechanics
inferred. Two configurations (north/left and east/right), independent
redstone blocks adjacent to lower and upper respectively. Both regular
redstone edits at the same frozen integer game time, each half verified
with complementary predicates preserving exact facing/hinge/half and
the four open/powered combinations.

Actual nine observations initial88, power offsets0..3 at88..91, removal
offsets0..3 at91..94. The four halves open/powered immediately at offset0,
and close/unpower at removal offset0; all remain exact at subsequent
ticks. Both exits0, each closed full controlled margin110,592 cells and
6 nonair (two stone supports, four exact closed halves). Independent raw
final region audit after restart; previous region overwritten and first
closed result is report proof. No player use, breaking/drops, redstone
wire chain, orientation other than the two authored configurations,
collision shape, animation or general scheduling inferred.

Authored relative aggregate only at
../../section-batch-edit-3d/results/vanilla-door-pair.json.
No raw Minecraft binary, world, logs or private input exported.

Reproduce using existing pinned local JAR and explicitly approved EULA
in an empty private work directory:

```sh
python3 -B iron_door_pair_fixture.py --jar /path/to/pinned-server.jar \
  --work-dir /path/to/empty-private-dir --accept-eula
```
