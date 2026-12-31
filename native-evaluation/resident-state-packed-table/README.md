# Packed immutable builtin ASCII table: isolated final layout comparison

**Source-only negative default candidate.** No production/Android APK,
owner/world/renderer/state identity/save schema, gameplay or mod changes.
Prior `resident-state-layout` actual A(original per-instance Vec<String>)
and B(immutable static slice table) source-only study found deterministic
12,925 requested heap bytes saved per registry but +21,168 combined scoped
ARM linked file bytes and mixed whole operation tails; no auto enable.
This separate C tests whether one packed immutable ASCII text with checked
u16 offsets removes the per-pointer relocation cost while preserving every
canonical byte and the same bounded runtime semantics. Not block payload
compression; no new fallback or dual runtime active.

## Exact pins and representation

`prepare.py` pins the whole final previous source/evidence manifest
b8b300263b82ffa0a341849620968a0a0edfc5f17b5425cce49d0b2b8a295aa2.
Generate prior exact original or B source into isolated scratch; C only
changes its sole registry semantics leaf. B/C matched core103 files,
99 literal equal,3 generated absolute bindings only,1 changed registry
file (C SHA43cb559b836ce1ca14c25d16a8f2682d4db4ead6458aec9c32afccdbcfc09dc5).
The packed leaves are copied identically into prepared A/B/C source
trees (only C uses them). Actual A/B prior binaries reused exact hashed,
as they did not reference these additional unused table source leaves.

`generate-packed.py` transforms the exact previous dynamically generated
115 source canonical strings (pinned prior table SHA16c5…) into:
- `packed-text.txt` exactly6,133 ASCII bytes, no added separators,
  SHA9691bdd3f69a45f5e9a69a5c36bf7ddd1ef15a789f57bd181d79156a2b2f7734.
- `packed-offsets.rs` 116 strictly increasing u16 offsets, first0,
  last6133, plus bounded safe lookup/compile-time checks,
  SHA2463554ed63bec1965dd9ae7b7244b599a72a24de1c101c490539c9f591298aa.
Each source canonical byte slice, length and order individually checked;
independent Python stdlib hashlib exact same length-delimited ordered
builtin-only registry fingerprint
e9922a8e06931b7e276fd3fe055e050b01e07068735365e539900f1a97205cf6.
Fresh actual regenerated packed leaves literal identical. Const checks
verify text length, strict offset ordering, first/end, every byte ASCII
(therefore exact UTF-8 boundary). Actual `builtin_canonical` explicitly
requires raw<115, gets two bounded offsets and uses safe checked
`str::get(start..end)`, no unsafe/unchecked slice/from_utf8. Valid
constant proof ensures Some for every admitted builtin; outside returns
None. B pointer table 115×16 logical reference bytes replaced by
116×2=232 logical u16 offset bytes on 64-bit, but actual linked rodata/
relocations and physical mappings are distinct (measured below).

All registry semantics preserved: exact same borrowed `&str` canonical
contents, original `Builtin::canonical` still unchanged, full same
domain-separated SHA ordered IDs + length + canonical bytes actually
recomputed on every constructor, version, extension Vec/parser/property
order/valid IDs/duplicate/hole/malformed/unknown and fingerprint policy
unchanged. No parser/check skipping, raw identity reinterpretation,
mutation or unsafe global state. Only immutable source-defined builtins
lose the array of pointer-length references. Actual extensions remain
owned and allocated. Prior B removed unnecessary heap builtin Vec and
allocation-dependent failure only for those copies; C same as B. No
process-wide pointer identity guarantee for returned immutable strings.

## Matched actual requested heap/owner profile

Re-executed exact prior A and B counted binaries; both **literal raw
361 rows equal prior actual retained profiles**. Fresh C compiled same
Rust release-like flags and counted actual profile; all361 C rows
**byte-identical to B**, including every requested-memory count, actual
logical payload/meta/budget/reservation, old/staged/commit/abort/drop,
content distribution and digest. All profiles end exact zero over entry
baseline after dropping their scope. No actual memory changes compared
with B, only static linked representation. See exact
`profile-{A,B,C}.csv`, `profile-proof.txt` and prior full study for
real 18-section original/read-only/editable/finite and labelled synthetic
18/72/392 uniform/sparse/dense/mixed owner cases.

| Actual constructor | A retained request bytes | B / C |
|---|---:|---:|
| Builtin-only Registry | 12,925 | 0 |
| Actual original Registry | 13,342 | 417 |
| Actual sample Pack | 13,970 | 1,045 |

