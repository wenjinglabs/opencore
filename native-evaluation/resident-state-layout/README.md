# Resident state allocation: immutable builtin registry table

**Source-only memory candidate. Do not enable automatically or claim an APK
change.** Exact prior current original Rust 3D owner/window/controller,
editable and finite authority, renderer, storage formats, JNI contract and
conservative budgets remain unchanged. No extra engine, mod execution,
Minecraft import, network, player world, or phone measurements.

## Actual baseline: where the resident bytes are

Requested Rust allocation profile using actual prior 3D owner, not
a simulated array-size calculation. Fixed original scene radius1, two
vertical sections =18 actual signed sections. Old+incoming are held
through validation and atomic publication; abort drops only admitted
staged state. Warm current scene and commit/reentry retain precisely
the same old/current cells and stamps. That simultaneous old/new
retention is necessary, not safely removable duplicate scratch.

The original real read-only, typed editable and finite original windows
each retain 149,376 requested heap bytes beyond the prebuilt registry/
Pack: 147,456 actual hot payload, 1,440 owner/plan metadata, 480 other
ledger backing. Original cold open peak 150,548, warm500 steps made
zero new heap requests, adjacent staged abort after three incoming retained
174,216 pre-abort, adjacent six staged sections retained198,804 precommit,
far full transition old+new retained297,636 precommit; all return149,376 after commit/abort
and zero at owner drop. The profile records actual phase-level requests,
live/peak, owner logical resident/staged/meta and separately reserved
payload/slot/job budgets. These requested bytes exclude stack scratch,
caller fixture/registry/Pack where measured outside baseline, GL/OS
file cache/allocator physical overhead/RSS.

Sixteen independently selected deterministic original signed seed windows
(288 exact resident arrays): **zero uniform**, 144 sparse-nonuniform
(at least15/16 same raw value, not assumed air) and144 dense, 38
excess exact equal whole arrays within their own window (0..4 per
window). Prior isolated uniform storage would save no cell arrays in this
actual authored terrain profile. Shared COW for exact identical arrays
could save backing in a later independently reviewed experiment, but
requires whole owner edit/cancel/generation/cache lifetime redesign and hot
lookup costs; not introduced here. Explicit synthetic direct BudgetedOwner
18/72/392-section uniform, sparse, dense, mixed shapes are also measured
as bounds/controls; these large shapes and distributions are not claims
about actual mobile gameplay or an imported natural world.

The meaningful narrow duplication here is **state registry**: each exact v2
Registry owns repeated heap Vec<String> for immutable same115 builtin
canonical state names/properties, plus its separate actual user/pack
extensions. RO/D224/F256 actual routes initialize their exact own immutable
registry instances when used; Pack also owns its actual v2 registry.
Generator identity validates canonical actual registry and constructs
temporary canonical reference registries on editable/finite opening.
Profile measures actual constituent constructors, including two concurrent
identical Registry objects and actual sample Pack; not a claim all route
caches are necessarily initialized or all process RSS measured.

## Candidate and exact invariants

A is pinned prior source. B changes only one registry source semantics
leaf. Mechanically regenerate the exact115 builtin ASCII strings from
the frozen **decode_builtin(raw).canonical()** implementation, not a
manually reconstructed mapping. `emit-builtins.rs` rebuilds the exact
table as literal-identical checked source (SHA256 in result). Independently
hashlib reconstructs the full domain-separated length-delimited builtin
registry mapping fingerprint to known exact
`e9922a8e06931b7e276fd3fe055e050b01e07068735365e539900f1a97205cf6`.
Strings hold6,133 logical text bytes; a 64-bit 115×&str table represents
another1,840 logical pointer/length bytes before linker/relocation
packing/merging. Actual linked binary section/file sizes measured
separately. No claims these static bytes cost nothing in physical
resident mappings.

B retains the fixed builtin array as immutable static strings and
removes only the per-instance Vec<String> holding copies of those
115 strings. `Registry::canonical` still returns a borrowed `&str`
with identical text and checked ID; immutable static values may now
share addresses (no pointer identity contract). Existing public
`Builtin::canonical()` behavior unchanged. Extension Vec, allocation,
canonical ASCII/properties validation, sorting/duplicate/namespace checks,
ID assignment/reserved holes, `Registry::parse_line/from_raw`, all known
material/unknown classifications, exact version and layout of codecs
remain identical. The full original length-delimited SHA fingerprint
actually recomputes using same literal builtin bytes and sorted extension
bytes every Registry construction. No cached/dropped hash or extension
validation; raw IDs are still bound to exact registry. Existing Registry
allocations for extensions remain (not allocation-free generic registry).
Previously unnecessary builtin heap allocation is eliminated, so failure
under allocator exhaustion may differ; no altered logical inputs/errors.
No changes to actual hot cells or stamps, gameplay/edit, original Pack,
save/CRC/CAS, full renderer/GL, IO or visibility; owner budget explicitly
excludes immutable registry heap both before and after.

