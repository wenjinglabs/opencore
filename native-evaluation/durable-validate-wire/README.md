# Metadata-only durable SWD2 / NWP2 validation study

**Isolated source-only candidate. Reject an automatic/default replacement.**
The current single original Rust engine and released Android libraries,
storage namespace, save wire and JNI semantics remain unchanged. This is not
another game/renderer, an alternative storage format, or Minecraft/Java/mod
compatibility work. Only authored synthetic private worlds were used.

## What work is eliminated, and what is not

The guarded D224 and F256 stores call the complete SWD2 or NWP2 decoder
many times (candidate/old validation, inspect primary/previous/stages,
pre-publication exact comparisons, authoritative readback/resynchronization).
Most store calls need **only** the returned metadata, not a decoded sparse
Delta that is immediately dropped. At the full 16,384-entry limit this
unneeded requested entry backing is 327,680 bytes per materialization.

A is the exact prior canonical code. B factors the existing single complete
SWD2 decode preflight into a private borrowed-wire validator. The existing
header/version/length, identity/registry/generator, revision, count, CRC,
signed coordinate/cell range, valid material/nonredundant value, strict
sorted order and exact regenerated base checks execute in the same order.
It still enforces the same logical `input.len() + entry_count * size_of::<Entry>()`
budget. The actual full decoder then allocates/reserves exactly as before
and verifies **actual** returned capacity before materializing the entries.
No skipped CRC, hash-only cached proof, signature substitution, guessed
base or duplicate parser. Store-only validation returns revision/count and
exact expected identity without the discarded second-pass allocation/copy.

The pair validator shares the exact existing NWP2 outer header, generator/
world/pack/registry/policy identity and CRC, record kind/length/generation,
fixed inline full NMIN decode and no-trailer checks. Store-only validation
then uses the same SWD2 preflight and checks delta revision ≤ pair generation.
Full public pair decoding and actual live-world/inventory reopen still
materialize a Delta and validate all capacity and canonical state. Actual
NWP2 stock and edit/craft authority are unchanged. Only private generated
store validators select B; all exact old-byte CAS, staged writes, fsync,
directory sync, atomic rename/no-clobber, lock/metadata guards, prior/pending
refusal, exact complete authoritative readback, stamped resident ACK,
reconcile/discard semantics, error propagation and previous retention are
unchanged. No extra writes, automatic retries, cleanup, fallback or
migration. A successful metadata read is **not** a save/ACK or proof a later
full decode will have adequate memory.

A's metadata operation may fail if its unnecessary entry-vector allocation
fails (or if an allocator reports more capacity than requested, beyond the
logical budget). B does not make that allocation; a logically valid
metadata operation may therefore succeed in those circumstances. This
removes an allocation/capacity-dependent refusal from the store-only path,
not a logical limit. Under pressure, actual invalid data still fails closed;
allocation-failure error precedence relative to subsequent pair-generation
check can differ but cannot turn invalid data into success. An actual
materializing decode/reopen still requires the original fallible allocation
and real capacity checks. The directed allocation-failure test below proves
the distinction. This is NOT an allocation-free entire store: actual bounded
raw file bytes, inline/stack validation, snapshot/proof/live owner/Delta,
FD/filesystem buffers and actual materializing decode remain.

## Source provenance and reproduction

`prepare.py` verifies every leaf of the exact prior durable SWD2/NWP2 and
standalone D224/F256 source manifests, then generates their approved code in
a fresh isolated scratch directory. Checked exact mechanical splices
apply only in B's generated Delta/pair/store/pair-store leaves. Existing
source and test files outside this directory are not modified. The shared
core probe source comparison covers 97 leaves: 91 byte-identical, two
generated-path bindings only, four intended changed files. F256 actual
normal code uses only the three relevant delta/pair/pair-store changes;
unused SWD2 store source remains untouched there. `core-source-diff.txt`
records the generated test-source leaf hashes. JNI ABI/C shim/Java source,
owner, controller, rendering and scene/stock/durable authority code are
not changed. Probe validation hooks and allocator failure/counter hooks
are test-only, absent from normal JNI builds.

