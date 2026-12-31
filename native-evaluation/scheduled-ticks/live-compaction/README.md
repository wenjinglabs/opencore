# Explicit live compaction for indexed scheduled-tick heap

An isolated memory-pressure experiment on the approved
[indexed heap](../indexed-heap/README.md). Original approved source
is **not modified**. The generator pins exact base/dependency hashes
and appends the extension into a fresh temporary build module (only
module path rewrites for pinned dependencies). This is not Minecraft's
scheduler, rewinding/retiming/skipping ticks, or production/APK update.

## Contract

The existing stable slab indices and heap IDs are private. External
tokens are key + insertion serial, scoped to one existing queue.
After a large burst, a queue may keep some far-future events while
holding large vacant-slot/heap capacity. Existing empty-only release
cannot be used with any live events.

- Explicit `compact_live(CompactLimits)` only. Caller must be at a
  safe phase, outside any event callback. Refuse if current due set
  has not been exhausted (root due == now), or if empty (use existing
  release_empty_capacity). No automatic compaction or tick skip.
- Validate entire old shape without allocation: bounded counts,
  exact heap order, each occupied node's stored heap position/ID,
  absolute due >= now and serial < next unless exhausted, occupied
  count, vacant free list and cycle-free full coverage, and exact
  key→slot map bijection. One map traversal: each distinct key must
  equal its occupied node key and its exact heap position/ID;
  old heap positions give unique IDs and map count == live, so
  injection is complete. Assume the same consistent Ord contract
  as the approved queue. Corrupt shape refuses, never reinterpret.
- Preflight **full old + both new vector backings** using actual
  existing Vec capacities and checked integer arithmetic; require
  explicit maximum peak vector requested bytes and minimum savings
  (strict gain even if min=0). No allocation of a second BTreeMap
  or hidden serial scratch. Existing old BTreeMap is retained
  unchanged in backing throughout, so full additional queue heap
  request is exactly the two vectors. Its node allocation size is
  not exposed by std; the explicit cap is old+new **vector** bytes,
  not a pretend known whole-queue physical allocation. To guarantee
  a caller-wide requested budget it must separately account for
  its existing key index/other resident allocations. Actual full
  queue requested backing is independently measured below.
- `try_reserve_exact` both replacement Vecs; check reported new
  capacities and actual old+new requested sum again before any
  copying. Allocation/Budget/NoGain leaves original state intact.
  Allocator rounding/temporary internal copies and physical OOM
  are not guaranteed. Use replacement heap as in-place serial-sorted
  index scratch, reject duplicate live serials without another
  allocation; restore its heap-position IDs before commit.
- New slot ID = old heap position. New slots hold exact same Event
  records and position in the same heap order, no changed due,
  priority, key, serial or emission order. In a final infallible
  phase update existing BTreeMap **values** via one traversal,
  old slot ID → its prevalidated old heap position (new ID), then
  publish new vectors and reset free head. No repeated map lookup,
  key/map allocation or live event deletion. Drop old backing only
  after replacement built and validated. No deferred tombstone,
  duplicated live record or hidden queue reconstruction. Internal
  slots become exactly live, vacant count zero. Exclusive mutable
  borrow prevents observers from seeing half-published maps.
- Preserve now, next serial (including exhaustion), emitted-order
  semantics, old token validity, peak metrics, logical event count.
  Explicit compact report includes old/new/peak vector bytes and
  capacities. Later inserts/reuse may expand backing again.

## Reproduce and correctness

```sh
BUILD=$(mktemp -d)/generated
python3 prepare.py "$BUILD"
rustc --edition=2024 -O -C overflow-checks=yes --test "$BUILD/heap.rs" -o /tmp/live-heap-compact-tests
/tmp/live-heap-compact-tests --test-threads=1
rustc --edition=2024 -O -C overflow-checks=yes "$BUILD/probe.rs" -o /tmp/live-heap-compact-probe
taskset -c 6 /tmp/live-heap-compact-probe > results/host6.csv
taskset -c 5 /tmp/live-heap-compact-probe > results/host5.csv
rustc --edition=2024 -O -C overflow-checks=yes "$BUILD/alloc_probe.rs" -o /tmp/live-heap-compact-alloc
taskset -c 7 /tmp/live-heap-compact-alloc > results/alloc.csv
python3 summarize.py
rustc --edition=2024 -O -C overflow-checks=yes --target aarch64-linux-android --emit=obj "$BUILD/probe.rs" -o /tmp/live-heap-compact-arm.o
```

14 Rust tests pass (10 inherited +4 new), exact old+new budget at
boundary and one byte too small, no gain, due-now/empty refusal,
private malformed heap/map/slot/free chain/due/serial and duplicate
serial structure all atomic. Full future token cancellation/stale
reuse, same heap ordered sequence before and after compaction,
same emissions and serial/tick/metrics after future schedule/pop.
240k composite signed non-Hash key randomized operations compared
against both approved Sorted and Wheel, with repeated explicit
compaction successes/refusals, no state changes on error. ARM64
Android object compiled only, not linked or executed.

## Host benchmark

