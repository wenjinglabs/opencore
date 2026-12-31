# Synthetic entity layout: AoS vs SoA, fixed 20 updates

Original synthetic fixed-point experiment, **not Minecraft physics**. Both
layouts represent exactly the same logical position/velocity, age and grounded
flag plus cold ID/owner/kind/variant/flags/tag. All motion constants (integer
gravity step8, rational horizontal drag224/256 or250/256, coordinate/speed
bounds, flat ground collision and saturating age) are arbitrary for this
experiment. Twenty fixed updates per unit of work; no variable dt, entity
interactions, real collisions, AI, networking, or Android/whole-game claim.

AoS stores a repr(C) Entity record (56 bytes on host). SoA uses separate
contiguous hot vectors, plus identical 24-byte Cold records. SoA fused updates
each entity; SoA split performs horizontal X and Z, vertical, then age passes.
Both horizontal passes read the old grounded flag before vertical updates.
Exact logical state at every step is the same. Hot state remains integer;
metadata unchanged, bounds validated. Counts are capped at 262144, access
outside length returns None and mismatched reset is rejected without mutation.

## Tests and measurement

    rustc --edition=2024 --test -C opt-level=2 -C overflow-checks=yes layout.rs -o /tmp/entity-layout-tests
    /tmp/entity-layout-tests
    rustc --edition=2024 -C opt-level=3 -C codegen-units=1 host_probe.rs -o /tmp/entity-layout-host
    taskset -c 2 /tmp/entity-layout-host > /tmp/entity-layout-host.csv

Four tests pass: every entity field at every one of 20 steps through seeded
small/medium inputs and air/ground/mixed workloads, boundaries+age,
malformed input, bounded access/reset. Exact cold metadata parity is checked
too. Benchmarks additionally compare all entity fields at each untimed
step on the full workload sizes and verify the final state after every
timed repetition. Reset and result comparison are outside measured
20-step windows. Twelve groups rotate six permutations of AoS, SoA fused,
SoA split. Wall uses monotonic timers; Linux thread CPU ticks via proc at
100 Hz are coarse, especially smaller windows. Reused vectors; payload
capacity and fixed wrapper headers measured separately, not RSS,
allocator overhead, JVM or actual game working-set memory.
Results: results/host-paired.csv and results/summary.json.

| host workload | SoA fused paired wall | SoA split paired wall | SoA split CPU ticks |
|---|---:|---:|---:|
| mixed 4,096 | +12.9% | +5.6% | −29.2% (very coarse) |
| mixed 32,768 | +6.4% | +4.1% | +4.5% |
| airborne 32,768 | +17.3% | +7.3% | 0% |
| grounded 32,768 | +39.3% | +14.2% | +16.7% |
| mixed 131,072 | +5.8% | −7.2% | −12.7% |

SoA hot+identical cold payload capacity 53 bytes/entity vs AoS56 bytes:
for 131,072 entities 6,946,816 vs 7,340,032 bytes (−393,216 bytes,
−5.36%). SoA has 216 bytes of vector headers vs AoS24 bytes; at tiny
counts header/storage allocator costs may outweigh savings. No allocator
metadata or process-memory measurement.

**Decision: reject universal SoA conversion.** The synthetic layout saves
some padding bytes, but most measured workloads regress; split SoA only
showed a modest improvement on the largest mixed case (9/12 wall wins).
Keep AoS as baseline and use this experiment to motivate measured hot/cold
fields, branch/grounded specialization, and better vectorization on an
actual entity workload, not to justify a broad engine rewrite.
No APK/game integration or mobile efficacy claimed.

Independent exact integer oracle source `independent_oracle.rs`, compile
with Rust 2024 `-O -C overflow-checks=yes`: verifies 6,504,336 full entity
steps across AoS and both SoA paths, boundary/cold metadata and invalid/reset
behavior. These are original synthetic fixed updates, not Minecraft physics.
