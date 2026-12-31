# Exact normalized mixed-item comparator reference

Original source-only extension of the
[homogeneous settled comparator experiment](../comparator-reference/README.md).
No prior ItemId/registry mapping changed, no executable game source, raw
world files, APK or gameplay integration. Only same single north-facing
dry chest, west-facing compare-mode comparator, straight dust and lamp
in an isolated physical circuit. Exactly three observed plain item IDs
and declared limits: minecraft:stone 64, minecraft:egg 16, minecraft:wooden_shovel 1.
No arbitrary components/durability/NBT, alternative item stack sizes,
mod items, other inventories, side inputs, subtraction or tick ordering
claims. External stage and slot replacements are authored controls,
not conserving item transactions.

## Actual controlled reference

[QA proof](../mc-headless/qa/MIXED-COMPARATOR.md).
Pinned official Java 1.21.8 dedicated-server. Chest(8,201,8),
comparator(9,201,8), dust(10,201,8), lamp(11,201,8), stone floor and
cleared margin. Each frozen authored slot edit verified exact IDs/counts
and commands, unfreeze, settle 40 requested ticks, freeze and recheck.
QA did **not** assume a formula. Comparator block entity OutputSignal
int, dust signal, powered and lamp states verified separately.

| Stage | Actual raw count | Derived normalized units | Actual signal/dust |
|---|---:|---:|---:|
| empty | 0 | 0 | 0 |
| stone_two | 2 | 2 | 1 |
| egg_two | 2 | 8 | 1 |
| shovel_two (two slots) | 2 | 128 | 2 |
| stone64_egg14 | 78 | 120 | 1 |
| stone64_egg15 | 79 | 124 | 2 |
| mixed_triple | 81 | 192 | 2 |
| mixed_near_full | 728 | 1724 | 14 |
| mixed_full | 729 | 1728 | 15 |
| empty_again | 0 | 0 | 0 |
| mixed_triple_again | 81 | 192 | 2 |

Near-full repeats full stone/egg/shovel triplets across all27 slots
except egg slot1 has15, full fills that egg to16. Two raw items do
not always mean same fullness. Final stage exactly three stacks
64 stone,16 eggs,1 wooden shovel, raw81, actual output2. Both Rust
scanned/cached projections exactly match all 11 observed settled
samples (slot identities/count, item+stack count, output/dust/powered/
lamp), zero mismatches. Derived normalized units are model arithmetic
(not measured from server). Actual clock validates frozen edits and
settling only; model does not simulate transition times.

Two clean save/exit boots; 8192 target block cells and four typed BEs
exact, final/restart inventory and output signal2 persisted. QA's
221184 surrounding block cell audit cross-checked via aggregate;
not whole raw margin reinspection by this wrapper. Native pending
comparator update persistence/timing unimplemented.

## Model and exact cache invariant

Local typed closed enum and Stack constructor (private fields, validated
positive count ≤ limit), no copying prior stable numeric item IDs or
registry-v2 state IDs. Inline 27-slot array. With these three denominators,
choose common denominator64: normalized contribution per slot is
count×(64/limit), i.e. stone count, egg4×count, shovel64×count.
Each slot contributes 0..64, maximum total1728. For this controlled
settled subset, model fits observed signal samples: zero units→0,
otherwise 1+floor(14×units/1728). Exact integer arithmetic, no
floating rounding/platform differences. This is interpolation across
unsampled configurations, not a claim all actual states or other items
follow it. Positive signal maps to powered comparator and lit lamp,
dust power equals signal only for tested circuit.

A scans the normalized units of typed slots per signal query. B maintains
a private bounded u16 tally, subtracting old slot contribution and
adding new only on successful exact changed slot replacements. No
heap allocation in either, no external mutable slot reference, no-op
replacement no tally change. Complete stage arrays prevalidated by
typed Stack construction before application; invalid slot/count/
unknown item rejected with unchanged state. No general inventory
transfer APIs added. Four Rust tests: all1729 mathematical unit
thresholds independently derived, every allowed count/denominator
identity, exact authored stage sequence, 100,000 random valid/invalid
mixed slot writes against independent rational sum, full slot parity
and atomic rejection. Four Python synthetic fixture tests verify exact
types/limits/clock/commands, coherent divergent observed signal
reported as model mismatch, corrupted/rehashed saved item identity.

## Host performance synthesis (matched exact state)

12 AB/BA pairs per case, 2,000,000 operations/sample, CPU-pinned
Linux x86_64 Rust1.97. A scan vs B cached arithmetic on exactly the
same typed mixed slots/edits/query checks. Repeated reads of unchanged
empty/mixed full, sparse edit/read, every edit/read, and write-only.
All matched final slot identity/count digests and read accumulations
equal; per-operation parity tested separately. [Raw pairs](results/host-paired.csv),
[summary](results/summary.json).

| Workload | Paired median wall change B/A | B wins/12 |
|---|---:|---:|
| Empty read | -95.69% | 12 |
| Full mixed read | -95.26% | 12 |
| Sparse edit + read | -89.41% | 12 |
| Every edit + read | -65.72% | 12 |
| Edit-only | -2.31% | 7 |

Inline capacity 54→56 B, not allocator/RSS. Write-only essentially
flat/noisy in this run, 5/12 regress and inclusive paired p95 regression
~36.99%; previous homogeneous write-only regressed median20.89%.
Retain full scan baseline, optional cache only for repeated reads if
integration maintains invariant on every real authorized mutation.
No universal conversion, ARM64 timing, actual game FPS/power/thermal
or whole-game percentage claims. Coarse 100 Hz thread CPU counters
quantize short samples; wall primary.

## Reproduce with local Rust/Python

    rustc --edition=2021 -O -Dwarnings --test mixed_main.rs -o /tmp/mixed-tests
    /tmp/mixed-tests
    rustc --edition=2021 -O -Dwarnings mixed_main.rs -o /tmp/mixed-model
    MIXED_MODEL_BIN=/tmp/mixed-model python3 -m unittest discover -p 'test_*.py'
    rustc --edition=2021 -O -Dwarnings host_probe.rs -o /tmp/mixed-probe
    taskset -c <allowed-cpu> /tmp/mixed-probe >/tmp/mixed-pairs.csv

Strict reference comparison with independently captured local private report
and snapshots (not part of source):

    python3 verify_mixed.py --model-bin /tmp/mixed-model --report <report> --snapshots <directory>

Wrapper shares exact physical circuit and metadata helpers from prior
homogeneous experiment, but uses independently declared typed mixed
stages. Exact pinned server metadata/loopback settings, geometry,
three authored stack limits, every stage/command/clock and typed
inventory, native model rational sum and observed signals, hashes/full
target section cells and saved BEs. JSON bounded and duplicate-key
rejection. Captured native output cap assumes trusted compiled local
binary, no untrusted model execution. Report metadata alone cannot
authenticate an actual server run; retain independent QA provenance.
Raw official reports/world/JAR excluded.