For actual measurements and tests on the Dot cloud:
- Set `RUSTC` to verified locked Rust 1.97 toolchain; run
  `./run-core.sh /fresh/scratch/core` (generates/builds A/B counted and
  plain arms, exact full core gate). Mesa host EGL/GLES shared libs required.
- Run `./measure.py 8 2 2 /fresh/scratch/core/counted-A /fresh/scratch/core/counted-B raw.csv counted`,
  and equivalent plain using plain-A/B, CPU1 or8, 8 groups ×2 samples.
  Set `WIRE_BENCH_ROOT` to a new dedicated owned ext4 scratch directory,
  add final argument `io` and use four groups for the separate block-backed
  load/changed-save slice. Never select user save directories. All output
  paths must be new. `summarize.py` recomputes every paired median/P90,
  operation P95, work/receipt/digest and exact counted allocation result.
- Set verified `NDK_LLVM` (r27c), `JAVAC` (21) and host `JNI_INCLUDE`;
  `./run-native.sh /fresh/scratch/proof editable B host` (or finite,
  A or B, host or arm) runs the exact prior frozen flags, ABI and Java test
  harness with only this isolated generated source entrance.
  Normal ARM64 API29 is a link/ABI probe, not execution on ARM.

Benchmark fixture authored from exact original generated terrain removal
history at distant signed coordinates (not replayed thousands of gameplay
edits or a real player save), exact 2/4096/16384 entries, or16383 for the
changed-save case with one real resident ray edit. NWP2 sample has original
8 slots, 8 slate, no non-base amber in authored entries; the actual measured
changed save happens AFTER one true named craft + one accepted stamped
placement. D224 performs actual original stamped remove. Initial setup,
stock/ray mutation, and independent exact replay/readback checks outside
the save timer. **Save itself** includes real guarded old/new, complete
canonical verification, unchanged fsync/CAS/publication/readback and actual
owner ACK. Actual open builds full live original owner and verifies exact
snapshot/status, load reads both primary+previous. All cases verify
complete authoritative byte digest/length/live and paired revisions/stock.
No-op save retains its original sync/readback, not a shortcut.

## Measured memory (separate counted build)

Actual x86_64 host Rust requests, **not process RSS/physical memory,
graphics memory, or allocator-reserved bytes**. Counter records successful
allocation/reallocation requested sizes, net requested live and peak over
the measurement entry baseline. Existing live state before entry,
allocator overhead/rounding and possible internal physical reallocation
transients, C/OS/file cache, stack and graphics driver memory not included.
Cumulative requests are total bytes requested over repeated temporary
operations, not simultaneous memory. Actual complete open may retain its
real allocated original owner/Delta at return.

192 operation samples /48 balanced AB/BA groups on CPU8, 24 exact cases,
identical complete pair/wire digests/metadata across arms and deterministic
counts/capacities across every pair. All 24 candidate request counts and
cumulative bytes lower; no incremental requested-live peak higher.
Representative exact bytes:

| Actual operation (authored entries before edit) | Peak A → B | Cumulative requests A → B |
|---|---:|---:|
| SWD2 read 4096 | 213,174 → 131,274 (-38.4%) | 295,094 → 131,274 |
| NWP2 read 4096 | 213,790 → 131,890 (-38.3%) | 295,710 → 131,890 |
| SWD2 read 16384 | 852,150 → 524,490 (-38.5%) | 1,179,830 → 524,490 |
| NWP2 read 16384 | 852,766 → 525,106 (-38.4%) | 1,180,446 → 525,106 |
| SWD2 open 16384 | 1,114,403 → 786,743 (-29.4%) | 4,111,394 → 2,145,374 |
| NWP2 open 16384 | 1,264,505 → 1,264,505 (same) | 4,656,727 → 2,690,707 |
| SWD2 changed save 16383 | 1,114,406 → 786,742 (-29.4%) | 7,410,735 → 3,151,115 |
| NWP2 changed save 16383 | 1,115,330 → 1,050,009 (-5.9%) | 9,382,093 → 4,467,133 |
| SWD2 no-op save 16384 | 1,114,402 → 786,742 (-29.4%) | 3,277,272 → 1,311,232 |
| NWP2 no-op save 16384 | 1,115,326 → 1,050,009 (-5.9%) | 5,246,474 → 2,625,094 |