Exact source closure: generated private copy of byte-pinned original
codec/CRC/v1/v2/sha; same source entry rebinding in both arms. 101 core
files: 97 literal identical,3 generated source path-only bindings, sole
intended registry.rs change. Table leaf present in both, only B used.
Both actual owner and Pack registry modules use same exact table source.
The prior RO22 archive's committed host-only map fix after original
manifest is explicitly pinned; no skipped source mismatch. All prior
generators checked with exact reviewed source manifests. No production
source files modified.

## Measured requested allocations (not total process/RSS)

Actual original same source baseline A raw and relocated exact A byte
identical. Matched A/B profiles 361 actual phase rows, every logical
owner/metadata/payload budget/current/peak, stage/abort/commit status,
exact content distribution/digest match. All candidate incremental
requested-live peaks never higher in these cases. All owner backing
at actual open/warm/stage/atomic commit remains exact. Requested heap
counter counts successful allocate/reallocate sizes and net requested
live; excludes allocator rounding/actual physical realloc transients,
unmeasured native/OS/GL memory, stack, prebuilt state and file mappings.

| Actual constructor | Retained requested heap A → B | Request count A → B | Total requested A → B |
|---|---:|---:|---:|
| Builtin-only Registry | 12,925 → 0 | 233 → 0 | 17,258 → 0 |
| Original exact Registry | 13,342 → 417 (-96.9%) | 247 → 14 | 18,209 → 951 |
| Sample authored Pack | 13,970 → 1,045 (-92.5%) | 318 → 85 | 27,533 → 10,275 |

Two concurrently retained exact Registry objects 26,684→834 requested
heap, the actual held original Registry + sample Pack together
27,312→1,462 (each saves12,925; not a process RSS claim).
Actual Registry inline Rust object80→56 bytes on x86_64 host, separate
from heap measurements and static table representation.

Actual editable cold open with prebuilt registry, production-like original
owner and editable Delta, 571→105 allocation/reallocation requests and
244,224→209,708 cumulative requested bytes (two previously repeated builtin
constructors eliminated). Actual finite cold open574→108, cumulative
244,418→209,902. Their measured incremental peak beyond prebuilt
registry/Pack stays150,548 because actual owner dominates. Read-only
with prebuilt registry remains77 requests,207,806 cumulative and identical
peak. All fixed18 hot owner windows retain exactly149,376 requested heap
beyond prebuilt state; no "62% whole game memory" or payload claim.
The source-only savings are deterministic per retained registry object,
not per section. The normal binary static data tradeoff is reported below.

## Separate uninstrumented timing (no allocation counter)

Actual optimized release-like same rustc flags, separate plain binaries
with **no global allocator override**. 1,152 operation rows,192 balanced
AB/BA groups,24 complete summary records,12 distinct workloads on each
CPU1/8, 8 balanced groups ×3 observations per arm. Thread-clock CPU and
monotonic wall; per-group median ratio B/A, nearest-rank P90 (with8
groups essentially max), per-operation P95 separate. Registry-new modes
include actual complete construction, fingerprint read and destruction;
pure canonical lookup checks real string byte/length, roundtrip includes
actual parser; open measures actual newly created original owner with
prebuilt immutable state and exact checks outside timer; transition
includes actual begin/stage/all commit or cancel after3 stages, from
fresh same owner; no renderer/physics path optimization. Work/digest
exact across all pairs. Warm host cloud, other work concurrent, no ARM
CPU timing, phone FPS/energy/temperature or physical memory inference.

| Workload | CPU median ratio CPU1 / CPU8 | grouped CPU P90 CPU1 / CPU8 |
|---|---:|---:|
| Builtin Registry new | .726 / .601 | .906 / .863 |
| Original Registry new | .789 / .695 | .946 / .995 |
| 256 extensions Registry new | .918 / .821 | 1.182 / 1.017 |
| Sample Pack new | .810 / .715 | 1.096 / 3.637 |
| Builtin canonical lookup | 1.044 / .950 | 2.220 / 1.095 |
| Builtin canonical+parse roundtrip | .995 / 1.000 | 1.110 / 1.929 |
| Actual readonly cold open (prebuilt registry) | .917 / .961 | 1.312 / 1.225 |
| Actual editable cold open | .975 / .964 | 1.258 / 1.140 |
| Actual finite cold open | .962 / .988 | 1.447 / 1.087 |
| Actual readonly adjacent commit | 1.049 / 1.090 | 1.344 / 1.266 |
| Actual editable adjacent commit | 1.056 / .970 | 1.282 / 1.187 |
| Actual editable staged abort | 1.075 / 1.029 | 1.374 / 1.295 |

Builtin-only and actual original registry constructors 16/16 paired CPU
wins across affinities each, but whole owner medians only small or mixed.
20/24 grouped CPU P90 and21/24 wall P90 >1. No robust nonregression
on complete current runtime or cache/canonical controls. Retain as
optional source-only experiment; reject automatic rollout just from
requested heap or constructor speed.

