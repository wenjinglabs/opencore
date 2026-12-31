# Actual sealed horizontal lava/water contact

Pinned authorized local vanilla 1.21.8 dedicated server, no players,
rendering, new download or mods. Two independent sealed stone basins
with two adjacent internal cells. Exact water source east of initially
solid west cell. Set randomTickSpeed=0, settle, freeze actual integer
game time, then explicitly replace the west cell with lava level 0
(source) in one basin and level 1 in the other. Both mutation ACKs
and predicates occur during the same frozen tick. Complementary exact
air/lava/product predicates plus exact unchanged water source and
stable clock prove the result.

Actual observations at time 85, 86, 87: source converted to obsidian
and level 1 to cobblestone **already at offset 0**, not a claim about
scheduled fluid propagation. Both clean stop/restart exits 0. Each
closed audit covers 110,592 exact cells; 24 nonair, 2 unchanged water
sources, exact solid walls/floor/roof and products. No general fluid
simulation, vertical stone, basalt, random updates, fluid mixing with
multiple sources or arbitrary levels/orientations inferred.

The authored relative aggregate only is
../../lava-contact-reference/results/vanilla-sealed-contact.json.
No actual game binaries, raw logs/Anvil, credentials or private
positions exported. Reproduce with local pinned server and isolated
empty work directory, user-approved EULA, existing loopback-only guard:

```sh
python3 -B lava_water_contact_fixture.py --jar /path/to/pinned-server.jar \
  --work-dir /path/to/empty-private-directory --accept-eula
```
