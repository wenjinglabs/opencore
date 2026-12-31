# Deterministic bounded machine paths and two-hopper reference

Original safe Rust source experiment using the independently tested
inline typed inventories from [inventory-reference](../inventory-reference/README.md).
No APK change, game source, raw world, or mod bundle. This is **not** a
general vanilla hopper, item transport, or mod compatibility implementation.

## Explicit synthetic graph semantics

1–64 enabled, push-only hopper nodes, each with five typed slots and one
successor, either a strictly higher-index hopper or a terminal 27-slot
chest. 1–64 chest sinks. At most one incoming edge per node/sink; invalid
bounds, self/backward edges, fan-in and cycles rejected before allocation.
Only disjoint directed paths are supported; no filters, powered hopper,
pulling, arbitrary sided IO, branching, neighbor searches, NBT components,
or arbitrary machine recipes. Fixture insert/extract operations are
explicit external commands; one authoritative graph tick always conserves
counts of each declared item.

Each model tick processes nodes in ascending index order: decrement
positive cooldown, then if zero attempt one item from the first occupied
slot into the successor. Atomic typed inventory transfer checks room; a
blocked node retains contents and retries on future ticks. Successful
sender gets cooldown 8; a receiving hopper which was empty gets cooldown
8, and its own later visit occurs in that same model tick. This is a
defined synthetic order consistent with the one observed fixture; it is
not evidence of actual vanilla's internal ordering.

- FullScan visits every hopper.
- ActiveSet has a 64-bit active mask and processes set bits in the same
  ascending order. Any hopper with inventory or positive cooldown is
  active, including blocked ones; empty cooldown-zero nodes are no-ops.
  Transfer to a downstream hopper activates it immediately in this tick.
  The visited function reports whether the source remains active, avoiding
  a redundant scan. Tick count always advances by exactly one even if
  there are zero active nodes. No event skipping, altered tick rate, or
  reduced simulation state. All state is bounded and tick/external insert
  paths use no heap allocation beyond the initial fixed vectors.

Ten Rust tests (five inherited inventory tests) cover a directed analytical
two-hopper schedule, exact graph activity invariant and parity over 20,000
random operations/ticks at 64 nodes, per-item conservation, blocked
destination retry, invalid topology and overflow, and restricted fixture
protocol. No runtime policy change is made on a real game.

## Actual controlled official server reference

[QA fixture and results](../mc-headless/qa/HOPPER-CHAIN.md). One fixed
A(8,201,8) -> B(9,201,8) -> chest(10,201,8), both hoppers enabled facing
east, chest north-facing single dry, three supporting stone blocks and
isolated cleared air. Placement order chest/A/B; one externally inserted
plain stone stack of four in A while frozen. No other commands alter
contents. Reference Minecraft Java 1.21.8 server, clean boot/stop/restart.

Frozen actual final run: gametime 94 at insert. A-out offsets 1/9/17/25,
A/B cooldowns 8/7; chest-in offsets 8/16/24/32, A/B cooldowns 1/8.
No coincident edge changes. A empty at 25, chain drained at 32. Rust
FullScan and ActiveSet agree at every modeled tick, including between
samples; 37 actual live observations (initial, offsets 0..34, settled
final at gametime 151) compare exactly, zero mismatches.

**Stored cooldown discrepancy is retained, not called a pass on cooldown
persistence:** in the final valid reference run live A/B cooldowns are
0/0 when frozen before clean save; the closed first NBT snapshot contains
0/6, matching offset 34. Clean restart after settling has live 0/0 and
closed saved 0/0. A prior strict-equality run rejected a different
closed pair, 1/8, consistent with offset 32. No assumed deterministic
stored pair or explanation of internal persistence mechanism. Native
predictor has no pending-cooldown serialization implementation; only
live tick values, final inventories, block topology, and the explicitly
separate actual stored observations are checked.

