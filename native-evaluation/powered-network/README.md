# Powered machine paths: additive synthetic scheduler

Separate source-only integration of the [unpowered path scheduler](../machine-network/README.md)
and [isolated powered hopper](../powered-hopper-reference/README.md).
The earlier source, previous benchmarks and actual two-hopper saved cooldown
discrepancy stay unchanged. This adaptation does not alter the APK or
native gameplay, and it is not evidence of multi-hopper powered vanilla
compatibility.

## Explicit supported contract

Same bounded topology as prior original network: 1–64 hopper nodes, one
successor per node (strictly greater-index hopper or terminal chest),
1–64 chests, at most one predecessor per successor. Reject invalid
bounds, cycles/backedges, self edge and fan-in before allocation;
no power propagation, arbitrary redstone ordering, filters, pull, branches,
or executable mods. Uses prior typed inline inventory API and atomically
conserves per-item counts on every authoritative tick. External fixture
insert/extract operations explicitly change totals. External idempotent
direct power updates change only a synthetic boolean gate without advancing
time or moving inventory.

Process ascending node indexes; positive cooldown decrements even when
powered. Power disables the node's **own outgoing** transfer. Incoming
push into powered hopper is an explicitly chosen synthetic rule (whether
or when this happens in vanilla multiple-node topology is unverified).
Receiving an item when empty sets its cooldown8, then its own later visit
in this model tick decrements that cooldown. Nonempty powered cooldown-zero
receiver can accept an incoming transfer without doing any own update.

The exact active condition is cooldown > 0 OR (unpowered AND inventory
nonempty). Recompute at external power/insert and successful incoming
transfer; newly active downstream bit enters same tick, and powered,
nonempty zero-CD receiver remains inactive. Every authoritative tick
advances one even if all nodes' update bodies are proven no-ops. FullScan
and ActiveSet have identical topology, slot order and transfer semantics.

## Verification

17 Rust tests (5 new, 12 inherited), including:
- one-hop 52-tick exact cross-model parity with the isolated powered
  reference already independently validated against the actual 35 frozen
  observations, and two same-time power toggles at the matching phase
  boundaries (not another actual server execution);
- directed empty/locked receiver, incoming push, expiry, no-op, resume;
- 30,000 independent homogeneous stone scalar oracle network steps at
  64 nodes, including external inserts/extracts and toggles. At each step
  compare counts, CD/power, exact visited count, transfers, clock,
  active bit invariant, full slot parity, conservation;
- 12,000 mixed-item dynamic power steps at 64 nodes comparing all
  slots and per-item conservation across baseline/candidate;
- invalid topology/node bounds and clock overflow rejected atomically.

## Host synthetic A/B experiment

CPU-pinned Linux x86_64, Rust1.97, 12 alternated AB/BA pairs, 200,000
authoritative ticks/sample. A=full scan and B=active bitset. All workloads
32 two-node paths (64 nodes), each root seeded with four stone; constant
all-locked, one unlocked path, all enabled, and rotating eight enabled
paths per 40-tick cycle. Active paths drain terminal chest and refill
empty enabled roots; dynamic toggling overhead included. Equal transfer
counts/final totals/time checked in each pair; per-tick exact equivalence
separately proven by tests above.

| Workload | Paired median wall change B/A | B wins/12 |
|---|---:|---:|
| Fully locked | -97.47% | 12 |
| 1 unlocked path | -89.66% | 12 |
| All enabled | -7.70% | 8 |
| Rotating 8 unlocked paths | -48.55% | 12 |

[Raw paired samples](results/host-paired.csv) and
[summary](results/summary.json). 12.8 million full-scan visits each;
candidate zero fully locked, 365,000 mostly locked, 11.68 million all
enabled, 2.92 million rotating. Logical capacity 5,048 vs 5,056 bytes
(inline struct and vector backing estimate, not physical RSS). Coarse
100-Hz thread CPU counters may quantize short samples to zero; wall is
primary. Prior unpowered dense and blocked workloads regressed, so no
universal switch or adaptive density threshold inferred. These strong
idle/locked and rotating wins justify a workload-specific candidate for
future matched device and whole-engine profiling, not FPS, energy,
memory, ARM64 or actual Minecraft speed claims.

Reproduce locally, without network/assets:

    rustc --edition=2021 -O -Dwarnings --test network_test.rs -o /tmp/powered-network-tests
    /tmp/powered-network-tests
    rustc --edition=2021 -O -Dwarnings host_probe.rs -o /tmp/powered-network-probe
    taskset -c <allowed-cpu> /tmp/powered-network-probe > /tmp/powered-network-pairs.csv

No actual reference private report or raw game material included.

Independent source oracle `independent_oracle.rs` (Rust 2021,
`-O -C overflow-checks=yes`) verifies 168,000 mixed-item authoritative ticks,
189,237 transfers, 46,642 exact rejections, 48 bounded topologies and
randomized power changes against exact active bits, slots and cooldowns.
Root repeated the test; not general actual Minecraft machine-network behavior.
