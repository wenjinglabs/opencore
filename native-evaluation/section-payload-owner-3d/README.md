# Exact 3D resident MCC1 payload owner (isolated source experiment)

Original storage pipeline on the pinned signed 3D metadata planner
(`section-residency-3d/window.rs`) and existing validated MCC1 cold codec.
No production changes, no disk/world or Minecraft import, no GPU/renderer,
no network, no APK integration or gameplay claim. Data is authored synthetic
registry states, not Minecraft assets or actual section snapshots. This
study does not replace the current 2D streaming bridge or change its default.

## Actual owned state and bounded transition

`PayloadOwner::new(registry, frame, limits, &[&[u8]])` requires exactly one
validated canonical MCC1 per frame key, in `Frame::keys()` lexicographic
(x,y,z) order. An immutable registry binding and the full MCC1 codec check
fingerprint, length, canonical palette/codes/lanes, CRC and aligned origin.
The exact expected origin is `(16*x,16*y,16*z)`, not inferred from an
untrusted header. After validation the only hot representation is a private
4096-element `u16` box, 8192 requested bytes. Every shape has r=0..3, h=1..8,
`(2*r+1)^2*h` slots, max392. X/Z origin domain ±30,000,000; y sections
−64..63 (whole height in band); not a claim that every last voxel at a far
edge must fit a real game's coordinate policy. Signed lookups use the actual
planner's Euclidean toroidal index and exact committed stored Key equality.
The immutable owner borrow prevents concurrent mutation/eviction while
reading. `view` returns complete metadata Entry, exact origin, registry
fingerprint and payload; `view_cells` and `block_cell` are unstamped read-only
fast paths, not authorization for a later edit/cache signature. `block_cell`
uses Euclidean division in all three signed axes including i32 extrema and
index x-fastest, z-next, y-last. Raw 0 is a present registry state just like
any other; `None` is unavailable/unloaded, never implied air.

Count and **payload** byte ceilings. For n resident slots an owner accepts
configured max payload allocations n+1..2n+1 and max bytes
n×8192+8252 .. 2n×8192+8252, where 8252 is worst-case MCC1 retained
codec bytes. Constructor reserves all payloads + one codec copy. Begin
preflights old resident + **previous staged** + **all new incoming** + one
codec copy before successful supersession. An oversized teleport or
supersession is refused, before dropping any pending/old state. Allocating
new owner staging metadata precedes planner begin; planner itself validates
leaving dirty/pin, bounds, fixed shape, count, ticket/epoch and exact incoming
set. Only successful begin discards prior staged payloads. Actual stage
validates ticket, entering key, duplicate, full codec and expected origin;
reserve accounts current resident + staged + new hot box + temporary codec
copy. A late failed CRC, wrong origin/registry or incomplete commit retains
old state and previously accepted stages; caller can retry/cancel.

Commit checks exact pending ticket/completeness, planner invariant, actual
old modular association and new hot key/slot association before planner
commit; after successful planner publication only moves and drops of
prevalidated private payload boxes remain, no allocation or fallible action.
Overlap retains identical raw cells and complete Entry (owner id, key,
generation/revision/metadata revision/tag/dirty/pin), never exposed staged
payload. Incoming payload gets planner-assigned generation and initial
revision, even if it reuses a modular slot from a formerly loaded Key.

Metadata backing is separately bounded by exact fixed slot counts and actual
Vec capacities ≤392 for each retained or pending array. Measured on 64-bit
host planner Entry ring 56 bytes/slot and hot option ring 24 bytes/slot,
so 80 bytes/slot resident; maximum successful supersession accounts old+new
pending metadata arrays concurrently. `OwnerMemory` reports resident/staged
payload bytes, peak retained bytes, conservative peak reserved byte/count
(includes worst codec and whole requested new set during begin), current
and peak successfully allocated metadata backing. A failed plan may
transiently allocate bounded metadata before refusal, but has no authoritative
state change; instrumentation is not a full allocation trace of failed paths.
Payload cap is intentionally separate from fixed metadata bound. It excludes
registry, borrowed encoded inputs, externally retained returned snapshots,
stack scratch, inline structs, allocator internal rounding/overlap, physical
RSS/PSS and OOM behavior. Fallible Vec reserve prevents publishing invalid hot
state; the pinned codec still uses managed allocations that may terminate on
allocator failure. Do not use this as proof that a phone can allocate a window.

## Exact edit/readback gate

