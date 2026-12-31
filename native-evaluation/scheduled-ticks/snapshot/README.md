# STQ1 — bounded original scheduled-event snapshot study

Source-only extension of hash-pinned, previously reviewed indexed min-heap.
An isolated **synthetic u64 opaque event key** queue, not Minecraft's event
scheduler, pending tick format or a save-format replacement. The narrow
actual observer timing/pending reference motivates preserving queue time
and ordering but does not imply behavior compatibility. No game/object
semantics, callbacks, I/O, disk persistence, renderer, APK, production
change or external assets. Existing queue implementations remain unchanged.

## Exact semantics and scope

`ScopedQueue` wraps the pinned indexed queue with a private process-local
nonwrapping owner ID and explicit nonzero local world identity `[u8;16]`.
World identity is a caller-supplied equality scope, not authenticated UUID,
permission or disk serialization proof. Max live limit 1..16,384; no
unbounded record count. The same pinned scheduling semantics apply:

* `due` absolute u64 tick, asc i16 priority, asc insertion u64 serial;
  no skipped tick or reordered due set. One live key, duplicate first-wins
  (past-due check precedes duplicate; duplicate consumes no serial/capacity).
* Physical cancel by instance-scoped key+serial token, no tombstones. A
  fresh restore creates a different process-local owner ID; an original
  or other queue's token never cancels restored state, even if key/serial
  match. `token_for(key)` explicitly issues a new current token for the
  restored owner. `ScopedToken` private fields; not cryptographic authority,
  only in-process instance correctness. Owner ID not serialized, no reuse
  within the process, checked overflow refusal; process restart identity
  itself not durable.
* `pop_due` removes before returning; supports reentrant same-tick inserts
  using preserved `next` serial Option. `advance` requires no undrained due
  event then one exact tick increment; pending due and u64 max refuse. A
  snapshot may legitimately contain due-now events; restored advance still
  refuses until drained. No claim for mid-callback/whole-game atomic save.
* Authoritative wire state: world identity, now, limit, exact sorted live
  events (key/due/priority/serial), exact next serial Option; `None` is
  exhausted even when empty or max serial no longer live. Stale/canceled
  events not serialized. Metrics and allocation high-water are intentionally
  **nonsemantic**; restored peak_live = count, compact slots, zero vacant,
  other metrics default. Clock and serial not reset by compaction or empty
  release. No attempt to infer original complete history from a valid file.

`new`, `schedule`, `schedule_after`, `token_for`, `cancel`, `pop_due`,
`advance`, `release_empty_capacity`, `events_by_key`, `backing`, `next_serial`,
`now`, `limit`, `world`; callers explicitly request `snapshot(mode)` then
`restore(expected_world, bytes)` into a new owner. No auto serialization,
compression, save or conversion of actual game state. Snapshot bytes returned
to caller; no implicit filesystem or trusted persistence.

## STQ1 v1 wire

All fixed fields little endian. Header **52 bytes**, IEEE CRC32 of exact
header+body appended as little-endian u32; CRC detects corruption, not
adversarial authenticity. No trailing bytes. Max wire 52+16,384×33+4 =
540,728 bytes, checked before allocations. `restore` caller expected world
must be nonzero and exactly match header.

| Byte range | Value |
|---|---|
|0–3|ASCII `STQ1`|
|4|version 1|
|5|encoding 0 fixed, 1 compact|
|6|next flag 0 Some, 1 None|
|7|reserved zero|
|8–23|world identity (nonzero)|
|24–31|absolute current tick u64|
|32–35|configured limit u32 (≤16,384)|
|36–39|live count u32 (≤limit)|
|40–47|next serial u64; **zero** if flag None|
|48–51|exact body byte length u32|
|52..end−4|exact count records sorted by increasing key|
|end−4..end|CRC32|

