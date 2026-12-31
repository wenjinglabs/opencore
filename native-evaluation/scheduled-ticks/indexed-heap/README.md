# Bounded indexed stable min-heap

Original queue source and previous rolling-wheel comparison remain
unchanged. This is a separate source-only logical event storage study,
**not Minecraft's actual scheduler, not a tick-rate change, no APK or
game timing claim**. Exact existing generic `TickQueue<K:Copy+Ord>`
API and absolute due/priority/serial semantics, including non-Hash keys.

## Design

- Stable u32 slab IDs, one complete Event and its current heap position
  per occupied slot. Min-heap Vec of u32 IDs, compact BTreeMap<K,u32>
  by-key index. The old reference stores complete Event both in a
  sorted tree and as map value. Here insertion and cancel use a single
  BTree `Entry` lookup (duplicate first wins, occupied cancel exact
  serial); root pop removes by exact key. Sifting heap IDs updates
  slot positions directly; **no BTree lookups in heap sifts**.
  Comparisons retain absolute due, ascending signed priority, then
  monotonically assigned insertion serial and original key ordering.
- All old semantics: past due rejected before duplicate; duplicate
  same current key returns original token regardless of requested
  future due/priority and consumes no serial or capacity. Relative
  schedule checks addition overflow. Full/serial exhausted requests
  leave event/index/serial state unchanged. Token scoped to one
  instance like both existing queues (not cross-queue identity).
- Matching cancellation and pop physically remove heap+map entry and
  replace entire occupied slot with only a vacant next-free index.
  Vacant slot stores **no pending event or token**; never tombstone,
  deferred removal, duplicate live record or cleanup backlog. Reuse
  exact vacant slot on next schedule, no extra allocation. Heap shape
  restored up or down after arbitrary removal; exact key-index lookup
  verifies serial first. Pop removes key before caller logic, so
  reentrant same-tick insertion is permitted and participates in next
  pop according to then-pending priority/serial. Advance refuses if
  any due record remains, checked tick increment, one tick only.
- Stable slot and heap Vec backing grow geometrically with requested
  capacity no greater than validated live bound (1..1,048,576).
  Actual live and slot high-water lengths are bounded, stable u32 IDs
  safe. No upfront allocation for large configured limit, no per-sift
  BTree map changes. Actual reported Vec capacities measured separately;
  allocator overhead/rounding and OOM not promised. BTree node memory
  measured by allocator probe, not guessed from logical entries.
- **Memory tradeoff:** after a queue drains, reusable Vec high-water
  capacity remains allocated even though all events are removed. This
  can save allocation/copy in churn but costs memory in a long sparse
  period. Explicit `release_empty_capacity()` is permitted only when
  no live events; drops empty slab/heap/map backing, preserves now,
  next serial and metrics. It never automatically trims, removes
  live events, skips ticks or resets token identities. After releasing,
  future schedules reallocate as required. Nonempty high-water
  retention still possible; no implicit relocation/compaction policy.

## Correctness/reproduction

```sh
rustc --edition=2024 -O -C overflow-checks=yes --test heap.rs -o /tmp/index-heap-tests
/tmp/index-heap-tests --test-threads=1
rustc --edition=2024 -O -C overflow-checks=yes probe.rs -o /tmp/index-heap-probe
taskset -c 6 /tmp/index-heap-probe > results/host6.csv
taskset -c 5 /tmp/index-heap-probe > results/host5.csv
rustc --edition=2024 -O -C overflow-checks=yes alloc_probe.rs -o /tmp/index-heap-alloc
taskset -c 7 /tmp/index-heap-alloc > results/alloc.csv
python3 summarize.py
rustc --edition=2024 -O -C overflow-checks=yes --target aarch64-linux-android --emit=obj probe.rs -o /tmp/index-heap-arm.o
```

10 Rust tests PASS (5 inherited reference/wheel and 5 new). New
540,000 composite signed non-Hash key randomized operations across
six start ticks including u64::MAX, three limits, plus exact
reentrant schedules/stale cancellations against independent linear
Vec minimum oracle and both original implementations. Independent
heap-ordered node positions, exact key entries, all free slots
partitioned/cycle-free and all pending events compared periodically.
Explicit duplicate/past/capacity/serial/tick overflow ordering,
near-MAX and priority extrema, 200,000 reuse churn after 129 slots,
same-tick reentrant emissions and exact release only when empty,
monotonic serial after release/stale old tokens. ARM64 Android
object cross-compiled only, not linked/run.

## Host evidence

Eight deterministic workloads: original near spread, one dense due
tick, long overflow, sparse ticks, mixed near/far, all-cancel long
and short; plus three densely occupied full churn sweeps and sparse
under a large configured bound. Every workload compares full ordered
event vector outside timing with both original queues, not only a
hash. Timed repeats verify exact emission digest/count and all schedule,
duplicate, cancel, stale, reentrant, pop and advance status. No skipped
ticks. Equal caller-owned token buffer allocated before timing; each
repetition includes fresh queue construction/use/drop. Twelve balanced
three-path orders per case, four appearances at each order position;
CPU6 and CPU5 affinities, thread CPU ns and monotonic wall. Pair medians
and worst observed P95 nearest rank of 12, not real-time frame tail.