At large changed-save SWD2 27→14 and NWP2 36→21 requests; actual complete
NWP2 open peak remains owner/whole-pair dominated. Store peak improvement
is not a 38% claim for gameplay/whole engine. Counted timing fields are
retained for reproduction, not used for latency acceptance.

## Separate uninstrumented CPU/wall timings (tmpfs fixtures)

Plain A/B binaries use identical optimized flags and **no global allocator
override**; counters are zero (setup/end outside measured interval).
1,536 actual operation rows, 384 balanced AB/BA groups, 48 summary records
covering exact24 case workloads on each CPU1 and CPU8, 8 groups per case
and 2 observations per arm/group. Thread CPU and monotonic wall clocks;
paired ratio compares per-group medians (B/A), P90 across eight groups is
nearest rank, effectively max. Per-operation P95 retained separately. Host
cloud concurrent unrelated work/compilation, warmed page cache, no physical
device/thermal/energy measurements. Default synthetic fixture root here is
RAM-backed Linux tmpfs, not disk/Android flash; real fsync/guard/rename calls
still execute. Do not claim cold-storage latency or Android power-loss
durability from tmpfs.

| Actual tmpfs workload | CPU median ratio CPU1 / CPU8 | grouped CPU P90 CPU1 / CPU8 | wall median CPU1 / CPU8 |
|---|---:|---:|---:|
| SWD2 max read | .466 / .718 | .620 / 2.584 | .466 / .718 |
| NWP2 max read | .746 / .827 | 1.503 / 1.324 | .744 / .869 |
| SWD2 max changed save | .776 / .790 | 1.011 / 1.118 | .778 / .854 |
| NWP2 max changed save | .869 / .892 | 1.232 / 1.467 | .872 / .923 |
| SWD2 4096 changed save | .782 / .657 | 1.013 / 1.493 | .778 / .616 |
| NWP2 4096 changed save | .884 / .854 | 1.067 / 1.092 | .883 / .827 |

47/48 grouped CPU P90 ratios and 44/48 wall P90 ratios exceed1.0; small/
control workloads and full reopen are mixed, even when some large CPU
medians improve. The absolute savings are highly workload-dependent
(see raw ns columns), and tail nonregression is not proven. Do not enable
by default just from deterministic allocation reduction. A future narrowly
gated same-device large-save optimization may be worth evaluating without
weaker checks. This is not mobile FPS/P99, total memory, battery or power
evidence.

## Separate block-backed ext4 timing

A separate smaller uninstrumented actual filesystem workload used a
dedicated new synthetic fixture root on the Dot cloud workspace's Linux
ext4 block-backed mount (all fixtures deleted only from that root after
completion). Still normal warm host file cache/cloud scheduling, actual
fsync and publication calls, not a physical power-cut/Android flash test.
256 measured operation rows /64 balanced AB/BA groups /16 summaries;
8 load/changed-save cases on each CPU1 and8, 4 groups ×2 observations
per arm. The filesystem benchmark and tmpfs samples are not combined.

