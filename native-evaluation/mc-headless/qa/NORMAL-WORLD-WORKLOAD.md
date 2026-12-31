# Actual normal-world section workload (vanilla 1.21.8)

**Scope:** data-driven section-shape workload for independently authored
synthetic performance experiments. Not Minecraft world-generation parity,
renderability, mesh geometry, client FPS, GPU behavior, Android performance,
modpack compatibility or engine speedup. No proprietary raw world, textures,
art, resources, coordinates from a user, client binaries or accounts.

## Provenance and network boundary

- Previously authorized local official dedicated server 1.21.8 JAR, SHA-1
  `6bce4ef400e4efaa63a13d5e6f6b500be969ef81`, 57,555,044 bytes, Java 21,
  explicit `--accept-eula`, fresh empty private run on Dot x86-64 cloud.
  No downloads. The server still uses the ordinary loopback-only bind and
  online-mode setting, but no user or player connects.
- Launch Java through `unshare -Urn`, in a **separate Linux user/network
  namespace**. The same-process guard checks namespace differs from parent,
  only interface `lo`, no non-loopback IPv4/IPv6 routes, then `exec`s Java.
  Both actual boots emitted the isolation guard before version/ready logs.
  Java may attempt its own startup network lookup; the isolated namespace
  provides no external route. No account credentials/session are used.
- Explicit `level-type=minecraft:normal`, `generate-structures=true`, fixed
  authored seed 31415926. Closed `level.dat` verifies `minecraft:noise`
  generator, settings `minecraft:overworld`, biome source
  `minecraft:multi_noise`/preset `minecraft:overworld`, same seed on both
  boots. Not superflat and no custom generator or terrain edit commands.
- One fixed 3×3 explicit force-load request; closed `chunks.dat` verifies
  exactly nine distinct `minecraft:forced` tickets (level31), both saves.
  Normal server can also create spawn/load-area chunks around these; only
  the explicitly selected nine chunks are analyzed. No claim that the
  server generated exclusively those nine. Request an 80-tick sprint to
  settle, flush and clean-stop, then read strict closed Anvil. Fresh restart
  with no edits, same forced tickets, another 80-tick sprint and clean stop.
- Ready timeout at most 180 seconds, command timeout at most 90 seconds,
  child heap capped by CLI (actual 1024 MiB), bounded existing strict
  region/NBT readers, exact server version and DataVersion4440/full chunk
  status. Both actual runs exited 0. Startup wall times include server
  startup/network guard and are not generation, Android or client speed.

## Meaning of aggregate metrics

Every counted block payload is an actual saved typed section, with validated
palette indices. `known_air` is **only** `minecraft:air`, `minecraft:cave_air`,
`minecraft:void_air`; all other typed states count as `other`, including
fluids and transparent/partial/non-solid blocks. No assumption they render
as a unit cube or are opaque. A known-air-only section has all 4,096 cells
in those explicit IDs, other-only is full occupancy by this conservative
classification, mixed is partial. Uniform means one exact **used typed
state**, not merely a one-entry stored palette. Missing section records and
present light/biome-only records with no block payload stay distinct from
known empty sections.

The directed face proxy counts each other→known-air neighboring-cell side.
Within a decoded section it counts each differing neighboring occupancy
pair; across adjacent decoded sections, attribute the differing face to its
other cell's section. Out-of-grid neighbors, missing sections and missing
block payloads are **unknown**, not air. Count unknown boundary neighbor
tests adjacent to other separately; no faces inferred from them. This is
not the Minecraft mesher, texture/culling rule, light, collision, or GPU
vertex count. An independently enumerated six-neighbor oracle checks the
optimized aggregate face accounting on authored synthetic grids.

Storage metrics are actual data sizes at separate levels: packed block
state long-array bytes; uncompressed `block_states` compound **payload**;
uncompressed section compound payload (including other saved section data
and explicit light arrays); total uncompressed chunk NBT; stored compressed
chunk payload and allocated Anvil region sectors (compression is **chunk**
level, not per-section). No per-section compressed-byte estimate. Missing
BlockLight/SkyLight arrays are absence, not numeric zero or inferred light.
The private report includes anonymous sorted per-section records (no
position or typed-state IDs) and chunk storage records. Only aggregate
counts/histograms below are kept in source control.

## Actual measurements

