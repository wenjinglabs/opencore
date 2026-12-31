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
