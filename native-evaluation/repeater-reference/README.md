# Isolated repeater timing and bounded due-wheel experiment

Source-only original isolated model, not general Minecraft redstone,
locking, propagation topology, actual pending event persistence or
Java mod execution. No APK change.

## Actual controlled headless reference

Two separate authorized real pinned vanilla Java 1.21.8 server runs,
localhost/no players/no client/render, source
[repeater_timing_fixture.py](../mc-headless/repeater_timing_fixture.py).
Three isolated repeaters facing west, delay settings 1, 2, 4 with separate
stone supports, explicit source redstone block or air. Every observation uses exact input predicate and complementary
powered/unpowered with fixed delay/facing/unlocked and ordered barrier,
all bracketed by equal actual frozen integer game time. One-tick step
must advance exactly one and refreeze. Initial run 41 phase samples +
initial; extended run repeats them and adds 33 samples. Both clean
temporal and restart exits 0; each closed phase audits 110,592 block
states (six authored non-air repeater/support, other air), final input
air/repeaters unpowered verified on restart. No original data/raw logs,
worlds or game JAR published.

Let D be observed delay in game ticks, respectively 2/4/8. Exact
measured intervals (relative integer offsets, inclusive lower,
exclusive upper):

| Authored phase | Powered intervals for D=2/4/8 |
|---|---|
| Input on at 0, sampled 0..10 | [2,11), [4,11), [8,11) (still powered at last sample) |
| Input off at 0, sampled 0..10 | [0,2), [0,4), [0,8) |
| One-tick input pulse on0/off1, sampled 0..18 | [2,4), [4,8), [8,16) |
| Extended re-power at 0 | same observed onset |
| Extended drop0/re-power1 | all powered 0..10 |
| Extended final off0 | same observed fall |

No assumption of other lock/direction/neighbor update cases. The short
sample proves minimum isolated pulse length for those authored delays,
not arbitrary Minecraft pulse stretching.

## Original bounded model

Validated isolated delays D in {2,4,8}. If idle with input unequal to
output, schedule edge now+D; input changes while pending do not replace
deadline. Rising edge turns on even if input fell before due; when input
is off then schedule fall at due+D. Falling edge turns off only if input
still off at due, so re-power beforehand stays on. Reserve 2D overflow
before new schedule; checked exact one-tick advance and invalid node
bounds. No external mutable state. Synthetic independent countdown
oracle over 30,000 ticks /133 nodes and randomized edits compares full
states, every edge and exact pending across full-scan and both wheel
sizes. Actual six relative phase traces verified, MAX overflow atomic.
Three Rust test groups, ARM64 Android object compile-only.

Wheel B uses checked 8 or 16 ring slots, one bit per pending node
and a nonempty word summary per bucket (max4096 nodes/64 words).
Due buckets only, ascending word/bit order; never skip a clock tick.
In 8-bucket mode a delay8 follow-up shares the same slot but only its
same already-extracted word/node; old bucket summary is taken first
and reinserted bits belong to next cycle. Exact independent tests
include this case. Wide 16 mode avoids same-slot reinsertion but
retains twice wheel bitset backing. Not a general scheduler.

## Host performance

4096 isolated nodes with mixed delays2/4/8, 4000 exact ticks/sample.
12 alternating AB/BA pairs each workload and CPU, exact final
state/total edges; wall/CPU and visited counts in raw. A=full scan
16,384,000 visits/sample, B=wheel. All edits included, no rendering.
Final narrow wheel paired thread CPU medians:

| Workload | CPU5 | CPU8 |
|---|---:|---:|
| Idle | −99.77% | −99.56% |
| Sparse (1 rotating edit/tick) | −99.62% | −99.45% |
| 64 rotating edits/tick | −72.15% | −71.86% |
| All-node burst every64 ticks | −80.47% | −79.14% |
| Dense all-node edits/tick | +43.75% | +63.54% |
| Staggered512 edits/tick | −27.50% | −32.78% |

Idle/sparse/rotate/burst 12/12 wins both. Dense tails regress up to
+110.43% CPU5; staggered tails can regress. Wide medians similar,
dense +40/+63%, staggered −37.55/−27.12. Retained Vec backing original
98,304 B, narrow 102,400 B (+4096), wide 106,496 B (+8192);
additional inline Vec headers/summaries, allocator overhead/RSS not
measured. Actual wheel visits 0/3997/255766/258048/4779500/858607 for
these cases, but edit/bookkeeping still costs more in dense. Keep
full scan reference and wheel as optional sparse/idle candidate only.
Initial wide run raw retained (host5/8.csv), final narrow5/8 and
wide5/8.csv 432 pairs total; current source reproduces final. No
physical phone performance or global game tick/TPS claim.

```sh
rustc --edition=2024 -O --test repeater.rs -o /tmp/repeater-tests
/tmp/repeater-tests
rustc --edition=2024 -O probe.rs -o /tmp/repeater-probe
taskset -c 5 /tmp/repeater-probe > narrow.csv
taskset -c 5 /tmp/repeater-probe wide > wide.csv
rustc --edition=2024 -O --target aarch64-linux-android --crate-type lib --emit=obj repeater.rs -o /tmp/repeater-arm.o
```