| Actual ext4 workload | CPU median ratio CPU1 / CPU8 | wall median ratio CPU1 / CPU8 | grouped wall P90 CPU1 / CPU8 |
|---|---:|---:|---:|
| SWD2 max changed save | .705 / .767 | .750 / .788 | 1.279 / .988 |
| NWP2 max changed save | 1.033 / .748 | 1.140 / .736 | 1.688 / .945 |
| SWD2 max read | .863 / .892 | 1.269 / .888 | 4.599 / 1.475 |
| NWP2 max read | .635 / .990 | .877 / .990 | 1.692 / 2.469 |
| SWD2 4096 changed save | 1.092 / .903 | 1.288 / 1.008 | 1.853 / 1.191 |
| NWP2 4096 changed save | .646 / 1.008 | .743 / .867 | .936 / 1.088 |

12/16 grouped CPU P90 and11/16 wall P90 ratios exceed1.0. Absolute
median wall for same large SWD2 changed save was 189.04→167.95ms on CPU1
and96.79→81.79ms CPU8; NWP2 213.89→322.94ms and179.45→125.42ms.
Medians of absolute times are not the paired ratios; raw CSV preserves
both. Filesystem/host variation remains substantial; no general latency
nonregression, no automatic rollout.

## Actual correctness and normal ABI

Both isolated A and B actual Rust host gates passed 79/79 each, including the
existing SWD2 and NWP2 real stamped owner/negative-Y seam, paired stock
and world save/reopen, exact old/candidate readback, obstruction/conflict,
partial actual stamped ACK, hostile malformed/foreign bytes and real
subprocess abrupt cut cases, plus actual Mesa pixel equality gates.
The added 6,368 exact store metadata-vs-full decoder parity cases (355
accepted) include deep repaired inner/outer CRCs, malformed record and
slot fields, signed extremes, last-entry corruption and bounded full
16,384 entries. A directed 40,960-byte reserve failure shows store-only
metadata B avoids the allocation, while actual full Delta and NWP2
decode still return Allocation. The exact decoded logical budget boundary
is enforced. The actual baseline A control independently returns exactly
355 accepted of the same 6,368 cases and refuses the injected allocation
for store-only metadata, as expected.

Existing actual JDK21 JNI `-Xcheck:jni` candidate D224 gate 37,912 checks, 24 exact RGBA+D24 frames/460,800 pixel positions, 20 accepted
explicit pbuffer swaps, 4 actual subprocess cut scenarios; independent
4,034 actual profile checks,57,600 pixel positions, exact signed edit
and durable bytes and tiny-budget refusal. Candidate F256 actual1,941
checks,12 exact RGBA+D24 frames/230,400 pixel positions,12 accepted pbuffer
swaps, four actual crafts/three placements/one destructive no-drop,
signed seam/full paired disk reopen and fault gates. Independent 1,126
profile checks/9 exact frames and accepted swaps, all3 profiles exact
whole pair/color/depth bytes and tiny far-shift unchanged refusal. These
are actual software Mesa host pbuffer operations, **not actual physical
display or phone execution**. No combined production old100/126 ABI
package was built or changed by this experiment.

Actual normal ARM64 API29 NDK r27c stripped standalone JNI links:
- D224 A607,456 bytes → B606,216 bytes (-1,240), exact26 scoped exports.
- F256 A747,888 bytes → B747,768 bytes (-120), exact26 scoped exports.

Each fresh A/B uses prior exact approved source/flags, same actual verified
tools, six identical dependencies, four 16KiB-aligned LOAD program headers,
nonexecutable GNU stack and no TEXTREL/test exports. Actual fresh output
size/hash can differ from historical binaries because generated absolute
source bindings differ; compare these same study arms, not historical
byte identity. Exact hashes, generated source closure and actual ABI
in `results/arm.txt`. ARM cross-link only, no mobile runtime/physical
performance claim.

**Decision:** retain the exact separate measurement/source study as an
optional future device-gated memory optimization. No code, format,
config, behavior default or APK change. All complete raw timing and
allocation samples, tests and hashes are retained in the study.
