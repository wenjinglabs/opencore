# Vanilla 1.21.8 typed-state fixture

The existing runner's `--fixture typed-states` is an opt-in isolated local
server reference test. It requires an operator's explicit EULA flag and the
already pinned, locally authorized 1.21.8 server JAR. It never downloads
game/client assets and leaves the world in the named private run directory.

This test uses chunk (0,0), section origin (0,96,0), and a fixed synthetic
21-cell non-air arrangement (see `TYPED_STATES` in mc_server.py). It includes
three oak log axes, grass snowy=false/true with one snow layer supporting the
true state, two supported floor levers with distinct facing/powered
properties, two persistent dry leaf states with distances 1 and 7, ten
stones and one emerald block. The combined predicate lists **all 21
positions and their explicit state properties**. On restart the runner
does not send any fill/setblock commands; it verifies the same predicate,
then stops normally.

The green real run was independently verified after the second exit.
Both boots emitted the block-state confirmation; first save flush appeared,
and both process exit codes were 0. A private Anvil section export using
`anvil_probe.py .../smoke-world/region --section 0 96 0` was then checked by
`python3 verify_typed_section.py <local-private-section.json>`.
Every one of the 4,096 positions matched the intended full block state
including strings of all properties; 4,075 air cells, 21 non-air cells,
13 distinct block states. No raw world, exported section, log, proprietary
JAR, or account data are included with this source.

On the recorded Dot Linux host, 200 sprint ticks reported 127 TPS /
7.85 mspt (sprint wall 1605.161 ms); enclosing first/restart startup wall
44,781.985 / 14,894.195 ms. These are one run of a real **dedicated server
without players or rendering**; not an engine performance comparison,
Minecraft client/mod compatibility, phone FPS or battery result.

Synthetic tests (no game files):
```sh
cd mc-headless/qa
python3 -B -m unittest -v test_fake_runner test_sprint_format test_typed_section
```
The fake transport tests assert exact edit and restart commands, simulate
state mutation/missing snow on first boot and changed log axis at restart,
and verify that neither is accepted. The independent section checker tests
property mutation without block-ID changes, spatial swaps preserving counts,
bad indices/header and unrequested blocks. Real world behavior is established
by the explicit actual server run rather than by those synthetic protocol tests.
