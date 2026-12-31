# Four-phase due-wheel for isolated observer pulses

Source-only candidate for the approved narrow
[observer reference](../README.md), not a general redstone simulator
or production/APK integration. The root full scan, active bitset
and adaptive exact-count models are unchanged. No actual game timing,
neighbor coupling, orientation logic, pending-pulse persistence,
mod compatibility or skipped/retimed ticks.

## Exact bounded algorithm

A watched boolean change when idle reserves both edges through
now+4 using existing public Node::edit, starts powered at +2 and
ends at +4. Edit before/during pulse updates watched only and does
not extend/rearm deadline; same-value no-op. This is the controlled
vanilla 1.21.8 observed single, pre-coalesced and active-pulse traces
in the parent reference, not general observed behavior. No new
official run in this experiment.

- Same exact Node array (watched, powered, absolute optional due).
  Four fixed phase bitset vectors indexed by due & 3, **exactly one
  pending bit across phases per node with due**, none if idle.
  In this model due is always current+1 or +2; on edge schedules
  separate phase due+2; an old idle edit has already checked that
  off-edge can be represented. Each phase holds its exact bit count.
- Additional one u64 per phase summarizes which of at most 64
  **64-node words** are nonempty. These 32 bytes are group metadata,
  not extra pending-node events/buckets. Edit marks a word only on
  transition from empty; pending/powered edits never touch bits or
  counts. Empty due phase steps O(1) by exact count. Nonempty due
  phase iterates only its set word bits in ascending order, then due
  node indices in ascending order. Clear each due word once, process
  actual due nodes only (no inactive/other-phase node visits).
  On edges accumulate requeued bits per word into the distinct
  due+2 phase; off edges clear due. Other phases remain unchanged.
  Counts and word masks always exactly reconstructed by invariant.
- Two optional variants: bit traversal (due_bits) and full-word
  fast path (due_full_word, sequential slice only if all 64 bits
  due; partial last word never includes padding). Both process the
  same ascending node order. No approximate or inferred material.
- Step computes checked next absolute tick before mutation;
  advances exactly one even if no due nodes, never jumps. On-edge
  checked absolute off deadline uses pre-reserved +4; off at
  u64::MAX is legal, next tick overflow refuses. Idle edit that
  cannot reserve +4 refuses without changing watched/pending.
- Optional diagnostic `step_ordered(&mut [u16])` preflights exact
  due count and output capacity before any mutation; returns due
  indices, unchanged unused suffix. No arbitrary callback or extra
  allocation; too-small output returns Bounds atomically. Normal
  step is monomorphized without trace writes.

## Correctness and reproduction

```sh
rustc --edition=2024 -O -C overflow-checks=yes --test wheel.rs -o /tmp/observer-wheel-tests
/tmp/observer-wheel-tests --test-threads=1
rustc --edition=2024 -O -C overflow-checks=yes probe.rs -o /tmp/observer-wheel-probe
taskset -c 5 /tmp/observer-wheel-probe > results/host5.csv
taskset -c 8 /tmp/observer-wheel-probe > results/host8.csv
python3 summarize.py
rustc --edition=2024 -O -C overflow-checks=yes --target aarch64-linux-android --emit=obj probe.rs -o /tmp/observer-wheel-arm.o
```

6 Rust tests pass (3 parent, 3 new). Three controlled actual relative
patterns repeated at all phase residues, exact watched/powered/due;
161,200 randomized ticks over 1/63/64/65/137/4096 nodes, all Node
states and ascending due indices checked with independent absolute
first-change interval and all original A/B/C paths. Dense bursts,
partial/full words, same-value/pending edits, near-u64::MAX reserved
on/off, invalid node/bank size, trace short refusal exact bit/count/
group snapshot and zero written suffix. ARM64 Android object compiled,
not linked or run on device.

## Host experiment

