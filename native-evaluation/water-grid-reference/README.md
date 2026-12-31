# Bounded flat single-source water grid, corner and obstacle reference

Original mathematical grid experiment and strict actual reference comparison,
separate from [the straight channel model](../water-reference/README.md).
No game source, raw game files, APK or native world changes. One source
and flat enclosed floor, permanent/passable walls, no downward flow,
source regeneration, slopes, fluids other than water, entity interactions,
multiple sources, temporal scheduling or mod compatibility claim.

## Exact bounded algorithm and memory

Grid dimensions each 1..256, maximum 65,536 cells, x-fastest projection.
One byte per cell: 255 wall, 254 dry, levels 0..7 for source or flowing.
Source optional, set/remove/relocate and single wall edit settle the
mathematical model. Reject invalid dimensions, coordinates, or making the
source a wall before any mutation. Idempotent no-op edit does no work.

Four-neighbor BFS exact shortest path from source through dry cells,
within distance7. Mark each unique cell once when discovered. Every
reached cell lies within L1 radius7 (even with a detour), hence maximum
1+2×7×8 = 113 visited cells. One fixed 113-entry u16 array stores unique
indices, no allocation per edit and no overflow/tombstones. The corner
index65535 is representable. Queue peak reports pending entries, not
total touched entries. Full baseline clears all grid cells (only wet
cells change), then exactly same BFS. Sparse candidate reuses prior
reached indices to clear exactly previous wet cells, then same BFS.
All walls and dry cells remain unchanged. It retains existing queue
storage rather than adding a dynamic touched structure; both have
identical capacity. A wall edit first validates and clears old wet
state, alters one wall, recomputes. This is full **local settled**
recomputation, not a Minecraft tick optimizer or skipping simulation.

Independent full-grid relaxation oracle tested against both paths on
10,000 deterministic random source/removal/wall edits; all cells,
source state, reached/wet/peak metrics, errors and no-op atomic parity.
Also 256-square maximum113 center radius and clipped36 corner,
including index65535. Exactly bounded 4 Rust tests. CLI strict ASCII
walls/dry grid and bounded source/wall operations; 3 Python tests build
synthetic fixtures and reject invalid/noisy types, coherent but differing
level/path report, corrupted/rehashed physical floor, and false
preceding-state claim.

## Actual reference fixture and result

[QA proof](../mc-headless/qa/WATER-OBSTACLE.md). Controlled official
Minecraft Java 1.21.8 dedicated-server, 48³ cleared high-air margin.
Floor at y200, x1..11 and z6..10 (55 blocks); at y201 same rectangle
stone except 15 channel positions. Main x2..10,z8 plus branches x4..6
at z7 and z9; 40 permanent top walls, 95 permanent stone total. Source
(2,201,8), initial removable central blocker (5,201,8). Surrounding
physical walls prevent flow off the bounded floor. Four phases, each
run settles 240 requested server ticks then verifies complementary
per-cell states and flush/clean close before Anvil decode. Subsequent
phases verify preceding closed state, open removes blocker, removed
removes the only source, restart_removed no changes. QA recorder made
**no prior shortest-path assumption**.

Exact levels observed, channel order main x2..10 then north x4..6 then
south x4..6 (dry=., blocker=#):

| Phase | Main | North | South |
|---|---|---|---|
| blocked | 0 1 2 # 6 7 . . . | 3 4 5 | 3 4 5 |
| open | 0 1 2 3 4 5 6 7 . | 3 4 5 | 3 4 5 |
| removed | . . . . . . . . . | . . . | . . . |
| restart_removed | . . . . . . . . . | . . . | . . . |

Both original full and sparse predict the exact same 60 channel-level
observations with zero mismatch, including branching/rejoining around
the blocked cell, detour level6 and shorter route after opening. Observed
source0 exactly once when active; no falling levels, no regeneration,
all dry after removal. Four clean boot/exit/save phases; 16,384 exact
target block cells compared (incl physical floors/walls/air), QA
independently audited entire 442,368 surrounding cells, counts and hashes
cross-checked by this wrapper, not whole raw margin re-read. The model
repredicts dry at final restart observation, does not prove pending fluid
serialization. Results agree with bounded shortest path **for this
settled layout**, not unrestricted Minecraft fluid mechanics or timing.

## Host synthetic performance

Pinned x86_64 Linux host, Rust1.97, 12 alternated AB/BA pairs, 10,000
actual settled model edits per sample. A full clear + bounded BFS,
B sparse clear + identical BFS; same wet cleared, reached, max pending
queue and final digest in every pair. Separate correctness oracle checks
every state at every tested edit. No wall mask rebuild per edit,
no changed simulation result. [Raw samples](results/host-paired.csv),
[summary](results/summary.json).

| Workload | Paired median wall change B/A | B wins/12 |
|---|---:|---:|
| 16×16 source on/off | -22.62% | 9 |
| 64×64 obstacle toggle | -56.15% | 12 |
| 256×256 source relocation | -95.09% | 12 |
| 256×256 narrow corridor relocation | -99.00% | 12 |

Logical capacity identical: 528 B (16²), 4368 B (64²), 65,808 B
(256²), inline metadata/queue plus backing bytes, not physical RSS.
Large open grid clear checks 655,360,000→1,130,000 per sample; corridor
655,360,000→150,000; all wet clearing, final digests, maximum live
queue equal. 100-Hz thread CPU counters coarse for short samples; wall
primary. Small case less consistent, retain measured sparse candidate
for this model only; no general water/whole-game frame-rate, power,
thermal or actual ARM device performance claim. Source relocation is
a purely synthetic workload, not measured actual Minecraft transition.

## Reproduction

From this directory, local Rust/Python only:

    rustc --edition=2021 -O -Dwarnings --test grid_main.rs -o /tmp/water-grid-tests
    /tmp/water-grid-tests
    rustc --edition=2021 -O -Dwarnings grid_main.rs -o /tmp/water-grid-model
    WATER_GRID_MODEL_BIN=/tmp/water-grid-model python3 -m unittest discover -p 'test_*.py'
    rustc --edition=2021 -O -Dwarnings host_probe.rs -o /tmp/water-grid-probe
    taskset -c <allowed-cpu> /tmp/water-grid-probe > /tmp/water-grid-pairs.csv

Use independently captured private QA report and section snapshots:

    python3 verify_water_grid.py --model-bin /tmp/water-grid-model --report <report> --snapshots <directory>

Verifier checks exact server pin/configuration, geometry, setup, run exit
and saved/preceding observed levels, every target cell and snapshot hash,
and native predicted levels. Coherent measured deviation is an explicit
model mismatch rather than forced onto BFS. JSON size/duplicate key
checks; captured native output cap assumes trusted locally compiled
model. Metadata alone does not authenticate actual server runs; preserve
independent QA provenance. Raw report, game world, assets and JAR are
not included.