Fixed body records 26 B: key u64, absolute due u64, priority i16, serial
u64. Compact body: key delta ULEB128 (first absolute, subsequent strictly
positive checked delta), relative due `due-now` canonical ULEB128, signed
priority ZigZag encoded into 0..65535 canonical ULEB128, absolute serial
canonical ULEB128. Each u64 ULEB ≤10 bytes, priority ≤3; min4/max33
bytes per record. Reject overlong zero/nonminimal/high bit overflow,
truncation, continuation after 10, key/relative due addition overflow, priority
outside i16 domain, duplicate/descending key, duplicate serial, absolute
past-due, serial ≥ Some(next), wrong world, invalid reserved/version/flag/count,
nonzero exhausted field, length/CRC/trailing. `None` explicitly allows any
existing unique serial, because the final max serial could have been consumed
then canceled; no false requirement that it remain live.

The bounded restore validates header/CRC before requesting exactly sized
slots/heap ID vectors (actual capacity checked up to declared limit). Private decode fills those
vectors; validates complete records/order/ranges/consumed length, then sorts
only the already charged heap ID vector by serial, checks uniqueness; no
additional per-record scratch array. Restore slot positions, exact original
order with bottom-up heapify, build BTreeMap by strictly increasing keys.
Any malformed input leaves another existing queue untouched; no partial
owner exposed. Serial is never reassigned. Owner ID issued only after valid
restore. Vectors fallibly reserve; BTreeMap allocation and allocator-internal
behavior do not guarantee process survival under OOM. Bounded live count,
bytes and actual requested allocation measurements, not a whole process
memory cap or authenticity guarantee.

Explicit `SnapshotEncoding::Fixed`, `Compact`, `Smallest` (exact body size
comparison, tie fixed). Smallest measures size only: no predicted speed,
energy, compression ratio or universal benefit. It can perform an additional
size scan even when it selects fixed. Fixed avoids sizing scan. Actual chosen
wire has explicit encoding flag; either encoding is independently canonical,
so compact which happens to be larger is still a valid explicitly requested
wire, not rejected as noncanonical. No new default in existing queue.

## Correctness

`prepare.py` verifies pinned indexed heap403d5868…, original queue, inherited
tests and existing IEEE CRC source, generates a new private module with
extension and tests. **16 Rust tests passed**, 5 addition tests plus 11 pinned
queue/heap/CRC: fixed and compact exact byte examples against independent
CRC, fresh owner/tokens, due-now/refused advance/reentrant order, max tick
and serial exhaustion, empty mode/tie, all truncation prefixes, repaired
hostile header/length/order/serial/overflow/noncanonical, maximum16,384
records, compact 33B maximum record, randomized 60,000 operations incl
repeated restores and independent exact future BTreeMap min-order model.
Independent reviewer confirmed separate BTreeMap oracle: 360,000 queue/tick
operations, 31,015 exact due events, 101,070 expected errors, 734,138
stale/foreign scope cancellation refusals, 9,576 independent CRC and
fixed/compact/minimum canonical checks, 3,192 fresh restores, 433 hostile
inputs (including repaired CRC duplicate serial/overlong), u64.MAX and full
limit. No source blockers. No actual Minecraft queue validation.

## Synthetic host benchmark

All seven cases authored; real indexed heap owners only. Old queue prepared
outside measured region, exact independent fixed/compact byte oracle built
outside timing; all wire bytes, decoded states/counters and subsequent
same-tick pops, fresh token cancellation of far events and advance/overflow
outcomes verified outside timed sections. Case `churn_retained64` is real
16,384 insert then cancel down to 64 live. `entropy_hi_serial4096`
(near-max serial/exhausted) and `near_max512` use authored canonical fixed
input to initialize the source; not a claim of having run trillions of prior
events. Near workloads small due offsets, far random high absolute keys/due,
full i16 priorities; different compact density. No actual game workload.

x86_64 Linux shared host Intel Xeon Platinum 8573C, Rust1.97.0 LLVM22.1.6,
`-O -C overflow-checks=yes`, pinned logical CPUs5 and8. Per CPU/case 12
balanced three-way groups, each order permutation twice; 504 total rows /
168 groups. Measured thread CPU ns and wall separately, encode and restore
separate. Independent byte checks/digests/future trace outside timer.
`summary.json` paired median changes (negative lower), wins/ties, worst
paired change and absolute medians/P95 nearest rank (=max of 12).
Host contention/noise retained; no physical ARM timing or game result.
Independent raw review recomputed all 504 timing rows/168 balanced groups,
168 encode/restore/total CPU/wall statistic sets and 21 requested-allocation
records, exact chosen wire/trace/old+new+wire peak. Separately rebuilt
allocator CSV was byte-identical. Approved as an isolated source-only study.

