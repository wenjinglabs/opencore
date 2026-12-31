# Optional mutable section-grouped SWD1

Original [flat SWD1 delta and prepared edit](../README.md) source
at the approved ab8bf1d snapshot is unchanged. This separate source
experiment appends an extension into a freshly generated pinned
temporary module, not a new world/authority, hot collision array,
game/APK, actual disk or Minecraft import. Same original 0..7
material domain, bound generator/registry and nonzero world16
identity, signed section x/z and local cell semantics, revision,
current/base compatibility checks, exact same unchanged SWD1 wire.

## Representation and transaction

Sorted section descriptors (x,z plus owned Vec of Local), local
records sorted by cell, each **4 B (u16 local cell, u8 base, u8 value)**.
On this host descriptor32 B vs flat Entry16 B. No global key hash
or duplicate entry. One nonempty group per changed section, lookup
binary searches section then local cells, mutation shifts only
small local records or (on section insert/remove) descriptors.
Exact total live entry count and local retained capacity bytes
maintained; backing = metadata Vec capacity * descriptor + all
local array capacities. Retained capacity slack counted, not just
live entries. Each local cap <=4096 and <= entry limit; group cap
<= entry limit; total byte cap also bounds all local slack.
No hidden compaction or implicit eviction. Last revert removes
descriptor/drops local array; release_empty explicitly drops
remaining metadata capacity with no revision reset.

- Same validation precedence as original: revision/current before
  mutation, valid key and materials, trusted generator known base
  and stored exact base match; returning to base removes record,
  no-op no revision increment, checked overflow/max16384 entries.
- New entry may stage replacement local Vec only (geometric
  growth from1), or new group local allocation plus replacement
  metadata Vec when needed. Strict old full backing + *all* new
  requested bytes cap checked before allocation; actual local
  capacity and requested meta, then actual capacities combined
  checked before staged operations finish. New metadata Vec is
  empty reserved space; commit moves old descriptor/Vec ownership
  into it, **never copies existing local arrays**, no allocation
  after preparation. Existing capacity insert/update/remove same
  exact semantics. All observed refusal paths leave state unchanged;
  allocator rounding/physical OOM not guaranteed.
- Exclusive borrowed `prepare_edit` returns plan with actual
  staged_backing and changed status. Dropping aborts, frees staged
  buffer, preserves identity/revision/entries/backing. Commit
  infallible logical update only after caller's exact checked
  disjoint owner mutation, if ever integrated. Direct edit wraps
  prepare+commit. No actual owner/disk/FFI transaction here.
- Direct grouped decode verifies entire canonical existing SWD1
  header104 (world16 included), version/reserved/identity,
  revision/count/exact length/CRC, ordered unique keys, material
  states and generated base **before allocating any groups**.
  Count exact groups and runs, allocate exact metadata/local
  backing within input-inclusive cap; failure drops staged result.
  Direct canonical encode traverses sorted sections/cells with
  same generated-base validation, exact 12-byte wire records and
  same CRC, charge live backing+output capacity. Materialize
  regenerates exact 4096 base cells then overlays local sorted
  records checking base. No extra flat copy or caller world mutation.
- Optional `from_flat` consumes validated flat Delta only after
  complete exact grouped staging, with original+new peak cap.
  If no strict backing gain (e.g. one entry per section), budget
  or allocation refusal returns original flat ownership intact.
  No hidden representation switch; direct new grouped can still
  have metadata loss if caller explicitly selects it. New grouped
  is not chosen automatically.

## Correctness and reproduction

```sh
BUILD=$(mktemp -d)/generated
python3 prepare.py "$BUILD"
rustc --edition=2024 -O -C overflow-checks=yes --test "$BUILD/delta.rs" -o /tmp/mutable-group-tests
/tmp/mutable-group-tests --test-threads=1
rustc --edition=2024 -O -C overflow-checks=yes "$BUILD/probe.rs" -o /tmp/mutable-group-probe
taskset -c 5 /tmp/mutable-group-probe > results/host5.csv
taskset -c 8 /tmp/mutable-group-probe > results/host8.csv
taskset -c 7 /tmp/mutable-group-probe --caps > results/cap.csv
rustc --edition=2024 -O -C overflow-checks=yes "$BUILD/alloc_probe.rs" -o /tmp/mutable-group-alloc
taskset -c 7 /tmp/mutable-group-alloc > results/alloc.csv
taskset -c 7 /tmp/mutable-group-alloc --prepared > results/prepared-alloc.csv
python3 summarize.py
rustc --edition=2024 -O -C overflow-checks=yes --target aarch64-linux-android --emit=obj "$BUILD/probe.rs" -o /tmp/mutable-group-arm.o
```

14 tests pass (9 inherited +5 mutable grouped). 120k randomized
128 signed section edit/no-op/revert/prepare/abort histories
against exact flat and independent BTreeMap, max16384; same wire,
materialize and revision, direct decode identity/world mismatch,
repaired malformed framing/CRC/order/state/base and overflow,
strict exact capacity boundaries/−1 for local and global growth,
abort no stage publication, empty group release, no-gain conversion
returns exact original, stale/current/base/error precedence.
Independent review 300,000 histories, 58,674 edits/128,344 refusals/
24,506 aborts, 13,811,712 exact materialized cells, 738 independent
CRC canonical wires plus max and hostile decode. Separate counting
allocator proof 16,384 prepared commits and64 staged aborts:
1032 successful-stage allocations,
**zero allocations/reallocations at commit**, exact prior+staged
additional bytes, drop returns net0. ARM64 object compile-only.

