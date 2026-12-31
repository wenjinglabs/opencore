# Real vanilla straight redstone reference (1.21.8)

`mc_server.py --fixture redstone-lines` requires the same explicit operator
EULA acknowledgement and exact pinned, locally authorized server JAR as
the existing no-UI reference. It uses Java 21, a new empty disposable
working directory, loopback-only/online-mode, no players or client
assets. It does not change the existing marker or typed-state fixtures.

## Controlled states

The five straight +X wire lines have wire count / z = (2,1), (5,4), (15,7),
(16,10), (17,13). Source at x=1, dust x=2..N+1, lamp x=N+2, all y=101
over individual stone support lines at y=100. No crossings, repeaters,
side sources, pistons, entities, fluid or user input.

Four successive clean server boots on the same new world produce
`powered → off → repowered → restart`. Each active state settles for
20 ticks, then the real server confirms explicit predicates for each
line's source, every dust ID/cardinal-connection property and power,
and lamp lit state. Off/re-power boots confirm the preceding saved
state before changing any source. The final restart changes no blocks.

After every phase's save-all flush and exit code 0, the strict existing
Anvil reader decodes the two complete closed sections at
(0,96,0) and (16,96,0). All positions and exact properties are checked,
including supports and untouched air. Raw section JSON files remain in
the private run directory with restrictive permissions; the summary
does not embed them. An earlier attempted live export failed with
`truncated_chunk_sectors`; that failed run was discarded as evidence.
The final run used a new empty directory and did not reuse its world or
weaken the sector parser.

## Actual aggregate result

Official pinned Minecraft Java 1.21.8, Linux Dot cloud/JDK21; all 4 boots
passed, each saved and exited with code 0. Each phase proved five line
predicates (65 device/dust positions) and independently decoded 8,192
saved cells. Across 8 private snapshots / 4 phases: **32,768 exact cells**.
The separate Rust reference model comparison also matched all 32,768
cells with zero mismatches.

| Phase | Last wire power (N2 / N5 / N15 / N16 / N17) | Lamp lit (same order) | Non-air cells across two sections |
|---|---|---|---:|
| Powered | 14 / 11 / 1 / 0 / 0 | yes / yes / yes / no / no | 130 |
| Off | 0 / 0 / 0 / 0 / 0 | no / no / no / no / no | 125 |
| Repowered | 14 / 11 / 1 / 0 / 0 | yes / yes / yes / no / no | 130 |
| Restart | 14 / 11 / 1 / 0 / 0 | yes / yes / yes / no / no | 130 |

Every wire in every phase retained east/west=side and north/south=none.
Power began at 15 adjacent to an active source and decreased by one
per wire to zero. Source removal settled to zero power/lamp off;
replacement restored the original pattern and persistence. The 15-to-16
wire boundary is real verified behavior.

This is a settled-state reference for *only these* straight supported
circuits. It does not prove equivalence for branched/crossed circuits,
repeater delays, scheduled-tick ordering, quasi-connectivity, full
Minecraft gameplay, mod compatibility, mobile frame rates or power.

## Source-only regression

```sh
cd mc-headless/qa
PYTHONDONTWRITEBYTECODE=1 python -B -m unittest -v test_fake_runner \
  test_sprint_format test_typed_section test_redstone_fixture.RedstoneFixture
```

17 synthetic regression tests passed. Fake subprocess controls verify the
four-phase command protocol and fail closed on an incorrect off lamp or
incorrect persisted wire power. Separate fixtures check exact section
positions, property changes, index bounds and air/support identities.
These synthetic cases never replace the real server reference.

Do not add the official JAR, real Anvil files, private exported grids,
raw run logs or raw reports to source control. The report above contains
only the fixed synthetic arrangement and aggregate real verification facts.
