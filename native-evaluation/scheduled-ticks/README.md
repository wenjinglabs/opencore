# Original stable scheduled-tick queues: sorted baseline vs rolling wheel

This is a storage/ordering experiment, **not Minecraft's scheduler**. It
does not alter the Android engine, tick rate, frame rate or event behavior.
It advances only one discrete tick; no empty-time jumping or skipped ticks.

## Research and design

Primary reference: George Varghese and Tony Lauck, [Hashed and Hierarchical
Timing Wheels: Data Structures for the Efficient Implementation of a Timer
Facility](https://www.cs.columbia.edu/~nahum/w6998/papers/sosp87-timing-wheels.pdf),
SOSP 1987, DOI 10.1145/37499.37504, especially the basic rolling wheel and
discussion of cancellation and overflow. The idea is to place near-future
timers in circular time-indexed buckets instead of a global ordered queue,
and use separate handling for events beyond that window. Unremoved cancelled
records can increase storage beyond live timers, so this experiment removes
each cancelled event physically. No source implementation is copied. Our
ordered per-bucket sets preserve an additional priority/serial contract, so
the paper's constant-time linked-list timer operation claims do **not**
apply to this original implementation.

Reference: global BTreeSet ordered by absolute due tick, numeric priority
ascending, insertion serial ascending; BTreeMap by key. Candidate: fixed 64
rolling slots (one exact due tick per active slot) using BTreeSet for each,
plus one sorted overflow set and the same key index. Near defined by
due >= now and due-now < 64; far records move once into the wheel when they
fit this sliding horizon. Absolute subtraction avoids near-u64-max wrap.
The key index costs logarithmic operations in both variants. The wheel
reduces near event-set search depth, but promotion and bucket allocation
can offset gains. Nothing promises O(1), lower RSS, or a universal speedup.

## Exact semantics

* Generic Copy + Ord opaque keys. One live pending event per key.
* A duplicate schedule returns the existing key+serial token; first wins.
  No replacement, new serial or capacity consumed. Past due requests are
  invalid even if the key exists.
* Absolute due must be at least current tick; relative delay checked for
  overflow without mutation. Serial is monotonic, never wraps. Capacity is
  a caller-supplied 1..1,048,576 live-event bound; invalid or full rejects.
* Cancel requires matching current key and insertion serial, and physically
  removes both ordered record and key-index entry. Stale cancel is false.
  Tokens are scoped to one queue instance/lifetime, not cross-queue identity.
* pop_due returns one event at current tick ordered by due, priority, serial.
  Removal occurs before caller callback logic. A callback can insert another
  event due now; the **next** pop orders the then-pending set. Already emitted
  events are not reordered. A caller may budget pops; advance refuses until
  due records are exhausted, so no skipped/retimed event.
* Advance moves exactly one tick, or returns PendingDue / TickOverflow
  without mutation. No command executes an actual Minecraft game tick.
* One physical ordered entry and one key index per live event. The candidate
  also has fixed 64 bucket headers; overflow never doubles live physical
  records. No cancellation tombstones or unbounded cleanup backlog.

## Reproduce

    rustc --edition=2024 --test -C opt-level=2 -C overflow-checks=yes queue.rs -o /tmp/scheduled-tick-tests
    /tmp/scheduled-tick-tests
    rustc --edition=2024 -C opt-level=3 -C codegen-units=1 host_probe.rs -o /tmp/scheduled-tick-host
    taskset -c 2 /tmp/scheduled-tick-host > /tmp/scheduled-tick-host.csv
    /tmp/scheduled-tick-host --rss near_spread sorted

Five tests passed: independent linear Vec oracle compares 150,000
deterministic random operations across five start ticks including near
u64::MAX; exact schedule statuses, tokens, cancels, due events and advances;
physical/index invariants; priority+serial and same-tick reentrant
insertion; 63/64 horizon promotion and 4,097-tick delay without skipped tick;
checked tick/serial/capacity; 100,000 near/far cancel-churn operations leave
zero stored physical records. No external deps, no unsafe.

## Host benchmark and decision

Raw groups and summaries under results/. Fixed deterministic scenarios,
full emitted event vectors compared exactly outside timing, timed runs
check event count/digest, same schedule/cancel/advance workload and
metrics. Twelve AB/BA pairs with longer repeated batches. CPU ticks from
Linux proc thread utime+stime at 100 ticks/sec are coarse; wall times use
monotonic Instant. Process peak RSS is a separate single fresh-process
VmHWM observation including the runtime, allocator and workload, not exact
queue bytes.

Paired median wheel-vs-sorted:

| case | wall | CPU tick batch | wheel wall wins |
|---|---:|---:|---:|
| 64-tick near spread | −2.8% | +1.3% | 7/12 |
| one due tick | −3.2% | −2.1% | 7/12 |
| long overflow | +5.6% | +2.9% | 4/12 |
| sparse ticks | +14.3% | +14.3% | 1/12 |
| mixed near/far | −5.3% | −5.1% | 7/12 |
| cancel long/short churn | −0.7% | −1.6% | 6/12 |

Both implementations have the same exact peak live pending counts:
16,384 for large cases and 64 for sparse. In long-overflow the wheel
promotes 14,746 records and reaches 16,384 overflow entries; in near-spread
the peak single bucket is 292 and overflow stays empty. Single-process RSS
differences were small (roughly 1.1–2.9 MiB absolute; no robust reduction);
the wheel also has fixed slot headers. Allocator node capacities are not
directly observed.

**Decision: retain the sorted baseline.** This wheel candidate does not show
robust improvement across the measured workloads; sparse and long-delay
regressions rule out default adoption. Retain it as a verified experiment,
not a production scheduling change. Further designs should reduce key-index
and bucket sorting/allocation cost, measure actual task distributions and
preserve exact priorities/serials/cancellation. No mobile performance or
Minecraft timing claim.

Independent source oracle `independent_oracle.rs` (Rust 2024, `-O -C overflow-checks=yes`):
root reran 1,203,072 exact schedule/cancel/pop/advance operations, 86,404
emitted events and explicit overflow/priority/reentrant cases. No default
change; timing wheel does not demonstrate a robust CPU or process RSS win.
