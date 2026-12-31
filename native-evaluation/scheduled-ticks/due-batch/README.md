# Explicit due-set extraction / locality study

**No general scheduled callback batching recommendation.** Original source-only
experiment appended to frozen indexed heap. Existing queue, game/runtime and
APK unchanged. No Minecraft behavior claim, actual world data, disk,
GPU, Android runtime or physical ARM performance. The exact generic queue's
absolute due/priority/insertion-serial semantics remain authoritative.

## Critical semantic boundary: extraction, not interleaved execution

`drain_due_into(out:&mut[Event<K>],policy)` returns exactly the prefix obtained
by up to `out.len()` repeated `pop_due` calls **without intervening queue
operations**. Same due tick, ascending priority then unique insertion
serial; exact key/serial/data, no order changed merely for cache locality.
Only output prefix written; caller-provided suffix preserved. No tick advance,
no event skips, no hidden reschedule or altered serial; physical removal from
heap and key index, vacant slab free links (not tombstones). Physical free
list order need not match repeated-pop; public queue state/clock/metrics,
vector capacity and token validity remain exact under stable total `Ord`
precondition as in pinned queue. Caller controls buffer, no new heap scratch
or allocation during extraction in measured implementation.

**Do not use pre-extraction when callbacks can alter this queue.** Exact
counterexample: A and B due in same tick, A priority0 then B priority1.
With original per-event execution, after A, cancel B succeeds and B is never
executed; A may also insert C priority−1 and next `pop_due` returns C before
B. Pre-extraction `[A,B]` has already removed B, so cancel fails, and C cannot
appear between A and B in extracted array. Both traces tested. Generic
interleaved callbacks must continue to `pop_due` individually, applying their
actual effects before next pop. Rust's data borrow is not a proof that external
callback effects commute; the experiment has no callback interface, just
explicit extraction for queue-independent consumers. Partial batch is also
not safe to substitute for those effects. No reordering, speculative callback
or implicit policy switching in the existing queue.

## Extraction implementation

`BatchPolicy::{RepeatedPop,ScanAllFit,AdaptiveAllFit}` reports path, count,
preflight inspected and heap scan count; out length0/no due returns without
bulk work. RepeatedPop is the buffered baseline. ScanAllFit nonmutating DFS
counts due nodes in the existing heap: if node due > now, all descendants
are later, can prune subtree. Uses fixed stack `usize::BITS` (frontier one
pending sibling per level; max queue1,048,576). Stops at `out.len()+1` due to
detect split; when due set exceeds output, **fallback exact repeated pops**,
not an arbitrary partial or reordered prefix. If complete due fits, scan
live heap IDs once, copy actual due records, remove key index/vacate slab,
compact survivors in place, reset positions, then bottom-up heapify, sort
copied events only by `(priority,serial)` (same absolute due; unique serial).
When *all pending* events are due, no surviving index entries: clear map
rather than repeated key searches. Stable total `Ord` prerequisite; generic
malicious/panicking comparator is outside old queue contract. No user
callback in mutation. Rust's official [`BinaryHeap` documentation](https://doc.rust-lang.org/stable/std/collections/struct.BinaryHeap.html)
confirms in-place linear heap build from a vector. This motivates original
bottom-up rebuild using the already pinned sift operations; no third-party
algorithm source copied or claim equivalent general scheduler/batching.

AdaptiveAllFit is a **conservative experimental threshold**, only scan if
live n≥256 AND output length≥max(128,ceil(n/4)); use bulk only if actual all
due fit and actual due count≥that threshold. Otherwise use repeated pops.
No default in existing `TickQueue`. Count preflight overhead + potential
full heap scan/rebuild and output sort costs; all-due clear path can save
many key lookups/sifts. Sparse/partial workloads fail to amortize; threshold
not proven best across device or workload, measurements below reject
unconditional scan. See adverse quarter-density tails; future choices
should be limited to evidence-backed full-fit dense cases and explicit output
budget, not blindly apply this static threshold.

## Validation