The public owner does not expose the synthetic planner as mutable authority.
Edit needs full current Entry (including owner ID, generation, both revisions
and pin/dirty fields), cell index, expected actual `u16` and new
`BoundCode{fingerprint,raw}`. `bound_line` parses through immutable registry.
Reject stale/foreign entry, missing section, wrong expected value,
wrong registry or unknown raw. Same-value edits are true no-ops and do not
cancel a load. Changed edit increments planner synthetic tag just to trigger
metadata update, checks planner counters and then infallibly changes the
actual validated cell; only successful change cancels pending.
Synthetic tag is **not** a hash, proof or authority. Numeric wraps allowed
only for this non-authoritative marker; planner nonwrapping revision counters
still protect stale Entry checks. Pin/unpin and clean transitions preserve
payload revision and honor metadata revision and epoch; rejected/no-change
operations do not cancel pending. Dirty or pinned outgoing section refuses
move. `snapshot` reserves worst codec output and returns exact current
canonical MCC1 for full stamp, without clearing dirty. `acknowledge_saved`
first reproduces validated bytes for the exact current stamp and requires
byte-for-byte equality with caller-declared readback, including header,
origin, registry, material state and CRC. Only then metadata acknowledged.
This is explicit readback-byte validation, not evidence that caller actually
performed disk write/fsync, that other code is authentic, or crash recovery.
No implicit storage, eviction, data loss, or game integration.

## Tests and reproducibility

`prepare.py` verifies frozen SHA inputs (planner, MCC1/CRC, v2/v1 registry and
SHA256) and generates a new module with this extension. 13 Rust tests pass
(5 actual owner tests, 3 planner tests, 5 included registry/CRC tests):
real encoded registry states and exact origin, negative/positive extremes,
x/y/z seams, uniform/nonuniform including extension raw256, missing vs
present valid states, corrupt/foreign/wrong-origin/duplicate/late CRC,
incomplete commit, old staged supersession refused, exact inclusive caps,
no-op, full stamped current/raw and dirty/pin/readback/stale/foreign checks,
move-out/move-back generation, and 96 deterministic random 3D moves plus
exact acknowledged edits and all retained cells against independent BTreeMap.
Independent source review additionally checked a separate canonical MCC1/CRC
encoder across widths 0/1/2/4/8/16 with 310 extension states, all 32 shapes,
362 commits, 412 actual edits and independent exact readback acknowledgments,
121,139,200 cells / 29,575 immutable views and 15,666 hostile/refusal cases.
All passed; no pending payload became resident.
Independent raw review verified all 864 lookup rows/288 balanced groups,
96 paired statistic blocks, 192 moves/128 phase metrics and 14 allocation rows;
separately rebuilt allocator CSV was byte-identical, including zero commit
allocations/reallocations and peak teleport 6,473,254 requested bytes.

Bench uses synthetic approximately 5/8-ish hash-selected uniform sections and
mixed 4/5-state arrays, not an actual natural-world joint distribution.
Linux x86_64 Xeon Platinum 8573C Dot cloud, Rust1.97 LLVM22.1.6, overflow checks
on. Tests and host runs use pinned compiler; Android ARM64 probe object
compiles; no ARM execution/device benchmark. Exact measured work first,
source/inputs validated outside timings. Raw and adverse timings retained.

### Host actual read-only lookup

Same validated live box contents in three access variants: A BTreeMap of
borrowed exact Key→cell references (additional lookup index, **not** a
fully equivalent owning planner); B actual owner's stamped view; C actual
owner direct immutable `block_cell`. Same signed absolute block queries and
exact independent expected digest/hit/miss, 100k queries per sample.
Local, vertical section boundary (including unloaded top), random present,
mixed every-third outside. CPU5/8 each 12 balanced three-way groups per
case; every permutation twice, 864 rows total. All elapsed time includes
query conversion and accumulation; `CLOCK_THREAD_CPUTIME_ID`, paired order,
wall separate. Percentages are paired median CPU change, not ratio of medians.

| r/h (slots) | direct vs borrowed map CPU5 / CPU8 local | vertical seam | random hits | mixed |
|---|---:|---:|---:|---:|
|1/1 (9)|−18.66% / +114.60%|−20.40% / −19.09%|−76.13% / −66.99%|−60.97% / −55.29%|
|1/8 (72)|−47.11% / −27.66%|−59.01% / −41.66%|−85.88% / −80.21%|−81.42% / −78.50%|
|3/8 (392)|−63.31% / −56.41%|−68.52% / −71.52%|−70.83% / −66.38%|−69.74% / −73.86%|