4096 nodes, 4000 authoritative ticks each, exact root workloads
idle/sparse/64 rotating/dense burst every64/all edit every tick,
plus staggered 1024 edits per tick and rotating near maximum clock.
Boundary attempts starting max-4000 include exactly 192 final idle
edit overflow refusals; final tick reaches max, next step refuses.
All paths verify every actual step's full Node state and both due
trace vectors against ascending expected due indices outside timing.
Timed paths match edits/refusals, edges, nonempty steps and final
digest, exact ordered trace digest recorded from the separate
verification. Work.visited counts Node visits, not bitset words or
CPU operations: due wheels visit exactly the due node count.

Ten balanced five-way orders per scenario on CPU5 and CPU8
(700 final timed runs, equal warm-up and edit/step work; each path
twice per position). Thread CPU nanoseconds and monotonic wall.
Logical Vec backing capacities and inline structs measured, not
allocator overhead or process RSS. Old full 98304 B, fixed/adaptive
98816 B, due wheel 100352 B; on this x86_64 host old inline 64 B
and final wheel176 B (including 32-byte phase word masks). Total
selected backing+inline +1648 B vs active; same Node state.
Sparse/idle word-summary metadata preflight bounded by node count,
no additional per-node bit beyond one due phase bit.

Initial word-scan trial (without group summaries) is retained:
700 timed runs, exact same algorithm and workload except scanning
all words of a nonempty due phase. Sparse regressed vs fixed in
that trial (+35..69% medians on CPU5, +4..7% CPU8), motivating
summary masks. Source reverse patch and hashes retained. Trial and
final runs are not paired against each other; compare each against
its within-run fixed baseline, not a cross-run absolute speed claim.
All final and prior raw evidence under [results](results).

## Final evidence and decision

Full-word masked due wheel paired median CPU deltas at CPU5/CPU8:

| Workload | Versus full | Versus fixed active | Versus adaptive | Due node visits |
|---|---:|---:|---:|---:|
| Idle | −99.92 / −99.86% | −84.46 / −82.64% | −85.82 / −91.17% | 0 |
| Sparse | −99.57 / −99.44% | **−59.01 / −69.48%** | −67.47 / −73.89% | 7996 |
| Rotating64 | −83.63 / −87.50% | −28.43 / −39.78% | −39.34 / −60.33% | 511744 |
| All burst/64 ticks | −83.56 / −88.11% | −30.84 / −51.59% | −43.86 / −54.45% | 516096 |
| All edits every tick | −1.66 / −8.24% | −27.17 / −24.08% | −38.03 / −38.89% | 8192000 |
| Staggered1024 | −26.22 / −24.59% | −26.16 / −24.58% | −56.04 / −56.94% | 2710686 |
| MAX boundary | −81.26 / −77.56% | −12.17 / −22.84% | −27.71 / −20.75% | 511616 |

Sparse and idle improve all 10/10 pairs vs fixed and adaptive on
both affinities. Compared with fixed sparse complete-loop CPU5
80.47→33.13 ns/tick, CPU8 55.66→17.33 ns/tick, not actual server
tick latency. Actual full scan visits 16,384,000 nodes per run;
fixed sparse 15,994 and dense 16,384,000. The due wheel skips only
non-due node work, not authoritative ticks. Full-word branch
relative to masked bit-only during dense is −18.18 / −13.69%
paired medians (bit-only vs full dense regresses +19.50/+3.49%).
This supports testing the full-word branch; avoid assuming that
halving visits halves CPU because all edits and scheduling overhead
remain.

Dense vs original full remains weak (6/10 and 8/10 wins, worst
+12.7/+42.1% CPU); staggered CPU8 worst +159.9% vs full and
MAX boundary CPU5 +70.6% vs fixed, so tail/host variability and
extra metadata matter. Raw loss/outlier data retained. All exact
control traces, edge ordering and near-overflow behavior match,
not general redstone or Minecraft performance proof.

**Decision:** strong next isolated scheduler candidate (especially
sparse, idle and active-set-heavy pulse banks); full-word summary
variant merits actual device evaluation. Keep original full,
fixed and adaptive implementations; no universal default or
production integration from host alone. No skipped ticks, no
arbitrary observer interactions, no FPS/thermal/memory RSS claim.