`prepare.py` checks exact SHA-256 pinned indexed heap403d5868…, original
queue and inherited tests, generates a separate module and never changes
approved source. **14 tests passed** (4 new, 10 pinned): all-fit/partial/
empty/adaptive/zero cap across 9 sizes up to16384, varied due fractions/caps,
exact order/sentinel suffix/no mutation clock+serial/vector capacities;
random 160,000 mixed ops across 16 clock/limit combos incl per-event
schedule/cancel/pop/advance, repeated explicit due extraction and post-batch
reinsertions; full BTreeMap min-order oracle incl exact indexes and full
slab/free graph; u64.MAX serial exhaustion/tick overflow, free reuse,
retained capacities, stale tokens, deliberate cancel/reentrant
counterexample. Independent source review PASS 722,466 insert/cancel/advance
operations, 692,196 exact ordered emissions, 260 full-fit bulk and 470
partial fallbacks, exact heap/map/free graph and stale token/serial reuse.
Independent raw review recomputed all 960 rows/240 balanced groups and 200
CPU/wall statistic sets plus 40 allocation records; separately rebuilt
allocator CSV byte-identical, zero run allocations/reallocations confirmed.
No actual MC event semantics or callback-safe batching proof; counterexample
rejects it.

## Host synthetic benchmark: extraction + same ordered consumer

Four paths, identical authored due/future events and order-sensitive
consumer: A direct repeated `pop_due` then immediate consumer; B buffered
repeated pop, then consume copied events in exact original order; C
ScanAllFit, D AdaptiveAllFit, with same caller-buffer size for B/C/D. Consumer
runs same deterministic scatter writes in fixed 8192-cell u64 array plus
order-sensitive digest, no access to queue. Checks each exact event against
independently sorted expected due array in timed replay; full final consumer
state/digest and remaining future events drained one tick at a time checked
outside timing. Exactly same side effects in test, by construction no
intervening queue mutations. User-facing generic interleaved callbacks
excluded. Setup, preallocation/output construction, independent expected
states and full subsequent validation outside timer. Calls, bulk, preflight
inspections, heap scans and fixed vector backing recorded.

Ten synthetic cases use authored event counts, due fractions and buffer caps.
Now17; near future events within 16 ticks. Insertion order/priority shuffled
except all_ordered (ascending key, priority0). `churn64` builds actual16k then
cancels down to64 live, high-water retained; `split256` all16k due, repeated
256-size extraction. Linux x86_64 Xeon Platinum 8573C, Rust1.97/LLVM22.1.6,
`-O -C overflow-checks=yes`, CPU5 and8 logical affinity. Each case/CPU 12
balanced quadruplets (12 distinct orderings with reversed pairs, every path
in each position three times, each pair relative order six each); **960
rows / 240 groups**. Thread CPU time `CLOCK_THREAD_CPUTIME_ID` and wall;
phase includes extraction+consumer, not world ticks or game FPS.
`summary.json` gives absolute medians, paired median changes, wins/ties,
worst pair and nearest-rank P95=max of12. Shared host noise/tails preserved.
ARM64 Android object compiled only.

### Paired CPU change vs direct A (negative lower; CPU5 / CPU8)

| Case (live / due / buffer cap) | B buffered | C scan | D adaptive |
|---|---:|---:|---:|
|tiny (64/64/64)|+3.38% / +11.46%|−54.27% / −45.63%|+4.67% / +8.93%|
|idle (16384/0/512)|+36.19% / +33.65%|+16.40% / +10.85%|+18.43% / −2.79%|
|sparse1 (16384/1/512)|+9.09% / +7.74%|+11068.84% / +13151.15%|+3.11% / −2.02%|
|sparse64 (16384/64/512)|+4.23% / +0.87%|+773.19% / +969.39%|−0.77% / −4.25%|
|quarter (16384/4096/4096)|+22.05% / −23.11%|−31.93% / +3.85%|−34.84% / −5.95%|
|dense90% (16384/14746/16384)|−1.87% / +8.16%|−25.25% / −51.50%|−42.45% / −44.97%|
|all ordered (16384/16384/16384)|+29.75% / +3.93%|−87.01% / −92.72%|−88.74% / −93.20%|
|all shuffled (16384/16384/16384)|−0.08% / −22.75%|−83.67% / −88.63%|−79.84% / −84.09%|
|split (16384/16384/256)|+5.92% / −6.17%|+6.84% / −15.16%|+5.38% / −17.37%|
|churn (64/64/64,16k high-water)|−1.43% / +4.54%|−39.86% / −41.28%|+0.51% / +1.68%|

