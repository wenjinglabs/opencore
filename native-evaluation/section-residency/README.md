# Bounded section residency metadata: rolling window prototype

Original independent source experiment following the
[bounded MCSR subsection store](../section-world/README.md).
No existing SparseWorld, VXL1/VXS2, renderer, APK or real game world modified.
This is a **metadata-only planner**, not actual chunk loading/generation,
disk writeback, decompression, section data/cache eviction, or Minecraft
compatibility; no real data can be discarded here. Caller remains responsible
for loading/validating bytes, save durability, bounded asynchronous I/O,
cancellation, world/render invalidation, and physical payload ownership.
Acknowledgements are caller metadata declarations, not proof of load/save.

## Scope and exact order

One square layer; section coordinates X/Y/Z in ±1,875,000 (16× aligned
origin in ±30,000,000 matching prior v1 storage), fixed y layer,
radius0..31, odd side1..63, resident entries ≤3969. Entire destination
rectangle must fit domain; signed extremes reject before state mutation.
Square radius held constant. Key order lexicographic x,z; missing
metadata is distinct from actual air (no payload semantics).

Baseline enumerates whole old/target rectangles and filters overlap.
Candidate generates only old/target rectangle differences using disjoint
strips in the same lexicographic x,z order. Intersection known explicitly;
if disjoint, emit whole rectangle, if stationary both use common empty
plan fast path. Enter/leave vectors exactly reserve known difference
count. Both use the same fixed Euclidean-modulo ring slots; any contiguous
side coordinate range maps bijectively, so overlapping keys retain their
slot, exact generation/revision/dirty/pin metadata. No unbounded history
or tombstone cache.

## Two-phase safety boundary

- Window has process-unique checked instance ID (AtomicU64, relaxed
  counter for uniqueness only; no shared mutable state/concurrency
  semantics). Stamps carry instance, key, generation, revision.
  Generations never reused inside that instance; no persisted token
  claims across restarts or authentication/capability claims. Caller must
  not fabricate acknowledgements/stamps.
- prepare validates rectangle and computes delta, refuses any dirty or
  pinned leaving key. Success supersedes previous request ID even if
  stationary. A private plan captures instance, metadata epoch, from/to,
  request ID and exact ordered enters/leaves. Failure leaves all logical
  metadata/counters unchanged; transient bounded plan allocation possible.
- commit prechecks same instance/request/epoch/current center, exact
  enter acknowledgments in canonical order, all dirty/pin leaving guards,
  ring occupancy and counter overflow before any logical mutation.
  Clear leaving metadata, add new entries with fresh checked generation,
  preserve all overlap state. No-op stationary commit changes no epoch.
  Stale plan, duplicate/wrong/out-of-order/partial incoming ack reject.
- mark_dirty increments exact current stamp revision (caller decides real
  payload edit/no-op), invalidates existing plans through metadata epoch.
  acknowledge_saved requires current exact revision; an old save cannot
  clear newer dirty edit. It does not perform or prove a disk write.
  Pins change epoch only if changed, so stale prepared evictions reject.
  Even dirty/pinned overlap may remain; any leaving dirty/pinned entry
  refuses movement until explicit save acknowledgement/unpin.
- Ring slot lookup validates actual key, not modulo alone; old generation
  cannot alter a reloaded same coordinate or another instance/layer.
  All counters checked before mutation, no wraparound. Single-threaded
  ownership; no actual async task queue.

Bounded metadata only does not establish process OOM recovery:
Rust vector allocation may fail/abort at allocator/OS level. Size
is small and explicitly capped; a real streaming pipeline must account
for old+incoming payloads and uploads, in-flight loads, and independent
dirty persistence. If all incoming payloads were held at once after
teleport, memory could transiently double; this prototype does not permit
claiming that is solved. The independent storage never implicitly evicts.

## Verification