Separate queue-only allocator instrumentation (not compiled into timed
executable): caller token buffer created before tracking, no optional
trace allocation. Count every successful System allocation/reallocation/
deallocation requested bytes on the benchmark thread for queue lifetime.
Full initial fill, peak requested live bytes, drained-empty, explicit
candidate trim and final drop measured. Realloc accounts changed requested
size, not potential allocator-internal transient copy. Zero net live
requested bytes after drop for every case/path. This captures actual
BTree node and Vec requested backing, not guessed node sizes or RSS.
Stack/inline queue size reported separately. Older tree baselines have
no Vec backing columns (zero there does not mean zero heap). No private
data or physical RSS/ARM device claims.

Earlier timing run before addition of unused explicit empty trim method
is kept as separate pretrim raw replication, with reverse patch and
source hashes. Final timing recompiled and rerun; trim is exercised
only in separate allocator probe and explicit tests, not timed main
path. No automatic trim or performance extrapolation.

## Final paired results and decision

Final 576 timed runs (192 matched three-way groups, 8 cases x 12 groups
per affinity), plus the same 576 pretrim replication rows. Every
full trace/operation contract matched. The final indexed vs sorted
paired median CPU delta and vs wheel:

| Case | Indexed vs sorted CPU6 / CPU5 | Wins (of 12 each) | Indexed vs wheel CPU6 / CPU5 |
|---|---:|---:|---:|
| Near spread | −17.83% / −18.06% | 11 / 12 | −3.56% / −11.06% |
| One dense due tick | −17.80% / −16.29% | 12 / 11 | −23.55% / −15.96% |
| Long overflow | −20.84% / −24.08% | 12 / 12 | −33.02% / −26.80% |
| Sparse ticks | −47.14% / −43.67% | 12 / 11 | −58.31% / −57.77% |
| Mixed | −18.96% / −17.93% | 11 / 10 | −17.41% / −24.01% |
| Cancel-long churn | **−53.50% / −50.28%** | 12 / 12 | −55.50% / −50.90% |
| Dense churn | **−46.90% / −44.65%** | 12 / 12 | −44.19% / −42.47% |
| Sparse, configured max live bound | −44.67% / −42.73% | 12 / 11 | −58.56% / −56.09% |

All sixteen case/affinity CPU medians favor indexed over sorted and
wheel. Cancellation and dense churn are especially consistent:
worst index/sorted paired CPU deltas on CPU6/5 −50.00/−42.94%
(cancel), −42.28/−10.66% (dense churn). Example mixed CPU6
individual path median 268.19→212.49 ns/operation; cancellation
138.14→62.81 ns. Those costs average different logical operations,
not per-event latency or device ticks. The mixed CPU5 worst paired
ratio is **+55.52%**, sparse CPU5 +34.29%, and near CPU6 +7.39%.
Retain these adverse tails; not a universal per-run win or paired
frame latency claim. Pretrim independent timing run had all eight
CPU medians favorable on both affinities as well.

Queue-only measured requested heap bytes (no caller token vector,
stack/inline bytes separate):

| Case | Sorted peak | Wheel peak | Indexed peak | Indexed peak vs sorted |
|---|---:|---:|---:|---:|
| Near spread | 1640464 | 1657456 | 1041856 | −36.49% |
| Dense due tick | 1709792 | 1709792 | 1041856 | −39.07% |
| Long overflow | 1545520 | 1545520 | 1041856 | −32.59% |
| Sparse ticks | 5912 | 11520 | 3952 | −33.15% |
| Mixed | 1601344 | 1621880 | 1041856 | −34.94% |
| Cancel long | 1706696 | 1707728 | 1041856 | −38.95% |
| Dense churn | 802352 | 816552 | 521128 | −35.05% |
| Sparse large limit | 5912 | 11520 | 3952 | −33.15% |

At 16384 events, indexed Vec backing 720896 B plus actual BTree key
index nodes; near workload total allocation calls 5923→3120, alongside
24 candidate Vec reallocs (separately recorded). Inline queue structs
sorted112/wheel1648/indexed144 B on this host. **Do not confuse peak
with drained memory:** at empty sorted retains 600 B; indexed
721000 B after 16384-event workloads, 360552 B after 8192 dense
churn; sparse64 retains 2920 B. Explicit `release_empty_capacity()`
drops requested backing to zero in every indexed allocator run,
without touching now/serial; no production auto-release, and if
queue never drains it can retain high-water slab memory even with
few live events. Configured max 1,048,576 with only64 live events
still uses 64 slab and heap capacity, no enormous upfront reserve.

**Decision:** this is a strong next queue implementation candidate
for the original runtime (better peak requested backing and host
CPU than both sorted and rejected wheel in all representative case
medians; cancellation especially promising). Preserve sorted/wheel
source and existing actual game behavior. No universal runtime
default or automatic memory trim chosen without actual workload
and ARM64 device measurements; require explicit idle/memory-
pressure control for the retained high-water capacity. Do not
shorten tick intervals or skip due work for claimed speed.
Reproducible exact inputs and all raw/summary:
[results](results). No compiled binaries included.