Dense adaptive both affinities 12/12 wins each; total CPU median absolute
6.82/3.86 ms vs direct12.39/7.62 ms, worst paired −17.21/−23.86%.
All ordered adaptive 0.84/0.23 ms vs 7.16/3.66 ms, 12/12 wins and worst
−46.61/−88.64%; all shuffled 2.16/1.09 ms vs 11.98/9.06 ms, 12/12 and
worst −57.52/−44.94%. This is the *extraction algorithm*, not merely
buffer locality: buffered repeated pop not robust, shuffled buffer alone
−0.08%/−22.75% mixed, ordered +29.75%/+3.93%; retaining exact execution
order while avoiding per-node heap removal is the measured dense benefit.

Adverse paths matter. Explicit scan full16k for **one due** roughly 0.24/0.33 ms
vs direct 2.27/2.61 µs; density/cap gate avoids this. Quarter adaptive only
8/12 and 7/12 wins and worst +331.04/+151.64%; versus the equally buffered
baseline −37.01/+3.02%. Split: most batches partial (fallback), only final
256 full-fit uses bulk, no reliable benefit. Tiny all/churn direct small
counts benefit from explicit scan all due, but conservative adaptive gate
refuses; tiny scan CPU5 adverse worst +383%, do not broadly relax gate.
Idle/sparse speed ratios on microsecond timing noisy; explicit buffer already
adds memory even if zero due. D differs from C by gate checks when same
bulk algorithm; paired numbers differ largely due host noise, not a proof
that an adaptive call's branch adds speed. Retain direct baseline default.

### Requested allocation (separate instrumented run)

Every path zero new allocations or reallocations during extraction+consumer
in the measured workload (source arrays, output buffer if used, consumer
outside measured work). Actual `alloc_probe` includes owned queue and
caller-owned output buffer in requested heap peak; fixture and same consumer
array excluded. Queue existing heap/slot vectors retained, key map removal
may free nodes; all-due bulk clear frees remaining 144B empty map node on
this host that repeated pop retained. Net requested bytes zero after owner
and buffer drop. This is requested heap storage, not RSS or OOM guarantee;
stack/inline metrics/allocator internal rounding excluded. Output buffer
cost 32 B/event on measured layout (actual `size_of` in code), no additional
algorithm heap scratch; stack DFS fixed, in-place unstable sort. Key map
capacity/shape and free slot physical ordering not part of public logical
semantics. No automatic source high-water release.

| Case | direct queue requested before run | B/C/D buffer B | B/C/D run peak B |
|---|---:|---:|---:|
|tiny_all64|4576|2048|6624|
|idle16384 / sparse1 / sparse64|1189312|16384|1205696|
|quarter4096|1189312|131072|1320384|
|dense90pct|1189312|524288|1713600|
|all_ordered|1282048|524288|1806336|
|all_shuffled|1189312|524288|1713600|
|split256|1189312|8192|1197504|
|churn64|853216|2048|855264|

The dense all-fit fast path trades **512 KiB** caller output for large
host CPU reduction. Small budget (split 8 KiB) avoids extra memory but
fails reliable speed win. Direct is better suited to general reentrant or
memory-pressure work. Optional explicit queue-independent dense extraction
when predictable, preallocated enough and device measured; avoid calling
large unconditional scan. No universal default or game performance claim.

### Reproduce (from this directory)

```sh
D=$(mktemp -d)
python3 prepare.py "$D/generated"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --test "$D/generated/heap.rs" -o "$D/test"
"$D/test"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes "$D/generated/probe.rs" -o "$D/probe"
taskset -c 5 "$D/probe" > results/host5.csv
taskset -c 8 "$D/probe" > results/host8.csv
"$RUSTC" --edition=2024 -O -C overflow-checks=yes "$D/generated/alloc_probe.rs" -o "$D/alloc"
taskset -c 7 "$D/alloc" > results/alloc.csv
python3 summarize.py
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --target aarch64-linux-android --emit=obj "$D/generated/probe.rs" -o "$D/probe-arm64.o"
sha256sum -c results/source-inputs.sha256
```

Compiler with Android aarch64 std required; no device execution. Host CPUs
logical affinity only; no frequency/core-type isolation. All exact work and
negative timing/tail findings retained in raw and summary.