392-slot random direct median 43.47/78.81 ns/query vs map 132.52/230.10
and stamped 96.07/171.03 ns; paired direct vs stamped −52.70/−48.47%.
Vertical direct vs stamped −67.21/−71.39%; mixed −45.71/−51.36%.
392 random/map, mixed/map 12/12 wins both affinities; mixed/stamped 11/12.
But tiny local case noisy and on CPU8 map faster median; worst paired
direct vs tiny map +251.79%/+678.49%. Mid-size mixed/stamped has adverse
+129.87/+138.62% worst pairs. Avoid universal performance claim. Fast direct
read is an explicitly unstamped API, does not replace stamp checks in writes,
mesh signatures or persistence. The extra borrowed map requested live
metadata for 9/72/392 entries is 232/1952/8968 B respectively; owner direct
avoids extra index. Map alone does not own all authority or perform moves,
so not a fair whole-owner memory comparison.

### Actual load and move path (not A/B or disk benchmark)

For each of 18-slot r1h2 and 392-slot r3h8, 8 alternating moves between
exact distinct frames, mode vertical/horizontal/diagonal/teleport. Retain
exact overlaps, real MCC1 parse/decode incoming. Codec input bytes generated
outside measured region; exact all cells and stamped overlap after every
commit against independent expected arrays outside measured region. 12
independent samples per mode/shape/CPU (=192 rows), 8 moves each.
Begin/stage/commit timed separately; median of sample summed thread CPU
and nearest-rank P95=max of 12 in `summary.json`; wall separate.

| Slots | move | incoming per move | median CPU per move¹ CPU5 / CPU8 |
|---:|---|---:|---:|
|18|vertical|9|0.064 / 0.096 ms|
|18|horizontal|6|0.046 / 0.041 ms|
|18|diagonal|14|0.085 / 0.101 ms|
|18|teleport|18|0.107 / 0.169 ms|
|392|vertical|49|0.598 / 0.615 ms|
|392|horizontal|56|0.592 / 0.610 ms|
|392|diagonal|140|1.395 / 1.746 ms|
|392|teleport|392|3.827 / 4.420 ms|

¹Median total CPU for 8 transitions divided by 8, not per-move samples or
frame-time distribution. Staging/decode dominates the large modes; no
actual coordinate travel/world generation, rendering, I/O, phone or battery
measurements. Real usage still needs explicit bounded scheduling.

Separate requested allocator tracking (no CPU measurement), caller inputs and
registry built outside tracked region; exact live capacity after every stage
matches payload + metadata. **Zero allocations/reallocations during commit**
for every measured transition; net zero after owner drop. Counted requested
memory not physical RSS or actual OS maximum. Retained snapshot output in
caller memory excluded. Actual full requested peak (initialization + moves)
and conservative max payload reservation:

| slots | mode | final owner bytes | peak requested bytes | peak payload reservation |
|---:|---|---:|---:|---:|
|18|vertical|148896|225138|229436|
|18|horizontal|148896|200430|204860|
|18|diagonal|148896|264262|270396|
|18|teleport|148896|297206|303164|
|392|vertical|3242624|3646250|3620924|
|392|horizontal|3242624|3705958|3678268|
|392|diagonal|3242624|4395726|4366396|
|392|teleport|3242624|6473254|6430780|

The last peak column excludes metadata by design. 392 slots retain 3,211,264
bytes actual hot arrays plus 31,360 metadata backing; teleport can entail
6,422,528 payload bytes before committing (old+all incoming), plus encoded
scratch and 48,608 peak metadata. Measured bytes differ from conservative
reserve (actual compact codec inputs smaller than worst-case 8252). Budget
must allow old+new; don't silently evict. No universal default/production
recommendation from these isolated host results.

### Reproduction (same directory)

```sh
D=$(mktemp -d)
python3 prepare.py "$D/generated"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --test "$D/generated/owner.rs" -o "$D/test"
"$D/test"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes "$D/generated/probe.rs" -o "$D/probe"
taskset -c 5 "$D/probe" > results/lookup5.csv
taskset -c 8 "$D/probe" > results/lookup8.csv
taskset -c 5 "$D/probe" --move > results/move5.csv
taskset -c 8 "$D/probe" --move > results/move8.csv
"$RUSTC" --edition=2024 -O -C overflow-checks=yes "$D/generated/alloc_probe.rs" -o "$D/alloc"
taskset -c 7 "$D/alloc" > results/alloc.csv
python3 summarize.py
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --target aarch64-linux-android --emit=obj "$D/generated/probe.rs" -o "$D/probe-arm64.o"
sha256sum -c results/source-inputs.sha256
```

Affinities are logical CPUs in one shared host; use available IDs on another
host. No frequency/core-type isolation or phone performance guarantee. Raw
results, requested allocation counts, exact parity digests, phase timings,
medians/max and reproducible input hashes are included.
