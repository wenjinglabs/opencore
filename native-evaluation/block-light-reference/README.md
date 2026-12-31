# Finite block-light reference and bounded relighting experiment

Original Rust source for **air, opaque stone, opaque glowstone source level
15**, six orthogonal neighbors and integer attenuation by one per traversed
air cell. Stone stores zero; glowstone supplies 15 without incoming
transmission. Out-of-grid neighbors cannot transmit. This is a finite,
fully specified field, not unloaded-chunk behavior. There is no skylight,
partial shape, translucent block, colored light, ambient occlusion, real
update scheduling or renderer integration.

## Exact baseline and candidate

The independent full signed-coordinate multi-source BFS recomputes every
light cell. A stronger full BFS baseline uses direct stride neighbor checks.
Both are compared exactly. For an edit batch, the dirty experiment clears the
axis-aligned bounding box of changed cells expanded by 14 in every direction,
clipped to the grid. Each positive light path has at most 14 edges from a
level-15 emitter. A changed light's old or new maximizing path must intersect
a changed source/occluding cell, else the path remains valid in both worlds.
The affected cell is therefore within Manhattan radius 14 of an edit; the
expanded box is conservative. Values outside the box remain exact. Inside,
all local emitters plus the unchanged adjacent outside boundary lights seed
a monotone queue. Attenuation is strictly positive, so these fixed boundary
values and local sources reconstruct the exact field. Decreases are handled
by clearing first rather than retaining stale old values.

All edits are validated before mutation. Duplicate positions use ordered
last-write-wins semantics. Invalid batches leave all blocks/light unchanged.
The pending bitset ensures at most one outstanding queue entry per cell,
with later raises read at pop. It is allocated only on first dirty update.
No-op batches do nothing. The queue and bitset reuse allocations.

Unconditional dirty relighting **regresses** when the dirty box is a large
part of a small world. An experimental conservative selector routes a box
of at most one eighth of the grid to dirty relighting; everything else uses
the optimized full BFS. This threshold is a measured candidate, not a proof
of optimality or an Android default. Full fallback uses no extra bitset
until a dirty update has actually occurred.

## Verification

From this directory with already-installed Rust and Python:

    rustc --edition=2024 --test -C opt-level=2 -C overflow-checks=yes light.rs -o /tmp/block-light-tests
    /tmp/block-light-tests
    rustc --edition=2024 -C opt-level=3 fixture.rs -o /tmp/block-light-fixture
    python3 test_reference.py /tmp/block-light-fixture

Six Rust tests pass: analytic Manhattan fields across center/corners,
occluded wall detours, multi-source removal and boundary reseeding, thin
grids and 600 mixed random batches against both full implementations,
atomic invalid/no-op edits and selection route checks. Four Python fixture
tests pass: exact low-even-nibble decode, missing emitting array rejection
and absent-zero partial handling, altered measured values/materials and
unsupported blocks, snapshot hash and audited-margin structural checks.
Separate independent review used a synchronous relaxation oracle over
1,266 mutation batches and 13,934,979 compared cells, with 1,359 invalid
batches verified atomic.

## Actual official server reference

An authorized separate real Minecraft Java 1.21.8 dedicated server fixture
([official test protocol and aggregate evidence](../mc-headless/qa/BLOCK-LIGHT.md))
created one glowstone at (8,200,8) in a cleared 48³ margin; added an 81-stone
wall at x9, y196..204, z4..12; removed the emitter; and restarted. The
controlled target section origin (0,192,0) is surrounded by at least 16
cleared blocks. Complete private saved-section data was decoded after
each clean stop. The original Rust predictor uses the finite 48³ grid
with the same geometry, independently comparing dirty values against
full BFS on every phase; its wrapper compares all target material IDs and
each explicit low-even packed BlockLight nibble. Air variants are projected
to model air, not claimed identical Minecraft state IDs. Unexpected blocks
or properties are rejected. The QA margin audit independently proves the
exact cleared block geometry (including the original air identity).

    python3 verify_reference.py --model-bin /tmp/block-light-fixture --snapshots /path/to/private-run --report /path/to/private-aggregate.json