Five Rust tests: six radii ×300 randomized moves against independent
BTreeSet exact ordered deltas and retained overlap stamps, signed bounds
including i32 extrema and radius31, dirty/pin/exact revision ack,
cross-instance stale plan/stamp/ack, supersession and stale/incomplete
ack rejection including duplicates, dirty/pinned overlap retention,
fresh generations on reload, atomic counter exhaustion. Reviewer
independently tested 21,600 mixed operations, 6,370,914 entries, dirty
and pin refusals, stale/incomplete rejection, with no silent eviction.
AArch64 Android Rust ELF object compiles; **not run on ARM**.

## Host metadata repeated update benchmark

CPU-pinned Linux x86_64, Rust1.97, 12 alternating AB/BA pairs. Full
square A vs strips B, both same resident ring and exact plans/acks.
Timed prepare + caller-generated metadata ack vector + commit; dirty
case additionally marks current center dirty and acknowledges it
through the exact revision before each zigzag step. No payload/load/save
I/O, camera rendering, geometry, memory page residency, or frame timing.
Each sample checks identical entered/left counts, final full metadata
digest and all measured capacity; tests compare complete intermediate
states. [Raw final pairs](results/host-paired.csv) and
[summary](results/summary.json):

| Workload | Moves/sample | Paired median wall change B/A | B wins/12 |
|---|---:|---:|---:|
| Stationary radius31 | 50000 | -21.79% | 7 |
| Horizontal radius2 | 5000 | +54.81% | 4 |
| Horizontal radius31 | 5000 | -87.64% | 12 |
| Diagonal radius31 | 5000 | -74.68% | 12 |
| Teleport radius31 | 400 | +7.15% | 4 |
| Dirty-mark/save-ack zigzag radius31 | 5000 | -83.97% | 12 |

Radius31 horizontal/dirty zigzag enumeration visits 39,690,000→630,000
cells, diagonal visits 39,690,000→1,250,000; actual entered/leaving
metadata count unchanged. Teleport enumerates all required entries, no
asymptotic benefit, both stationary enumerate zero. Enumeration counts
exclude shared metadata validation/commit work; wall includes them.

Identical logical resident metadata backing: radius31 158,840 B, radius2
1,080 B; step plan vectors peak 1,008 B + ack vector 1,512 B, diagonal
2,000 +3,000 B, teleport 63,504 +95,256 B. These numbers exclude vector
allocator headers, stack/Plan object, actual data, RSS/GPU and any
concurrently retained plans. Caller can retain old superseded plans
externally; planner cannot enforce their deallocation. Full and sparse
own the same memory. 100-Hz thread CPU counters may quantize tiny samples
to zero; wall is primary. Archived exploratory measurements before the
common direct stationary fast-path differ (especially tiny stationary
and radius2). Small/no-overlap cases uncertain or regress, so no
universal switch, keep full baseline and large high-overlap candidate.
No whole-game FPS/memory/ARM performance claim.

## Reproduce with local Rust, no network

    rustc --edition=2021 -O -Dwarnings --test residency.rs -o /tmp/residency-tests
    /tmp/residency-tests
    rustc --edition=2021 -O -Dwarnings host_probe.rs -o /tmp/residency-probe
    taskset -c <allowed-cpu> /tmp/residency-probe >/tmp/residency-pairs.csv
    rustc --edition=2021 -O -Dwarnings --target aarch64-linux-android --crate-type=lib --emit=obj residency.rs -o /tmp/residency-aarch64.o

No compiled binaries included. Future integration must retain the data
owner and validated section codec, safely stage payloads and I/O under a
separate byte budget, enforce dirty acknowledgement as actual durable
versioned writes, and prevent late async results from bypassing plan
identity. Metadata status alone is not physical chunk residency.

## Adaptive metadata candidate (C3, additive experiment)