### Wire size + total encode/restore CPU (compact vs fixed; smallest vs fixed)

| Synthetic case | fixed / compact B | compact size change | chosen smallest | compact total CPU5 / CPU8 | smallest total CPU5 / CPU8 |
|---|---:|---:|---|---:|---:|
|empty|56 / 56|0%|fixed|+3.35% / −0.72%|−1.34% / +0.27%|
|small near32|888 / 184|−79.28%|compact|−17.67% / −26.73%|−16.83% / −26.86%|
|dense near16384|426040 / 81848|−80.79%|compact|−47.18% / −23.29%|−14.35% / −28.84%|
|far random4096|106552 / 89223|−16.26%|compact|+54.84% / +26.74%|+1.91% / +8.47%|
|churn retained64|1720 / 375|−78.20%|compact|−23.79% / −21.97%|−24.80% / −21.19%|
|entropy high serial4096|106552 / 122119|+14.61%|fixed|+19.36% / +53.12%|+13.90% / −8.50%|
|near MAX512|13368 / 11195|−16.26%|compact|+20.31% / +27.09%|+24.97% / +27.10%|

64 retained compact total median CPU 4.78 / 4.75 µs versus fixed 6.26 /
6.06 µs, 12/12 and 11/12 wins; CPU8 worst +252.51%, smallest 12/12 both.
Small near32 3.65/2.40 µs vs fixed 4.41/3.24 µs, 12/12 wins; dense near16k
5.41/4.75 ms vs 7.32/5.96 ms, 9/12 wins each, worst +271.39% / +38.31%.
Dense min-size selection also has adverse +128.30%/+83.89% paired tails.
Far/near-MAX compact saves bytes but costs CPU (especially encode); near-MAX
encode +64.78/+67.93% median, noisy adverse paired tails including very large
outliers. Entropy compact expands and slow; `Smallest` correctly selects
fixed but its sizing scan cost remains, so not time-optimal. Do not use an
averaged percentage as a universal speed promise. Keep fixed as conservative
explicit option and existing queue untouched. Explicit compact or smallest
only for caller-selected cold boundaries/size priorities.

### Separate requested heap allocation probe

Actual global allocator tracking (not timed), authored source fixture/input
and independent expected bytes outside tracked region. Includes source queue
setup, encoded owned snapshot and newly restored queue **coexisting**;
old source+wire+target requested peak shown separately from setup peak.
Source retained high-water and target allocation, no hidden full record
copy between encodings. Zero reallocs during snapshot and restore; one
snapshot allocation; zero live tracked bytes after all drop. Counts exclude
inline/stack/source input, allocator internal overhead/RSS and OS memory
pressure. Queue record count bounded, not a global byte budget.

| Case | old requested | restored requested | both + fixed wire peak | both + compact wire peak |
|---|---:|---:|---:|---:|
|empty|0|0|56|56|
|small near32|2480|2480|5848|5144|
|dense near16384|1195744|1282048|2903832|2559640|
|far random4096|298000|320272|724824|707495|
|churn retained64|853360|4864|859944|858599|
|entropy high serial4096|320272|320272|747096|762663|
|near MAX512|39776|39776|92920|90747|

Dense compact wire 80.79% smaller but entire transition requested peak only
11.85% smaller because both queues coexist. Target dense/large map may
request **more** bytes than original random-insertion map (sorted insertion
shape differences); wire compactness is not automatically hot memory saving.
64 live after 16k high-water source 853360 B vs restored 4864 B: old/target
both coexist until caller drops the old source, setup peak 1195744 B remains
historical. Restoration resets nonsemantic retained slab; no auto live
compaction, no RSS reduction guarantee. Caller explicitly controls old
owner/token discard/reacquisition; cannot assume cancellation tokens survive.

## Reproduce

In this directory, `RUSTC` points at Rust compiler with Android aarch64 std.
A new generated directory required, exact pinned inputs verified.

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

ARM64 object compilation PASS only, no target execution. Affinities shared
logical cores on one host; not device-independent or thermally controlled.
