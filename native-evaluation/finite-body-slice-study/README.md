# F256 original finite gameplay: borrowed collision body box

Isolated source-only experiment over the actual original finite
NWP2/edited-SWD2 owner/controller core used by F256, exact source pins
from `multi-y-finite-pack` and F256 JNI recipe. No new engine or physics,
no durable format or generator/hash change, no render change, no Java
mods, external assets or user world. No APK, installation, performance
default or production modification. Actual finite `Session` horizon and
controls (8-slot original finite stock, same sample pack, actual
edited owner, seed41 and signed world fixture, same payload budget).
Not whole JNI/GL/disk/app path. Actual finite wrapper source and
owner remain unchanged apart from narrow immutable lookup helper.

Earlier `section-pose-local-ring` optimized per-cell lookup geometry
with retained96 B map (source-only), and existing controller already
caches unchanged moving-axis occupancy intervals across contact
bisection. This study is different: the geometry itself already in
`LocalFrame` is sufficient to **borrow one actual committed section
for multiple cells in a body box**. No retained map, pointer, derived
occupancy/cache or new metadata. Motivation: LLVM official LICM/alias
analysis documentation explains moving invariant work out of a loop
only when dependencies permit
([LLVM Passes](https://llvm.org/docs/Passes.html#licm-loop-invariant-code-motion),
[LLVM Alias Analysis](https://llvm.org/docs/AliasAnalysis.html)).
Here the exact world query is an immutable borrow, the body box
boolean pure; explicitly hoist *section resolution* where safe.
That is our source experiment, not an assumption the compiler
cannot optimize, or evidence of physical ARM speed.

## Actual baseline attribution, then isolated candidates

Pinned A original generated controller, actual F256 finite step/jump/
look. Separate P variant adds only count/time boundary instrumentation
around the existing collision and contact-occupancy loops. Seven
actual routes each 10,000 controls on two host affinities:
idle, walk square, wall/jump, mixed movement+look+jump, deliberate
three-axis seam position through actual clear pose then gravity,
actual craft/place dirty world mixed movement, look-only negative.
Profile counts and complete state digest identical across affinities.
CPU/wall span instrumentation **adds clocks and TLS counters** and
cannot establish uninstrumented speed or assign tail cause, but shows
real repeated section work. Boxes≤12 cells normally, continuous
wall check earlier, contact interval cache unchanged.

|route|actual collision boxes|same-section|same-section with >1 actual cell query|raw queries in same|all raw queries|
|---|---:|---:|---:|---:|---:|
|idle|20,000|0|0|0|140,000|
|square|40,168|39,602|11,141|57,610|58,949|
|wall/jump|28,347|27,169|20,049|112,784|119,514|
|mixed|59,548|43,906|41,205|127,516|196,568|
|seam|21,599|0|0|0|63,329|
|edited|59,116|36,753|34,126|132,066|249,604|
|look-only|0|0|0|0|0|

Idle stance is actually across a Y seam: B same-section alone cannot
accelerate it. Observed mixed repeated section resolutions justify B
and seam-heavy routes justify separately testing C. Instrumented
box share of CPU ~42–53% in several motion routes with instrumentation
cost itself; raw counts, not CPU share or theoretical maximum work
reduction, are rationale. No built-in cache change.

- **A** is original scalar loops after exact continuous wall/body
  interval checks.
- **B** adds a default pure `PlayWorld::collision_box` scalar helper
  with same original x,y,z order for all other worlds. Only actual
  `OwnedWorld` overrides. Empty inclusive box false; nonempty outside
  region returns true (original nonlocal cell is Barrier). For inside
  endpoints both in one local 16³ section, derive signed global aligned
  exact section key from actual immutable `LocalFrame` anchor. The
  actual hot owner `view_cells` validates exact committed key; absence
  maps true, not known air. Borrow one current slice only during
  check, no pending/staged or retained pointer. Raw offset
  x + 16*z + 256*y (local &15) exact, iterate same x,y,z order.
  For this **boolean collision predicate only**, only exact raw
  `policy.air` is free; both original known solid and unsupported
  raw0/unknown are solid. Original ray classification untouched.
  Seam uses original pure scalar loop, preserving behavior and order.
- **C** adds bounded seam grouping for the same actual body check;
  if a seam spans ≤2 sections on each axis, partition exact inclusive
  body box into ≤8 disjoint intersections with signed committed
  sections, borrow each reached exact hot section once, test cells.
  Empty/outside same proof, missing section true. The order of pure
  boolean OR across section groups may differ (pure immutable cell
  query), so a hit may take more/fewer reads; no identity of first
  collider is observable in this method. All actual physics/position
  interval/short-circuit hit *boolean*, ray tie order and edit rules
  unchanged. Any larger seam shape falls back to scalar, other worlds
  keep default scalar.

Formal: aligned anchor plus local coordinate's section quotient yields
same Euclidean signed key and low4-bit cell as old actual global
lookup. Inbound min/max imply every covered box cell inbound. Group
intersections are disjoint exact coverage of the original integer
cartesian box. Same raw air equality is exact original collision
classification; all checks use current committed immutable payload,
no mutation can occur while borrowed. A pure boolean OR is independent
of check order. Neither candidate changes owner locks, stamp/revision,
dirty handling, generator, raycast, AABB arithmetic, floating-point
rebase, contact bisection, movement substeps or stock.

## Whole exact actual oracle

Actual A/B/C all exact: **70,000 per-control** pose bits, global f64,
scene/delta/pair generation/horizon and inventory revision, checkpoints
full raw owner cells, NWP2 actual snapshot bytes, logical budgets.
**5,100,040 independent scalar boxes per variant** including all local
coordinates/seams/exterior, empty and large fallback, real edited and
reopened finite owner, committed new signed frame, actual unsupported
raw0 in a distinct real owner near signed ±30M. Separate fixed valid
actual craft/place and no-drop removal, checked pair reopen and
pending canceled/committed teleport. Actual A/B/C full compared
9,618,534 bytes SHA
d128eb2eba16bf0ed318cb7a81d1e6adf8536a745d6939ae19ff7d80c2eac04c;
normalize only process owner identity, assert it belongs to live owner.
No synthetic missing payload insertion/unsafe mutation, true absent
lookup branch fail-closed by same actual exact owner check. Exact
state at full checkpoints and per-control pose/horizon/revision
not a claim every raw cell copied at every timed step. Raw body query
validation direct independent old scalar on actual committed cells;
full physics routes timing separate below.

Reviewer independently generated both B and C and tested all32
actual frame shapes,64 opposite-edge signed worlds,160,324 additional
boxes per variant (40,329 true/119,995 false: 43,879 same,25,282 seam,
8,504 large,82,659 empty/outside) against own direct deterministic
mathematical predicate, including i32 MIN/MAX. Source
`independent.rs` and both exact output logs retained. Source compare
`results/shared-source.sha256` shows original terrain generator,
delta, prepared transaction, pair and finite code byte-identical
across A/B/C. Generator/hash and pair format unchanged.

## Complete normal-path AB/BA timing, including adverse cases

Host virtual x86_64 Xeon 8573C, Rust1.97 LLVM22.1.6 release
`-Copt-level=3 -Ccodegen-units=1`. Separate logical CPUs5,7, same
fixed source and workload. Other agents/cloud contention possible;
no dedicated physical core, temperature, frequency or native mobile
hardware measurements. Each persistent process runs its own identical
fresh setup per workload sample, then 30,000 actual controls (motion
routes) or 200,000 prepared body-box probes; timing starts after
setup and stops before output/digest/drop. Explicit matched warmup
per variant and all six orders, three repetitions per order, each
case and each affinity. **432 balanced triplets /1,296 side rows,
144 summary metrics**. Exact returned operation counts and
pose+state or boolean digest all equal per group. Timing actual
controller call/owner lookup only, not Java, EGL, renderer/presentation,
startup, persistence or app. Independent reviewer recomputed medians,
paired medians, order counts and nearest-rank tails from raw rows.
`summary.csv` takes median time divided by exact operations; P95
with n=18 is maximum sampled batch time/ops, not per-operation
latency percentile. All CPU and wall numbers retained, no sample
discard or favorable single-affinity selection.

**CPU medians** change relative to A, affinity5 / affinity7 (negative
is lower CPU time):

|actual motion route|B|C|
|---|---:|---:|
|idle|+7.57 / +7.99%|−36.48 / −36.06%|
|square|−0.93 / −5.11%|−5.68 / +3.91%|
|wall+jump|−11.35 / −21.88%|−12.92 / −18.56%|
|mixed|−13.28 / −12.04%|−13.76 / −9.79%|
|seam|−4.62 / −1.78%|+3.88 / +0.89%|
|edited|−1.38 / −10.27%|−6.27 / −12.99%|
|look-only|−16.83 / +4.85%|−7.30 / −25.79%|

Actual A→C idle 2.051→1.303µs and 1.858→1.188µs per
control. A→B mixed 3.991→3.461µs and 2.715→2.388µs.
Look-only has **zero** body/lookup queries, so its differences
are a warning of code-layout/environment/timing noise, not
collision improvement. A→B actual motion CPU P95 changes
−43.63..+11.30%, A→C −36.64..+41.69%; actual wall P95
−61.16..+73.27% and −58.22..+66.68%. Actual wall medians
−17.72..+9.07% and −38.10..+0.83%. Median of separate
samples and median paired ratios both present; they can differ.

|direct body query micro-workload|B|C|
|---|---:|---:|
|air same section|−68.68 / −69.21%|−69.38 / −65.96%|
|solid first|+7.17 / +55.41%|+23.61 / +41.63%|
|seam query|+34.99 / +30.91%|+37.11 / +28.90%|
|mixed query|−40.98 / −35.22%|−46.95 / −45.44%|
|outside query|−79.62 / −79.24%|−81.51 / −78.29%|

A→B all-air same-section 579→181ns and 511→157ns per
box, but early-solid (A84→B90ns and 53→83ns) has extra setup
before first success. A→C seam raw 240→329ns and
213→275ns; C seam-query P95 **+143.46/+172.17%**. Raw
outside-query checks are new exact early reject, not typical
actual motion (P observed zero). Raw query CPU P95 ranges
B −74.40..+103.43%, C −70.54..+172.17%; wall P95
B −79.34..+226.22%, C −74.21..+213.96%. These are
deliberate isolated cost controls, not whole-game results.
No root-cause attribution to host timing noise beyond caveat,
and no subtraction of look-only timings.

**Decision:** no performance default. The same-section candidate
saves repeated lookups but early-hit workloads regress; grouped
seams strongly improve actual idle and other useful routes but
multi-axis and raw seam costs regress. Both are exact source
experiments with negative evidence preserved. A future narrower
candidate could prioritize only a proven single X/Z column and
Y seam, or check first raw cell cheaply before more grouping.
It must repeat the actual owner, early-hit, seam, movement and
adverse paths, prove full original state and use fresh genuine
ARM phone timing/power/thermal gates. No promise of percentage
FPS, memory, power, improved gameplay speed or actual device impact.

## Work counts, memory, build and regression checks

The separate count variants use thread-local counters only (no
timing comparison) in the actual immutable committed payload
lookup and raw read. All counts from 10,000 controls per route
and corresponding state digest match the P baseline for A and
the original actual result for B/C. B removes section resolutions,
not raw reads. Examples:
* wall/jump: 119,514→33,899 (−71.6%).
* mixed: 196,568→112,958 (−42.5%).
* edited: 249,604→154,291 (−38.2%).
No measured committed lookup miss on these actual routes;
absent and outside still barriers by construction. Raw count
reductions for C depend on pure short-circuit traversal order.

C idle 140,000→20,000 committed lookups (−85.7%) and
140,000→60,000 raw reads (−57.1%) because the solid Y-plane
is reached earlier. Mixed 196,568→74,273 lookups (−62.2%),
196,568→196,319 raw reads; edited 249,604→80,077 (−67.9%),
249,604→249,186 raw reads. Exact actual state unchanged across
all routes. Count comparison verifies A reads==lookups==P reads;
B unchanged reads and lookups=other_cells+same boxes; C
lookups≤reads. No candidate count is a timing or power claim.

Separate Rust global allocator wrapper instrumented 21 route
samples (3 variants ×7 routes,10,000 controls each), only within
actual timed-equivalent control loop, not setup/digest/teardown.
All allocation/reallocation/free calls, cumulative requested,
net and peak incremental requested heap bytes are **zero** in
all variants. New collision helpers add no retained map or
metadata backing and preserve actual logical owner/slot/pair
budget. No claim about total stack, allocator internals/RSS,
CPU caches or physical memory.

Candidate C inherited pinned actual finite/world/controller/
owner/storage tests, with overflow checks and actual Mesa EGL
surfaceless software renderer: **49/49 passed**, including real
finite craft/placement vertical signed seams, rejected actions
preserve exact state/wire, real renderer paired reopen same
pixels, maximum exact pair/delta reopen and clean transition
serial. Normal timing excludes GL. This is no Android render
or phone measurement.

All three independent diagnostic Rust-ABI DSOs actually cross-linked
to Android arm64-v8a API29 with NDK clang18.0.3 and 16KiB
max-page-size: A/B/C each AArch64 ELF with four PT_LOAD
alignments 0x4000. Sizes 4,640,368/4,640,376/4,641,480
bytes (unstripped, B +8B, C +1,112B, not installed package size);
exact hashes and symbol sizes in `results/arm-A/B/C.txt`.
Body probe, motion probe and relevant collision code present; B/C
4-byte body probe direct tail branch to compiled implementation.
These are isolated diagnostic DSOs, not a production ABI/JNI
library or runtime execution on actual ARM. No device benchmark,
thermal/power, FPS, quality or end-user performance claim.

## Reproduce

```sh
RUSTC=/path/to/locked/rustc NDK_BIN=/path/to/ndk/llvm/bin \
  CPU1=5 CPU2=7 VERIFY_CPU=3 ./run.sh /path/to/fresh-scratch
```

Source recipes pin actual finite production-equivalent generated
inputs and accept no user data. Use unused permitted logical
CPUs and verified Rust1.97, NDK, Mesa EGL/GLES libraries.
Full generated binaries/raw state captures remain scratch only;
retained source, raw summaries, exact counts/state hash and
build/test logs in `results/`. No default or production edits.
Historical partial WIP checkpoint lives in Git history and is
superseded by this complete source/results manifest.