A→B/C each immutable registry saves12,925 requested heap bytes,
233 allocation/reallocation requests,17,258 cumulative requested bytes;
C equally removes the old builtin heap but NOT more than B.
Original owner beyond prebuilt registry/Pack remains149,376 actual
requested live, identical payload, metadata and old+incoming stage
budgets. No whole-process/whole-engine RAM or RSS/PSS claim. Counter
tracks successful requested allocate/reallocate sizes and net requested
peak, not allocator overhead/rounding/physical realloc, stack, driver,
filesystem mappings or physical memory; constructor allocation profile
and linked file bytes must not be added as PSS arithmetic.

## Fresh balanced A/B/C timing (not prior timing reused)

Actual same prior A/B executables have exact recorded SHA and were
re-executed (not copied timing); C freshly compiled same compiler/flags
with **no global allocator override** just like A/B. 2,592 actual operation
rows, 288 balanced permutation groups,72 summary records (each pair A/B,
A/C, B/C across12 cases ×2 CPUs), all six possible ABC permutations
twice per case on CPU1 and CPU8,3 observations per arm/group. Independent
pair aggregation validates exact work and digest across every arm/group.
Thread CPU and elapsed wall; per-group median ratio candidate/base,
grouped nearest-rank P90 and per-op P95 retained raw. Registry constructors
include creation/identity read/destruction; actual cold owner opens and
stage/commit/cancel use prebuilt registry, same original actual state and
stock/world changes; no graphics timing or ARM runtime/phone. Shared
cloud variability, no forced physical core/isolation/thermal guarantee.

| Actual workload | B/A CPU median CPU1 / CPU8 | C/A CPU median CPU1 / CPU8 | C/B CPU median CPU1 / CPU8 | C/B grouped CPU P90 CPU1 / CPU8 |
|---|---:|---:|---:|---:|
| Builtin Registry new | .540 / .699 | .635 / .688 | 1.073 / .941 | 1.469 / 1.044 |
| Actual original Registry new | .756 / .696 | .845 / .621 | 1.008 / 1.028 | 1.317 / 1.115 |
| Extension256 Registry new | .869 / .922 | .929 / .937 | .989 / 1.072 | 1.211 / 1.225 |
| Actual Pack new | .703 / .669 | .771 / .736 | 1.145 / 1.034 | 1.614 / 1.358 |
| Pure builtin canonical lookup | .916 / 1.005 | **1.450 / 1.347** | **1.666 / 1.344** | **3.084 / 1.549** |
| Canonical lookup + parse | .995 / .993 | .971 / 1.004 | 1.029 / 1.035 | 1.311 / 1.111 |
| Actual readonly open | 1.047 / 1.045 | .921 / .969 | .983 / .955 | 1.174 / 1.164 |
| Actual editable open | 1.001 / 1.022 | 1.072 / .961 | 1.105 / .928 | 1.462 / 1.150 |
| Actual finite open | .895 / 1.014 | .995 / .919 | 1.058 / 1.027 | 1.239 / 1.178 |
| Actual readonly commit | 1.136 / 1.035 | 1.077 / 1.028 | .766 / .982 | 1.485 / 1.268 |
| Actual editable commit | .954 / .945 | .864 / .902 | .725 / .961 | 1.339 / 1.124 |
| Actual editable abort | .994 / 1.111 | .913 / 1.113 | .898 / 1.060 | 1.456 / 1.382 |

C vs original A still reduces pure constructor cost, but C compared to
B regresses pure canonical access with checked text indexing. Absolute
same benchmark median per-access on CPU1 B2.95 ns→C4.66 ns, CPU8
B2.29 ns→C3.20 ns (+1.72/.90 ns); this tiny local stage is NOT a frame
or game FPS assertion. Whole actual owner route medians mixed. **24/24
CPU and24/24 wall grouped P90 ratios >1 vs B;20/24 CPU and20/24 wall
ratios >1 vs A. In this fresh balanced run B/A also had18/24 CPU
and19/24 wall grouped P90 >1.** No whole-operation tail nonregression. Retain as
separate negative/default-rejected study. No further variation in this
family justified just by linked size reduction; investigate a distinct
measured bottleneck instead.

## Reproduce

