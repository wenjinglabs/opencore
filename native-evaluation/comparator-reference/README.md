# Homogeneous stone chest comparator: settled reference and tally candidate

Original source-only model using the existing [typed inventory API](../inventory-reference/README.md).
No changes to frozen item IDs, prior hopper models, APK, gameplay runtime,
official code/assets, or world data. Only one single dry chest, plain stone
64-per-slot ×27 slots, one west-facing compare-mode comparator, one
straight dust and lamp, no side inputs. Fixed homogeneous stack limit.
No generalized mixed-item fullness, subtract mode, side inputs, arbitrary
containers, comparator propagation ordering/timing, XP, mod behavior or
pending-update persistence.

## Actual controlled official server result

[Independent QA fixture](../mc-headless/qa/COMPARATOR-INVENTORY.md).
Chest (8,201,8), comparator (9,201,8) exact west-facing property,
dust(10,201,8), lamp(11,201,8), stone floor and isolated margin.
Prior east-facing calibration was inert and rejected, not used as
fullness evidence. Inputs authored as canonical slots full ascending,
then partial slot then empty. Each frozen inventory edit verified
exact command list, ordered barrier and contents; unfreeze then
40 requested tick settle, freeze and recheck typed Items, comparator
integer OutputSignal, exact dust/powered/lit controls. Clock evidence
checked, but this is settled behavior, not temporal response mechanism.

| Authored total stone | 0 | 1 | 64 | 123 | 124 | 864 | 1727 | 1728 | 0 | 124 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Observed output/dust | 0 | 1 | 1 | 1 | 2 | 8 | 14 | 15 | 0 | 2 |

Comparator powered and lamp lit exactly iff output >0. The sampled
homogeneous mathematical model fits these observations: empty→0,
otherwise 1+floor(14×total/1728). Integer arithmetic, validated 0..1728
bounds; formula interpolation at unsampled totals is a synthetic
prediction, not proof all actual states or mixed inventories behave
the same. The QA recorder did not assume formula.

Rust scan and cached tally both exactly match all 10 frozen settled
samples, typed stone slots/count, output/dust/flags, zero mismatches.
Two clean exits and restart same settled final 124 (slot0=64, slot1=60),
OutputSignal2, 8192 saved target block cells and four typed BEs exact,
QA enclosing 221184 block cells audit cross-checked via aggregate,
not full raw margin re-read. Native predictor does not model clock,
save/load or pending update serialization; wrapper independently
validates actual clock/settle/closed provenance.

## Cached vs scanned exact tally

One-byte stone count per stack in unchanged validated typed Stack.
A scans all 27 slots to calculate count when sampled, B retains a checked
invariant u16 sum, changes on successful explicit slot replacements.
Only plain stone accepted; unsupported item/out-of-bounds or total
>1728 reject before any mutation. Replacement is external authored edit
(not conserving inventory transaction); canonical set-total prevalidates
total then writes changed slots. One tally cache, no heap allocations.
Slot data always remains authority; cached total cannot be directly
assigned externally. Full scan and cached states/digests compared,
all 1729 homogeneous totals exhaustively tested against independent
threshold integer formula; 100,000 random valid/invalid synthetic
single-slot edits, arbitrary slot fill order, exact array/count/outputs.
Nine Rust tests (5 inherited), four Python synthetic protocol checks.

Host paired synthetic benchmark (2,000,000 operations/sample, 12 AB/BA
pairs, pinned x86_64, Rust1.97), A full scan, B cached. Random plain
stone edits where indicated; read signal on each read operation;
cache invariant and exact digest/final slots confirmed. Positive wall
means regression; [raw](results/host-paired.csv),
[summary](results/summary.json).

| Case | Paired median wall change B/A | Wins/12 |
|---|---:|---:|
| Empty repeated read | -95.66% | 12 |
| Full repeated read | -92.66% | 12 |
| Sparse edit + repeated read | -85.29% | 12 |
| Every-operation edit + read | -71.06% | 12 |
| Edit only | +20.89% | 2 |

Inline stack array + tally capacity 108→110 bytes. Not physical RSS,
CPU thread counters 100 Hz coarse on short samples; wall primary.
Read-heavy gains are synthetic; pure writes regress so **do not switch
universally**, retain full scan baseline and bounded cached tally as
candidate if repeatedly sampled. No ARM64 performance, actual device FPS,
thermal/power, generalized Minecraft percentage claim. Further
integration must tie tally update to every actual successful slot
mutation and version/serialization checks.

## Reproduction

Local Rust/Python, no network:

    rustc --edition=2021 -O -Dwarnings --test comparator_main.rs -o /tmp/comparator-tests
    /tmp/comparator-tests
    rustc --edition=2021 -O -Dwarnings comparator_main.rs -o /tmp/comparator-model
    CMP_MODEL_BIN=/tmp/comparator-model python3 -m unittest discover -p 'test_*.py'
    rustc --edition=2021 -O -Dwarnings host_probe.rs -o /tmp/comparator-probe
    taskset -c <allowed-cpu> /tmp/comparator-probe >/tmp/comparator-pairs.csv

Actual private QA inputs:

    python3 verify_comparator.py --model-bin /tmp/comparator-model --report <report> --snapshots <directory>

Strict exact server pin/config, geometry, typed OutputSignal and stack
identities/count limits, frozen authored edit and settle commands/clock,
circuit state, hashes/full snapshot compare. Coherent different actual
signal is model mismatch rather than forced formula. Bounded JSON
duplicate rejection. Native stdout cap assumes trusted locally compiled
binary. Metadata alone cannot authenticate actual server execution;
retain independent QA provenance. Exclude raw reports/worlds/JARs.
