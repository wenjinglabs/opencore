# Isolated horizontal water channel: settled-state reference

Original Rust prototype for one fully supported, enclosed flat +X channel
with a single source at its first cell. Water level 0 is the source; the
only supported flowing levels are the exact integers 1–7. Cells beyond the
seventh downstream cell are air. Removing the sole source leaves a drained
channel. The model computes these stable target states directly, without
predicting transition time or update ordering. It does not simulate source
regeneration, multiple sources, holes or downward flow, falling levels 8+,
branches, slope seeking, waterlogged blocks, other fluids, collision, player
movement, visuals or general Minecraft fluid physics. No APK integration.

The abstract Rust path supports lengths 1–64 with this exact topology.
Synthetic tests cover those lengths; actual official validation below is
only the fixed twelve-cell channel. A length cannot encode other geometry.
A native restart phase merely reconstructs/settles the original model from
the source flag; no native file persistence is claimed.

## Tests and reproduction

From this directory, with already installed Rust and Python:

    rustc --edition=2024 --test -C opt-level=2 -C overflow-checks=yes main.rs -o /tmp/water-reference-tests
    /tmp/water-reference-tests
    rustc --edition=2024 -C opt-level=3 main.rs -o /tmp/water-reference-model
    python3 test_reference.py /tmp/water-reference-model

Five Rust tests pass, including independent minimum-distance worklist
comparison over all 64 supported synthetic lengths through seven source
states, exact cutoff/drain and rejected invalid lengths/levels.
Five Python tests pass with independently constructed synthetic sections:
complete four-phase fixture; missing floor/wall, branches, extra sources,
falling/noncanonical/extra property values, excess reach, waterlogged or
extra fluid, unexpected air variants and residual water; wrong origin or
incomplete grid; strict official-provenance fields and hash/margin tampering.
Independent review additionally checked all 64 lengths and the actual saved
states.

## Actual official dedicated server comparison

The separate authorized official Minecraft Java 1.21.8 test
([official protocol and aggregate evidence](../mc-headless/qa/WATER-CHANNEL.md))
uses a cleared 48³ margin at world origin (-16,176,-16).
The target section origin is (0,192,0), with the following controlled block
geometry (all coordinates in actual world):

* Floor: x0..13, y200, z7..9 (42 stone).
* Sidewalls: x0..13, y201, z7 and z9 (28 stone).
* End caps: x0 and x13, y201, z8 (2 stone).
* Channel: x1..12, y201, z8; source slot at x1.
* All remaining target cells must be exact ordinary air with no properties.
  The independent margin audit verifies the surrounding geometry and no
  extraneous fluid.

The fixture runs four clean saved phases: flowing, restart_flowing, removed,
restart_removed. Before removal the actual flowing state is confirmed; server
settles each stage before inspecting and saving. There is no attempt to measure
flow-update timing. The private exact state section export is only read locally.

    python3 verify_reference.py --model-bin /tmp/water-reference-model --snapshots /path/to/private-run --report /path/to/private-report.json

Expected private filenames:
water-private-{flowing,restart_flowing,removed,restart_removed}-x0-y192-z0.json.
The wrapper verifies the exact Anvil section schema and compares every target
ID/property pair against original Rust prediction, floor/wall/cap stone and
exact outside air. Extra fluid, missing supports, unrecognized block states,
falling levels, and unsupported topology fail closed. The optional official
aggregate cross-check requires the pinned server 1.21.8 SHA-1+size, all four
ready/predicate/flush/clean-exit phases, removal preconfirmation, precise
channel coordinates, snapshot SHA-256 and audited margin evidence. A failed
aggregate cannot yield an official parity assertion. Native executable
output is private synthetic prediction, not official provenance.

### Observed results

| Actual saved phase | Complete target cells compared | Mismatches |
|---|---:|---:|
| Flowing | 4,096 | 0 |
| Restart flowing | 4,096 | 0 |
| Removed | 4,096 | 0 |
| Restart removed | 4,096 | 0 |
| Total | 16,384 | 0 |

Flowing/restart states from x1..12: levels 0,1,2,3,4,5,6,7, then four
ordinary air cells. Removed/restart states: all twelve air. Every phase
matched all 72 stone support/wall/cap cells, all 12 channel cells, and
all 4,012 outside cells. The separate QA report's complete-margin block
audit (442,368 cells over four clean runs) and all four exact snapshot
hashes were cross-checked. No source regenerated, no falling levels
were accepted. This is actual saved-state parity only for the controlled
horizontal-channel geometry, not general water or fluid compatibility.

Do not commit/download game files, raw snapshots, worlds, logs, or binaries
as part of this source-only packet. No Android performance claim.

Independent source audit: `python3 independent_actual.py /tmp/water-model PRIVATE_RUN_DIR`.
Root reran all 64 supported lengths and 8,320 phase cells, malformed requests,
and both actual source/restart/drain snapshots and final closed control margin.
No private inputs are included.