With locked verified Rust1.97 toolchain set `RUSTC`, run
`./run-core.sh /fresh/scratch/core` to independently regenerate exact
tables, compile fresh A/B/C, run profiles/full core tests and verify
logical/heap parity. Actual initial comparative study reuses exact
recorded prior A/B binaries (hashes in results/reused-AB-artifacts.txt),
re-runs them on same fresh cloud and compiles C same flags. For plain
timing `measure.py CPU 12 3 /scratch/core/plain-A /scratch/core/plain-B /scratch/core/plain-C new.csv`,
`summarize.py cpu1.csv cpu8.csv`. Actual native host gate uses
previous exact same script flags with current pinned prepare wrapper,
`run-host.sh /fresh/host-output readonly C` (editable or finite).
Normal ARM64 API29 NDK r27c scoped RO22+D22426+F25626 combined74
`build-arm.sh /fresh/arm-root C` and same A/B if rebuilding controls.
Current actual same-tool A/B normal artifacts reused exact previous
hashes, C freshly cross-linked; `verify-arm.py /prior/arm/A /prior/arm/B /fresh/arm-root/C`
checks exact actual archive source closure, ABI/section/linked file bytes.
No full production old126 APK or Android execution.

## Completed actual correctness and linked section/footprint proof

All three actual core gates re-run **79/79 each** (A/B exact prior hashed
test executables, C freshly compiled same flags). In each arm the actual
655,360 exhaustive owner+Pack all-u16 registry lookups over 0/1/8/64/4096
extensions, exact dynamically generated builtin texts/parse roundtrips/
ordered fingerprints, malformed ASCII/UTF-8 input boundary/duplicate/
unknown/foreign state guards passed. All inherited exact actual owner/
signed-Y ray/stock/save/reopen/partial ACK/abrupt child process cut and
actual Mesa pixel tests also passed unchanged.

Fresh actual packed C JDK21 -Xcheck:jni same existing harness:
- RO22 74,158 checks/18 exact RGBA8+D24 frames345,600 pixels/9 actual
  copies and326 original stair steps, independent184, default pbuffer
  2,709 checks/6 accepted actual explicit swaps/115,200 color pixels.
- D22426 37,912/24 exact RGBA+D24 frames460,800 pixels/20 accepted
  actual pbuffer swaps/four child-process cuts, independent4,034/
  57,600 pixel positions, same signed edits and durable bytes and
  tiny-budget unchanged refusal.
- F25626 1,941 checks/12 exact RGBA+D24 frames230,400 pixels/12 accepted
  actual pbuffer swaps, four named crafts/three placements/one no-drop,
  signed seam/full paired save reopen/failure. Independent1,126/9 exact
  all-profile frame pairs and accepted swaps; same all three pair saves
  and final color/depth; tiny far-shift unchanged refusal.

All software Mesa host pbuffer operations, no physical display or mobile
runtime claim. Prior A/B complete core and candidate B equivalent actual
JDK proof also pinned from previous source study; C freshly re-ran current
full actual gates. No full production old126 build or APK change.

Normal scoped combined74 ARM64 API29 NDK r27c C freshly cross-linked
same compiler flags/route aliases as exact pinned previous normal A/B
artifacts. Actual exact same26+26+22 scoped JNI symbol names and six deps,
ELF64 AArch64, four PT_LOAD aligned16KiB, nonexecutable GNU stack, no
TEXTREL. B/C common generated RO87/D22487/F256107 leaves: only three
generated path bindings and sole existing registry semantic leaf changed,
plus the two new packed static source leaves. Original prior A/B proof
already verified. Actual normal artifact SHA/section/source closure in
results/arm.txt, exact comparison via verify-arm.py.

| Linked bytes | A original | B static slices | C packed checked offsets | C vs B |
|---|---:|---:|---:|---:|
| File | 1,221,152 | 1,242,320 | 1,232,784 | -9,536 |
| .text | 926,552 | 918,468 | 921,540 | +3,072 |
| .rodata | 77,664 | 94,648 | 95,536 | +888 |
| .data.rel.ro | 24,896 | 30,152 | 24,728 | -5,424 |
| .rela.dyn | 27,144 | 35,064 | 26,880 | -8,184 |
| .data | 11,576 | 11,480 | 11,480 | 0 |
| .bss | 2,288 | 2,288 | 2,288 | 0 |

C does eliminate measured pointer/relocation growth relative to B
(.data.rel.ro and .rela.dyn both slightly below A). Yet C file still
+11,632 bytes vs A (+0.95%), static string bytes/offsets remain in code
mapping, and checked canonical access CPU is consistently worse in the
isolated operation. These are linked file/section bytes, not physical
memory mapped into process or PSS, cannot add/subtract heap request
savings to claim observed device RAM. No physical ARM runtime timing.

**Final decision:** both static variants remain isolated source-only
evidence, keep current original default. C successfully reduces B's
relocation/file overhead and preserves B's deterministic heap benefit, but
canonical lookup regression plus mixed actual route latencies/tails and
remaining linked footprint mean no automatic rollout. Stop this state
layout variant family; no third follow-up or runtime selection added.
All exact source, actual raw/profile/ABI and test results retained, no
generated binaries or production changes.