## Host benchmark

128 signed synthetic sections, same deterministic original base;
densities 1/8/32/128 edits per section. Ordered append vs shuffled
insert, 50k random existing-value updates, 20k revert/reinsert
cycles, mixed prepared edit/get (50k from 8 per section), full
materialize and exact same encode+decode wire. Twelve alternating
AB/BA pairs per case CPU5 and CPU8, 720 timed runs. Every op/status
against independent BTreeMap-generated trace, final revision and
all 524,288 reconstructed cells against base+expected overlay,
exact identical full wire bytes and digest across paths. Setup
outside timing. Encode/decode roundtrip is memory-only same format,
no disk or durable state. Separate requested-allocator tracking
for mutation-only cases excludes caller trace and independent map;
actual retained/peak incl staged old+new. Tight-cap ordered prefix
probes independently verify accepted prefix and atomic refusal,
not comparing different partial worlds as identical. Host x86_64
thread CPU ns and monotonic wall, paired medians and worst P95
nearest rank of12. No mobile/energy/FPS/RSS claim.

## Results and decision

Actual mutation-only retained and peak requested allocator backing for
ordered/shuffled insertion of same final 128 sections:

| Edits/section | Flat retained | Mutable grouped retained | Flat staged peak | Grouped staged peak |
|---:|---:|---:|---:|---:|
| 1 | 2048 B | 4608 B | 3072 B | 6404 B |
| 8 | 16384 B | 8192 B | 24576 B | 8208 B |
| 32 | 65536 B | 20480 B | 98304 B | 20544 B |
| 128 | 262144 B | **69632 B** | 393216 B | **69888 B** |

At max16384 entries mutable grouped retained −73.44%, peak −82.23%.
Group metadata 4096 B included (128x32), local65536 B. Initial
one-entry-per-section has a clear loss. Mutation allocation counts
differ: max insertion flat12 staged allocations vs grouped1032
(small local growth), no realloc, all backing freed on drop.
Sparse last-record revert/reinsert removes/recreates groups:
20,000 extra allocations in grouped vs 0 flat; no hidden retention
of empty groups.

Paired median thread CPU grouped vs exact flat CPU5 / CPU8:

| Work | CPU5 / CPU8 | Wins (of 12 each) |
|---|---:|---:|
| Ordered append1 | +90.91 / +95.62% | 1/0 |
| Ordered append8 | +90.04 / +91.47% | 1/1 |
| Ordered append32 | +36.63 / +1.21% | 1/6 |
| Ordered append128 | −1.31 / +5.41% | 7/5 |
| Random insert1 | +95.88 / +84.48% | 1/0 |
| Random insert8 | −6.20 / −5.97% | 7/8 |
| Random insert32 | −70.02 / −72.61% | 10/12 |
| Random insert128 | **−93.33 / −92.80%** | 12/12 |
| Random update8 | −12.36 / +13.79% | 9/4 |
| Random update128 | −34.84 / −35.57% | 10/12 |
| Revert/reinsert1 | +56.28 / +40.49% | 1/0 |
| Revert/reinsert128 | **−96.82 / −96.54%** | 12/12 |
| Mixed prepared8→larger | **−80.82 / −84.28%** | 12/12 |
| Materialize128 | +0.48 / −16.32% | 6/8 |
| Same wire roundtrip128 | −14.28 / +13.54% | 8/5 |

Dense random insert and revert consistently benefit from moving
small local records instead of shifting the entire flat ordered Vec.
Example random insert128 CPU5 median 2081.8→123.4 ns/operation;
revert/reinsert128 3259.9→110.4 ns/op. Even worst observed matched
ratios are −88.22/−84.93% for random insert128 and −96.12/−95.83%
for revert/reinsert128. Mixed prepared trace exact same reads,
changes/noops/cap refusals and final state, both methods use
exclusive prepared commit. Other workloads have noisy or adverse
tails (e.g. random insert8 CPU8 worst +496.43%, ordered append128
CPU8 worst +372.71%), no universal optimization claim.

Same explicit peak backing cap, ordered insertion prefix (stop
on first Budget, different accepted partial worlds):

| Cap | 128 edits/section flat accepts | Grouped accepts |
|---:|---:|---:|
| 4096 | 128 | 928 |
| 16384 | 512 | 3776 |
| 65536 | 2048 | 15296 |
| 131072 | 4096 | 16384 |
| 262144 | 8192 | 16384 |

At one edit/section and cap4096, flat128, grouped64 only, so
metadata-heavy sparse case remains worse. Encode can still refuse
when mutable entries fit because SWD1 output coexists with live
backing: full max wire196716 B + grouped69632 requires266348 B,
above262144 cap. Never bypass output budget, truncate save or
change wire to claim success. Full cap and encode status raw
records in results/cap.csv.

**Decision:** keep exact flat as original/current safe mutable
path for sparse, ordered/one-per-section or unknown workload.
Mutable grouped is a strong optional candidate when many edits
per section and random insert/revert dominate, or explicit memory
budget requires smaller staged backing. Conversion only if exact
old/new backing/headroom and gain proven; no automatic default,
no production owner or APK, no actual durable/game/mobile claim.
No need to change canonical SWD1 wire to obtain data-structure
savings. All source hashes and unfavorable results retained.