## Reproduction and final gates

`RUSTC` = locked verified Rust1.97; `./run-core.sh /new/scratch/core`
regenerates A/B, mechanically verifies exact source table, profile, plain
and test binaries. `measure.py CPU 8 3 /scratch/core/plain-A /scratch/core/plain-B raw.csv`;
`summarize.py cpu1.csv cpu8.csv` and `validate-profile.py profile-A.csv profile-B.csv`
recompute raw results. No generated binaries or user world data checked in.
Use verified NDK r27c API29, JDK21 and JNI header for
`run-host.sh /new/host-output readonly B` (or editable/finite) and
`build-arm.sh /new/arm-output A` then B, same exact prior JNI flags.
The ARM combined proof consists only of existing scoped RO22+D22426+F25626
exports; not full production old126 library. Actual ARM link only, not
Android/phone execution. Actual JDK Mesa host pbuffer exact geometry and
saved-world behavior tests are not a physical screen or power measurement.

## Exact completed correctness and linked-size evidence

Both actual A/B full Rust core 79/79 each, including unchanged complete
actual owner/world/cell/pixel, signed seam ray/edit, stock crafting,
paired save, staged/commit/abort, actual child-process crash cuts, exact
old/candidate and partial stamped ACK gates. Added test
**655,360 exhaustive raw-u16 owner and Pack registry lookups in each arm**
across 0/1/8/64/4096 extension declarations, all accepted exact canonical
roundtrips, direct baseline-generated 115 builtin texts, independent
sorted fingerprint construction, malformed ASCII/invalid UTF-8 decoding
boundary, permutation/alias, duplicate/unknown/foreign/version property
refusal. Registry API accepts Rust &str, no invalid UTF-8 str fabricated.
Source static text independently mechanically re-emitted literal equal
and exact Python hashlib builtin-only fingerprint.

Existing actual JDK21 -Xcheck:jni B:
- RO22 74,158 checks,18 exact RGBA8+D24 frames/345,600 pixels,
 9 actual copies and326 ascending physical stair steps within actual
 original host scene; independent184 checks and2,709 default surface
 checks/6 accepted actual explicit pbuffer swaps/115,200 exact color
 pixels. These are software Mesa host pbuffer calls, no display claim.
- D22426 37,912 checks,24 exact RGBA8+D24 frames/460,800 pixels,
 20 accepted actual explicit pbuffer swaps and4 actual child cuts;
 independent4,034 checks/57,600 pixels and exact same signed edit+durable
 bytes/tiny-budget refusal.
- F25626 1,941 actual checks,12 exact RGBA8+D24 frames/230,400 pixels,
 12 accepted pbuffer swaps,4 actual crafts/3 placements/1 no-drop and
 actual signed seam/full paired store reopen/failure gates.
 Independent1,126 checks/9 exact same all-profile RGBA+D24 frame pairs
 and accepted swaps; identical all3 final pair saves/color/depth and tiny
 far-shift unchanged refusal.

Normal freshly cross-linked scoped combined RO22+D22426+F25626 library
A/B have exact identical74 JNI dynamic symbol names, six exact dependencies,
ELF64 AArch64 4×16KiB aligned LOAD headers, nonexecuting GNU stack and no
TEXTREL; source closures RO87/D22487/F256107 files each (3 path rebinding
only, sole registry semantics leaf). No production old126 build or install,
actual scoped ARM API29 link only. Actual same-build stripped file and
sections:

| Linked bytes | A | B | Difference |
|---|---:|---:|---:|
| File | 1,221,152 | 1,242,320 | **+21,168 (+1.73%)** |
| .text | 926,552 | 918,468 | -8,084 |
| .rodata | 77,664 | 94,648 | +16,984 |
| .data.rel.ro | 24,896 | 30,152 | +5,256 |
| .rela.dyn | 27,144 | 35,064 | +7,920 |
| .data | 11,576 | 11,480 | -96 |
| .bss | 2,288 | 2,288 | 0 |

This is a real static data and relocation cost (separate registry crate
modules; linker does not merge away all duplicated strings/pointer
tables). Not physical resident mapping or total memory arithmetic:
heap requests saved and file/section sizes are not directly additive
PSS/RSS metrics. The actual static pointer-table candidate increases
linked footprint despite reducing constructor formatting code and owned
heap. Exact artifact/source/ABI/section evidence in results/arm.txt;
`verify-arm.py` recomputes all normal A/B source and artifact checks.

**Decision**: reject automatic/default rollout because whole-operation
CPU/wall tails remain mixed and linked file grows, despite meaningful
deterministic per-registry heap reduction and strong isolated constructor
medians. Keep the exact reviewed source and all raw evidence; potential
separate compact immutable ASCII text + u16 offset representation could
remove pointer-relocation overhead, but is not implemented by this study.
No production, APK, file format, owner/path, stock or renderer change.