After identical valid 16,384-event high-water setup, cancel all but
1/64/1024/8192 future events. Compare retained original queue with
explicit compact once, same old tokens and next operations. Workloads:
single future live (compaction cost alone), 4096 idle ticks with64
pending, 32,768 sparse cancel+reinsert cycles (64 live), due
drain1024 with reentrant same tick, half-live8192 churn, and new
dense burst after live64. All authoritative ticks step one by one.
Exact full phase+tail event vectors compared outside time; every
timed phase and remaining future tail counts/digest/clock/live
matched, no skipped timer. Phase timing excludes setup and tail;
explicit compaction timed separately; full cost reported as
compaction+phase. No-phase case only absolute compaction time
(not percentage vs empty no-op). Twelve alternating AB/BA pairs
per case, CPU6 and CPU5, 288 final timing rows. Thread CPU and
monotonic wall, paired medians and worst P95 nearest rank of12.
Separate queue-only allocator tracking (no caller token backing
or trace allocations in tracked interval) measures full requested
heap backing before/peak/after compaction and downstream phase.
Every compact exactly two allocation requests, zero realloc,
peak == prior full requested + new vectors, after difference ==
old−new vector backing, all key-index backing unchanged, drop net0.
This is requested live backing, not RSS/allocator actual overhead.

Initial per-key map-search implementation trial retained with exact
extension reverse patch and hashes, raw timings/allocator file.
Final single traversal replaces both validation and remap searches,
same exact memory/status/trace data. Prior/final trials are not
paired directly; no standalone speedup claim based on cross-run
absolute timing. Full evidence in [results](results).

## Final results: useful memory-pressure option, not hot-loop acceleration

Independent review of final extension passed 467,440 original indexed
schedule/cancel/emission histories against Sorted/Wheel, 360 exact
live remaps, 1,620 refusal paths, 180,102 exact emitted events,
11,896,040 cumulative logical vector bytes reclaimed. All 576
timing rows (final + initial) and 24 allocator rows independently
recomputed. Exact current tokens, heap order/clock/serial/metrics
retained, no correctness blocker.

Measured queue-only requested backing (including existing key tree):

| Case after 16k burst | Before compact | Transient peak during compact | Immediately after | At end of phase |
|---|---:|---:|---:|---:|
| 1 future live | 721000 B | 721044 B | 148 B | 148 B |
| 64 idle | 722032 B | 724848 B | **3952 B** | 3952 B |
| 64 sparse churn | 722032 B | 724848 B | 3952 B | 3848 B |
| 1024 due drain | 741080 B | 786136 B | 65240 B | 45160 B |
| 8192 half-live churn | 881576 B | 1242024 B | 521128 B | 502560 B |
| 64 then next dense burst | 722032 B | 724848 B | 3952 B | 721000 B |

With 64 pending, vector backing 720896→2816 B, full requested
722032→3952 B (**−99.45%**) with only 2816 B extra transient
requests; one remaining event reduces to148 B. Existing key tree
unmodified, exactly2 compact allocations/0 reallocs. Half-live
compaction has a much less favorable tradeoff: old+new vectors
1081344 B, actual total requested peak1242024 B exceeds even
the original16384-live setup peak1041856 B. Explicit preflight
must refuse if caller pressure budget cannot permit that transient.
Next burst regrows vector backing to720896 B and reaches same
1041856 B phase peak, plus16 extra Vec reallocations vs retained
capacity. No physical RSS or allocator internal memory claim.

Final paired CPU6/5 absolute explicit compact times, and relative
downstream phase and total CPU versus retaining high-water:

| Case | Compact median µs (CPU6 / CPU5) | Phase-only delta CPU6 / CPU5 | Including compact delta CPU6 / CPU5 |
|---|---:|---:|---:|
| One future live, no phase | 82.1 / 76.1 | n/a | n/a |
| 64 idle | 84.1 / 104.8 | −12.34% / −14.50% | +867.56% / +876.89% |
| 64 sparse churn | 88.7 / 107.5 | −3.08% / +6.41% | −2.10% / +8.71% |
| 1024 due drain | 117.2 / 127.8 | −1.52% / +0.82% | +62.31% / +75.48% |
| 8192 half-live churn | 621.4 / 517.3 | +5.17% / +0.40% | +23.53% / +19.56% |
| Next burst64 | 89.8 / 86.4 | −7.13% / −7.14% | −6.33% / −3.76% |

Phase-only locality can improve, but total cost frequently regresses
and tail ratios are noisy even where medians improve (next burst
CPU6 worst +54.61%). Initial map-search half-live compact absolute
medians 2.59/1.78 ms, final 0.62/0.52 ms after replacing repeated
lookups by sequential map traversal; independent timing runs are
not directly paired, so no precise speedup inferred from that
cross-trial difference. All unfavorable timings retained.

**Decision:** retain high-water capacity for ordinary active/churn
and imminent bursts, use existing empty-only release after all
events finish, and offer live compaction only explicitly at a known
safe memory-pressure boundary for long-lived sparse future events
with sufficient actual transient headroom. No automatic default,
no universal speedup or physical memory guarantee. Never discard,
renumber or retime pending events or shorten tick work to recover
memory. This is not a production engine or device result.
