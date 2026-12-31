# Isolated observer pulse reference and active scheduling experiment

Not a generalized Minecraft redstone/neighbor system, not APK game
integration. A single original model of one watched boolean state per
isolated observer. No orientation mechanics, inter-observer coupling,
unloaded pending events, arbitrary block updates, persistence of pending
pulses, entities, mods or actual Minecraft tick skipping.

## Observed actual vanilla 1.21.8 headless behavior

With prior owner EULA acceptance, the existing pinned official local
server (Java21, localhost/no players, no client / no renderer) was run in
a fresh controlled disposable world by
[observer_timing_fixture.py](../mc-headless/observer_timing_fixture.py).
First preflight attempt lacked the required existing empty directory and
did not start; actual run then passed temporal and clean restart, both
exit 0. Source/watched block changed between authored stone and air.
Complementary exact powered=false/true observer facing=east predicates
and ordered barrier; every sample bracketed by equal **actual integer
game time**, each one-tick step advances exactly one and refreezes.
Each of the three trials had 11 samples from offset0 to10.

| Authored watch changes at relative ticks | Measured powered offsets |
|---|---|
| 0 only | 2, 3 |
| 0, 1 (another change before pulse) | 2, 3 |
| 0, 3 (another change during pulse) | 2, 3 |

All other sampled ticks in these trials were confirmed unpowered; the
last stable watched state was stone. Save/flush and restart preserved the
final settled observer and watched position. Both closed 48³ margins
(110592 block cells each) independently checked exact state/properties
and outside air. No private world, source log, original data or server
JAR published. This is a small observed contract, not every observer
behavior, and no server throughput claim.

## Original exact small model

Change while idle schedules on at now+2 and off at now+4 in game ticks,
changes before/during existing pulse update the watched state but not
the pulse deadline. Same-value edit no-op. Checked four-tick overflow
before idle mutation; advancing max tick refuses without state change.
Extending this model to simultaneous real neighbor events or saved
pending ticks needs new real fixtures.

Full scan (A) visits every isolated observer per authoritative tick.
Fixed active (B) keeps a bit while a future edge exists; same ascending
index ordering of active nodes. Optional adaptive (C) considers exact
active count: >=25% of the bank uses full scan, otherwise skips proven
inactive nodes. All advance exactly one tick; no change to tick order,
time or semantics. Candidate v3 updates bitset only when a newly
scheduled node becomes active or its off edge clears it. B/C use one
bit per node + Vec header, C exact inline count. No automatic use in
production.

Three Rust test groups: exact three actual relative traces; 50,000
ticks/137 nodes (6.85M node-time observations), independent absolute
on/off interval model, randomized edits and full state parity among
A/B/C; bounds and near-u64-max exact mutation-free overflow. ARM64
Android object compiled; no physical execution.

## Host paired benchmark

4096 independent nodes, 4000 authoritative ticks/sample, all edits and
scan/bitset work included, no rendering. 12 alternating AB/BA pairs per
scenario per CPU and per candidate; every final Node snapshot and total
edges exact outside timing. Idle, single rotating change, 64 rotating
changes, all-node burst every 64 ticks, and all-node edits every tick.
Thread CPU nanoseconds. A visits 16,384,000 nodes in every case;
fixed B visits respectively 0, 15,994, 1,023,616, 1,032,192, 16,384,000.
Adaptive may visit additional inactive nodes in dense/burst phases.

| Workload | Fixed v3 CPU5/8 paired median | Adaptive v3 CPU5/8 paired median |
|---|---:|---:|
| Idle | −99.63 / −99.65% | −99.76 / −99.67% |
| Sparse | −99.21 / −99.28% | −98.74 / −99.38% |
| Rotating | −86.96 / −79.23% | −87.78 / −85.44% |
| Burst | −91.46 / −89.38% | −89.67 / −91.30% |
| Dense | +9.42 / +16.96% | +8.43 / +5.68% |

All 12 pairs each sparse/idle/rotating/burst improved for both on both
affinities; dense can regress (adaptive worst +26.59/+25.81%).
Retained Vec backing 98,304→98,816 B (+512 B) plus fixed inline
metadata, not process RSS. Exact adaptive count reduces some dense
regression but is not a universally better default. Retain dense
reference and optional active/adaptive candidates pending actual
workload and device measurement. No game or FPS improvement claim.

Raw 600 pairs across three trials: initial fixed (host5/8.csv);
second attempt exact count/density dispatch with repeated bit updates
(fixed5/8.csv and adaptive5/8.csv; dense +54–84%); final v3 only due
transitions update bits (fixed-v3-5/8.csv and adaptive-v3-5/8.csv).
Earlier trials retained for transparency; current source reproduces
final v3 only. Logical-byte counts exclude allocator and process.
No actual user world data in any CSV.

Reproduce source only:

```sh
rustc --edition=2024 -O --test observer.rs -o /tmp/observer-tests
/tmp/observer-tests
rustc --edition=2024 -O probe.rs -o /tmp/observer-probe
taskset -c 5 /tmp/observer-probe > fixed.csv
taskset -c 5 /tmp/observer-probe adaptive > adaptive.csv
rustc --edition=2024 -O --target aarch64-linux-android --crate-type lib --emit=obj observer.rs -o /tmp/observer-arm.o
```