The report cross-check uses exact SHA-256 snapshot hashes, official pinned
version/size/SHA-1, exit codes and clear-margin counts; it does not itself
launch Minecraft or authenticate arbitrary user-supplied reports. The
actual fixture used four clean official runs and 442,368 margin block
cells independently audited.

| phase | explicit light cells | nonzero | light/material mismatches |
|---|---:|---:|---:|
| open | 4,096 | 2,958 | 0 |
| wall | 4,096 | 2,754 | 0 |
| emitter removed | 4,096 | 0 | 0 |
| cold restart removed | 4,096 | 0 | 0 |
| total | 16,384 | | 0 |

Each actual stored array was explicit 2,048 bytes, including the two
all-zero arrays. At (10,200,8) the value changed 13→3 after adding the wall.
The wrapper rejects a missing emitting array; a missing zero-layer would
produce partial evidence, never inferred numeric zeros. SkyLight is excluded.
The native restart predictor reconstructs the model from final block IDs;
it does not establish native persistence or update-timing parity.
No official world, raw block/light grid, logs, assets or binaries belong
in this directory.

## Host CPU/queue benchmark

    rustc --edition=2024 -C opt-level=3 -C codegen-units=1 host_probe.rs -o /tmp/block-light-host
    taskset -c 2 /tmp/block-light-host > /tmp/host-paired.csv
    getconf CLK_TCK

Raw final groups: results/host-paired.csv; medians: results/summary.json.
Same fixed synthetic blocks, deterministic toggle sequence, independent
untimed intermediate/full/dirty/selected correctness; final outputs checked
after each measured batch. Prewarmed reusable buffers; 12 groups rotating
all six full/dirty/selected execution orders. Thread CPU ticks are coarse
Linux /proc thread utime+stime at 100 ticks/sec (long even operation batches),
and per-operation wall times are derived from monotonic timers. No unsafe
FFI, no external dependency. These are host-only kernel measurements,
not frame time, phone CPU, energy, or overall process memory.

Paired median wall-time differences relative to optimized full BFS:

| workload | dirty alone | selected | selected CPU ticks |
|---|---:|---:|---:|
| sparse 48³ source toggle | +18.2% | −7.0% (full path) | 0% |
| 48³ wall toggle | +55.8% | +3.3% (full path) | 0% |
| 48³ distant batch | +92.3% | +2.8% (full path) | 0% |
| sparse 64³ | −43.9% | −46.8% (dirty) | −42.9% |
| sparse 96³ | −80.1% | −81.0% (dirty) | −80.7% |
| many emitters 64³ | −65.8% | −67.0% (dirty) | −66.7% |

Large/small-dirty-box cases are strong candidates, but small-world full
fallback still has minor measured wall regressions/noise. Keep the direct
full baseline there; do not turn the experimental selector into a universal
default. The raw dirty path is rejected for the regressing inputs. The
many-emitter case reduced peak pending queue entries 23,268→2,833, yet
queue *capacity* was still 262,144 bytes from initial full recomputation,
with a further 32,768-byte pending bitset on local path. This is not a heap
or RSS saving. Full-only fallback allocates no bitset; a sparse 96³ dirty
path adds 110,592 bytes of flags. A future measured high-water release
policy is independent work. No Android integration/default changed.

Independent source oracle: compile `independent_oracle.rs` with Rust 2024,
`-O -C overflow-checks=yes`, run against frozen adaptive selector. The
reviewer independently compared 1,266 mutation batches and 17,209,173
cells against synchronous relaxation, 1,359 malformed batches rejected
atomically. `python3 independent_actual.py PRIVATE_RUN_DIR` additionally
checks all four actual saved exports, report provenance/hashes and final
closed margin. Never publish the private inputs.