Research inspiration only: Losasso and Hoppe's 2004
[Geometry Clipmaps](https://hhoppe.com/proj/geomclipmap/) incrementally
refill viewer-centered grids, and Asirvatham and Hoppe's
[GPU Gems 2 chapter](https://developer.nvidia.com/gpugems/gpugems2/part-i-geometric-complexity/chapter-2-terrain-rendering-using-gpu-based-geometry)
describes wrapped grid addressing. Our fixed one-layer metadata window
uses broadly similar incremental rectangle accounting; it does not
implement their nested terrain LOD, GPU geometry, visual transitions,
or any voxel simulation. No performance extrapolation from the papers.

New optional method `Window<false>::prepare_adaptive` chooses strips only
when radius≥16 (at least 33×33, area≥1089) and retained overlap≥75% of
the square. Safe integer absolute differences handle extreme signed
coordinates, and the predicate never bypasses full coordinate/range
validation. Stationary, initial, smaller radius, large jumps/disjoint
or lower overlap select ordinary full preparation. No mutable policy
state, fields, allocations, capacity, ordering, generation/revision,
eviction or safety semantics added. The common specialized
`prepare_impl` is explicitly not inlined so fallback and full baseline
invoke the same implementation in this final C3 experiment. Existing
`prepare` API remains baseline (or explicitly chosen strips for the
original Window<true>); neither automatically invokes the adaptive
method.

Threshold is conservative host evidence, not a proven globally optimal
policy. Earlier committed A/B results correspond to the previous source
revision; their raw files remain unchanged. C1 tested a combined dynamic
geometry gate; C2 additionally tried direct full enumeration for
disjoint windows instead of membership tests. Both had inconsistent
small/no-overlap results and are not selected. Exploratory raw
[C1](results/adaptive-c1-paired.csv) and
[C2](results/adaptive-c2-paired.csv) preserved. Final
[C3 raw](results/adaptive-c3-paired.csv) and
[C3 summary](results/adaptive-c3-summary.json) use this current source.
12 balanced AC/CA pairs for each of 10 precomputed mixed movement
distributions; includes dirty-save declarations 10% of standard mixed
moves. Each matched sample checks all entered/leaving counts, final
complete metadata digest, plan/ack capacity and resident capacity.
The extra sixth Rust test compares both full/candidate at all 6,000
deterministic mixed steps across six radii including exact threshold
boundary and extreme-coordinate rejection. Independent review: 25,200
mixed operations, 3,486 exact ordered plans, 870 commits, 7,522,192
entry comparisons, 2,262 stale and 170 incomplete rejections, 2,852
dirty and 1,256 pin refusals, exact examined counts for threshold and
fallback. ARM64 Android object compile-only.

| C3 case | Paired median wall change C/A | C wins/12 |
|---|---:|---:|
| Mixed r2 | -0.45% | 7 |
| Mixed r7 | +13.68% | 4 |
| Mixed r15 | +4.29% | 5 |
| Mixed r16 | -48.43% | 12 |
| Mixed r31 | -59.96% | 12 |
| Stationary-heavy r31 | -15.24% | 10 |
| Teleport-heavy r31 | -9.72% | 11 |
| r31 alternating 75% overlap boundary | -19.11% | 11 |
| Only teleport r31 | +3.13% | 4 |
| Only stationary r31 | +15.21% | 4 |

All three smaller-radius workloads and only-teleport/only-stationary
have identical examined counts to A; CPU counters are coarse and
wall variation is significant, even when the same full function is
called. C3 tails regress for only teleport/stationary; **no universal
default enabled**. Small-radius and nonoverlap cases should stay
ordinary full at call site; optional C3 for measured large
high-overlap mixed workloads only. Do not treat this static gate as
on-device optimal, actual memory/payload or I/O optimization,
or estimate Android frame rate from it.

    rustc --edition=2021 -O -Dwarnings adaptive_probe.rs -o /tmp/residency-adaptive-probe
    taskset -c <allowed-cpu> /tmp/residency-adaptive-probe >/tmp/adaptive-c3-pairs.csv