| Metric | Initial closed | Restart closed |
| --- | ---: | ---: |
| Decoded chunks | 9 | 9 |
| Build-height section records / block payload | 216 / 216 | 216 / 216 |
| Missing section records / records missing block payload | 0 / 0 | 0 / 0 |
| Decoded cells | 884,736 | 884,736 |
| Known-air cells | 600,273 | 600,268 |
| Other-typed cells | 284,463 | 284,468 |
| Known-air-only sections | 135 | 135 |
| Mixed occupancy sections | 63 | 63 |
| Other-only sections | 18 | 18 |
| Uniform typed / nonuniform | 135 / 81 | 135 / 81 |
| Maximum stored palette entries | 35 | 35 |
| Packed state long bytes | 181,568 | 181,568 |
| Block-state NBT payload bytes | 238,487 | 238,683 |
| All section NBT payload bytes | 385,400 | 385,596 |
| Raw chunk NBT bytes | 402,013 | 401,853 |
| Compressed chunk payload bytes (zlib) | 64,947 | 64,851 |
| Region allocation bytes | 77,824 | 77,824 |
| Interior other→known-air proxy faces | 29,381 | 29,378 |
| Known cross-section proxy faces | 2,181 | 2,175 |
| Total known proxy faces | 31,562 | 31,553 |
| Unknown boundary other neighbor tests | 26,352 | 26,355 |
| BlockLight arrays present / absent | 36 / 180 | 36 / 180 |
| SkyLight arrays present / absent | 27 / 189 | 27 / 189 |
| Chunk light flag complete / false / absent | 9 / 0 / 0 | 9 / 0 / 0 |

Restart did **not** give identical aggregate data: +5 other-typed cells,
-9 known proxy faces, small changes in recorded palette distribution and
chunk storage. Class distribution and packed long-byte totals remained
identical; we do not attribute these differences to a particular internal
simulation or serialization mechanism, and do not claim byte-identical
world generation or state persistence. `restart_aggregate_equal=false`.
The aggregate verifier reports both actual phases separately.

### Actual stored palette histogram (cardinality → section count)

Initial:
`1:135, 5:2, 6:4, 7:6, 8:13, 9:4, 10:9, 11:6, 12:5, 13:5, 14:2, 15:1, 16:2, 17:4, 18:1, 19:1, 20:5, 21:4, 22:3, 23:1, 25:1, 27:1, 35:1`.

Restart:
`1:135, 5:2, 6:4, 7:6, 8:13, 9:4, 10:9, 11:6, 12:5, 13:5, 14:2, 15:1, 16:2, 17:4, 18:1, 19:1, 20:4, 21:4, 22:4, 23:1, 27:2, 35:1`.

If classifying for original codec widths {1,2,4,8,16} by the smallest such
width fitting the palette, the histogram is **135 / 0 / 59 / 22 / 0** in
both phases (the 135 uniform sections can instead use a dedicated no-index
representation). Actual saved padded state widths for this fixture are
0:135, 4:59, 5:21, 6:1, not the synthetic codec bucket representation.

Section uncompressed NBT payload min/median/max = 102/146/8,509 bytes;
block-state NBT payload 39/39/5,108 bytes; packed long array 0/0/3,280 bytes
(initial and restart). These distribution values can guide independent
synthetic data generation without copying the world's actual cell patterns.

A separate strict post-close aggregate query on the **restart only** counts
how many cells use each section's most common exact typed state. Grouped
histogram (dominant cell count range → number of sections):

| Dominant count range | Sections |
| --- | ---: |
| 0–1023 | 0 |
| 1024–2047 | 9 |
| 2048–3071 | 36 |
| 3072–3583 | 22 |
| 3584–4095 | 14 |
| 4096 | 135 |

The original initial raw world was overwritten by the authorized restart;
initial dominant counts were not recorded in the first report and are not
inferred/reconstructed. The separate query emits only a count histogram,
no per-section or world coordinates, identities or cell data.

## Reproduction and independent verification

```sh
mkdir -m 700 /path/to/new-empty-private-run
python3 -B normal_world_workload.py \
  --jar /path/to/authorized-server.jar --accept-eula \
  --work-dir /path/to/new-empty-private-run > /private/report.json
python3 -B qa/verify_normal_workload.py --report /private/report.json
# Only after verified clean process stop:
python3 -B qa/dominant_palette_aggregate.py \
  --closed-world-dir /path/to/new-empty-private-run/smoke-world
python3 -B qa/test_normal_workload.py
```

Independent aggregate verifier recomputes histogram, occupancy, padded
array size, byte and proxy accounting from anonymized records, checks
closed generator and forced-ticket proof, independent isolation/provenance
flags, absence of light, and restart equality classification. Seven
synthetic test groups cover known-air/non-renderability, independent brute
face proxy, exact measured NBT bytes and missing-light representation,
normal-generator metadata/tickets and chunk storage, mutated aggregates,
parent-namespace guard rejection, and exact dominant-state counts including
duplicate typed palette entries. The synthetic tests use authored fixtures
only, never game code or a fabricated actual report. Actual final verifier
status `actual_aggregate_workload_verified`. Raw world, server JAR, logs,
report and any proprietary resources are not in source control.