Two clean exits verified; both saved sections cover 8,192 block cells,
six typed block entities, exact A/B empty and chest four stones.
QA independently audited the 221,184 surrounding block cells; the
wrapper cross-checks the audit counts and hashes, not all surrounding
raw cells. Native trace and official context are compared without
shipping reports/worlds/JARs. Tick samples are post-tick observations,
not proof of within-tick ordering.

## Performance experiment (host only)

CPU-pinned Linux x86_64, Rust 1.97, 12 alternated AB/BA pairs each, 400,000
authoritative ticks per sample. A=full scan, B=active set. Trickle cases
inject four stone into active roots and extract completed four after
each 40-tick cycle (cost included); blocked cases prefill destinations
and retry every tick. All workload checks final tick, count and transfer
totals (per-tick exact state parity separately tested). Results in
[raw final pairs](results/host-paired.csv), [summary](results/summary.json).
Paired wall changes (median of per-pair B/A ratios):

| Workload | Change | B wins/12 |
|---|---:|---:|
| 64 idle | -97.48% | 12 |
| 64, one trickling path | -91.55% | 12 |
| 64, all trickling paths | +3.74% | 4 |
| 64, one blocked path | -71.36% | 12 |
| 64, all blocked paths | +7.18% | 2 |
| 2, one trickling path | -22.65% | 9 |

Logical capacity (including inline struct/vector payload, not physical RSS):
5,048 B baseline versus 5,056 B candidate for 64 nodes and 32 chests.
The CPU monitor reads /proc thread user+system ticks at 100 Hz, so small
samples may round to zero; wall is primary. Idle64 visits 25.6 million
versus 0, sparse64 25.6 million versus 730,000, dense blocked 25.6
million for both. Every tick remains authoritative.

Exploratory first version (archived initial pairs/summary) recomputed
activity with a second source inventory search after visit. Final version
returns activity directly from visit result and removes this duplicate
work; initial and final wall measurements vary with other cloud activity
and are not a direct isolated C-vs-B experiment. Dense2 changed sign
between exploratory/final runs; do not generalize that result. Sparse
64-node wins are robust here. Dense regressions remain; retain full scan
as baseline and active set as a workload-specific candidate, not universal
default. No actual ARM64 timing, peak RSS, phone thermal/power, FPS, or
whole-game percentage claimed. Future selection requires measured
activity density, overhead, exact semantic parity, and device trials.

## Reproduction

From this directory with Rust and standard Python, no network needed:

    rustc --edition=2021 -O -Dwarnings --test chain_main.rs -o /tmp/chain-tests
    /tmp/chain-tests
    rustc --edition=2021 -O -Dwarnings chain_main.rs -o /tmp/chain-model
    CHAIN_MODEL_BIN=/tmp/chain-model python3 -m unittest discover -p 'test_*.py'
    rustc --edition=2021 -O -Dwarnings host_probe.rs -o /tmp/machine-probe
    taskset -c <allowed-cpu> /tmp/machine-probe > /tmp/host-paired.csv

For the strict actual wrapper, provide private QA report and matching
snapshot directory:

    python3 verify_chain.py --model-bin /tmp/chain-model --report <report> --snapshots <directory>

The verifier checks pinned provenance metadata (not cryptographic proof
that the runner actually ran), loopback settings, sample controls, exact
one-tick clock brackets and edge conservation, model parity, and both
snapshot hashes, complete typed block states and block entities. JSON is
size-bounded, duplicate keys and malformed types rejected. Captured
stdout size checking assumes the supplied binary is trusted local compiled
code; no untrusted model binaries. Synthetic Python fixtures exercise
strict schema, corrupted/rehashed snapshot, altered live trace, and
false storage equality claims.

Independent source audit `independent_oracle.rs` verifies 168,000 synthetic
authoritative ticks, 683,815 transfers and 51,214 rejection outcomes across
48 bounded disjoint paths. The independent `independent_actual.py PRIVATE_REPORT
PRIVATE_RUN_DIR` verifies actual live chronology, final typed NBT and the
distinct saved cooldown discrepancy. Root repeated both; no raw saved world
or report included. Preserve discrepancy, never claim pending cooldown
restart equivalence.
