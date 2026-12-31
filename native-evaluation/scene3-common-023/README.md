# Source-only .23 RO3D + D224 common-module link experiment

**Candidate only, not a request to change current .23 or any released APK.**
The exact current staged .23 candidate is 1,456,488 native bytes, SHA256
`8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1`
with 100 scoped JNI exports and 272 pinned native source leaves. That
canonical build and existing native patch remain untouched. No F256/NWP2
runtime or symbols, no Activity/Worker/telemetry changes, no additional
game engine, network, asset, Minecraft/Java compatibility claim.

## Mechanism and exact source closure

The two independently reviewed existing 3D routes currently each compile
the same original controller/owner/Presenter into separate Rust archives.
This experiment compiles one common existing 3D source superset. It keeps
the previous read-only bridge, default bridge, service extensions, D224
editable bridge and all C/JNI wrappers exact; no old route ABI changes,
no gameplay-owner multiplexing semantics or new active mode. Existing
per-route lifecycle/static states remain as in canonical .23, with the
same original Game/Owner/Presenter implementation compiled **once**. The
test suite deliberately parks other already-existing owners to prove
isolation; no endorsement of concurrent active gameplay UI. Future app
coordination should still enforce one active scene/EGL lease.

The common crate is the exact reviewed additive D224 source, not a new
renderer or controller algorithm. Old read-only `OriginalSession::new`
uses `WindowSession::new` with optional editor `None`; no delta
allocation/stock or mutable escape. Only already reviewed differences:
- exact extracted action-only controller function, ordinary movement/angle
  path unchanged;
- same integer terrain formula factored into a function, optional delta
  overlay stage returns false when editor=None, original generated
  read-only terrain remains;
- optional editor in shared WorldSession, read-only Game action path
  receives no edit action bits;
- exact prior default-present edit-surface validation added to D224,
  read-only route uses earlier unchanged methods;
- old exact service-transfer/service-present extensions and read-only
  bridge retained, old tests/lib roots differ legitimately.

`prepare.py` requires all272 SHA-pinned canonical native leaves through
existing frozen generator pins, verifies 58 exact common generated Rust
leaves from full A (42 from closed B excluding test-only leaves), allowing
only these exact eight known reviewed differences in generated comparisons:
bridge/controller/default-present/lib/original/service/session_scene/verify.
All referenced common modules compiled from one generated tree; scratch
absolute #[path] prefixes rebased only. No production source files edited.
Both original runtime 3D route C/JNI interfaces remain unchanged. New
common generated crate links the unchanged first three old native
archives and exact old100 export map. The prior stage inputs, complete
B-source closure and old archived/candidate/host classes are hash-pinned
in results.

Exact lexical source paths matter in Rust panic-location strings: the
unchanged legacy archive rebuild must enter 2D roots through original
`voxel-opt/native/../../...` path (even under prefix remapping).
An initial harness using direct canonical directory spelling produced
different unchanged legacy archives; the actual **common** Rust archive
was already byte-identical. Correcting lexical entry paths restored all
three legacy archive bytes and full A/B candidate bytes exactly. This is
not a change to the existing build or native code.

## Actual results: code size and correctness

| Actual normal ARM64 API29 DSO | Native bytes | SHA256 |
| --- | ---: | --- |
| canonical .23 separate archives | 1,456,488 | 8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1 |
| common 3D candidate, exact A/B | 1,321,232 | 04112e2e44763dd4e2c29098383122ffb7b2716e5a8d982895e178da5dc3a50a |

**−135,256 B (−9.29%) native code file size**, not process RSS/VRAM.
Actual A used verified exact prior first3 archives; B rebuilt first3
archives from exact copied 272-leaf closed source, each archive byte-
identical canonical A. Actual common Rust archive A/B exact SHA
a89e8d093fcfed8f03ff06b52fec0b06023b479cf6587b7a4b61f976f0e96360.
Full actual linked candidate A/B byte-identical, exact same 74 previous +
26 D224 scoped JNI =100, no additional F256/FiniteScene3D or test symbols (existing old NWP1 finite JNI retained); same six dependent
DSOs, 4 PT_LOAD align 16KiB, nonexec stack, no TEXTREL. No ARM
runtime/device performance measurement.

Actual one combined host candidate DSO (same unchanged old archive
inputs) passed the prior unit gates 36+31, typed/NMOD/creative/typed
slots, original streaming JNI 14,696, old SWD1 editable 1,830 +
second JVM 281 + independent88 and prior combined VXL/slot/readonly
isolation. Old SWD1 phase1 spawns its actual independent child phase2
(281 checks); the separate existing original NWP1 finite-demo actual JNI
both phase1 and phase2 also pass (stock/craft/place/remove/CAS/owner busy
and exact second-JVM reopen, no refill). Full actual old read-only 3D and editable D224 suites in
the **same JVM/common module DSO**: 74,158 checks, 18 exact RGBA8/
quantized D24 frames 345,600 pixels, 9 actual copies, 326 real stair
steps; independent184; 2,709 default-swap checks/6 actual accepted
pbuffer swaps; D224 37,912 checks/24 exact frames460,800 pixels/
20 actual swaps/four abrupt child cuts; 4,034 independent three-profile
checks and 57,600 exact pixels (static cumulative count 41,946 in same
JVM), actual same-JVM parked old SWD1/read-only 3D with new SWD2 edit/
save and exact old CPU/store/pixels/VXL unchanged. Earlier independent
legacy/readonly/old-SWD1 parked isolation also passed in separate JVM.

Fixture nuance: the two already-existing parked-SWD1 isolation fixtures
were originally run in separate JVMs. Forcing them both into one JVM
caused the second fixture's `old SWD1 actual` EGL helper failure on the
candidate **and on the exact completely unmodified canonical baseline**;
the source-only negative harness reproduces it. The host helper caches
a display/config across fixture calls while other helpers terminate the
display. Restored their original separate JVM fixture scope, while
keeping full read-only 3D + D224 + final actual parked-SWD1/D224 isolation
combined in one actual JVM. Both intended fixture gates pass. Not
permission to suppress a native regression; the same preexisting
host-helper-order failure is explicitly recorded.

Extra independent correctness oracle: actual identical deterministic
100,000 controls/look/jump/checked local teleports and32 complete signed
far window stages/commits through old and common read-only routes;
exact direct comparison of every emitted pose/global/view/owner stamp/
all 18 resident cells per move, 3,539,019 u64 scalar values /
28,312,152 B byte-identical SHA256
4c7622f67abbde57a638893dc510dbc1d0b47a600ead589de4789494f672488c.
Large synthetic trace bytes remain scratch only; source and proof retained.
No physical device, screen, battery, power-cut or FPS claim.

## Read-only memory and CPU tradeoff (do not auto-enable)

Actual host layout and **ARM64 target compile-time object symbol layout**
both show read-only OriginalSession 824→1064 B and WindowSession
632→872 B, **+240 B inline** (not two added 240 B objects: WindowSession
is inside OriginalSession). Optional editor=None, no retained delta
allocation. Actual oracle resident payload147456 B, staged0 at finish,
owner peak311416 B and metadata1440 B identical. No process RSS claim;
code mapped size reduction is separate from inline object layout or
allocator/driver/whole-device RAM.

Actual balanced AB/BA host thread CPU/wall replay 104 pairs total,
same fixed old/generated common binaries, first10 pairs/workload on
CPU5/8 then16 pairs/workload on CPU1/3. Hot workload 60,000 actual
controls using same existing Game; cold workload12 actual 18-section
signed far window stage/commit transitions (bootstrap outside timing).
Same exact digest/scene/owner logical caps. Paired median B/A CPU and
nearest-rank paired P90 ratios:

| CPU | Hot median | Hot P90 | Cold median | Cold P90 |
| ---: | ---: | ---: | ---: | ---: |
| 5 | 1.0165 | 1.1451 | 0.9490 | 1.0889 |
| 8 | 0.9948 | 1.2992 | 1.0537 | 1.9998 |
| 1 | 0.9731 | 1.1562 | 1.0199 | 1.5268 |
| 3 | 0.9449 | 1.2492 | 1.0933 | 2.3481 |

Raw and summary CSVs retained. These are pairs of complete bounded
host CPU workload times, **not** actual per-frame P99/driver/mobile
latency. Concurrent cloud workload varies substantially even with
thread CPU timing/affinity; first vs repeat absolute CPU changes greatly.
Hot medians generally near flat/slightly better, cold medians mixed
(with three slower), tails inconclusive/sometimes worse. No robust
read-only runtime acceleration/no-regression claim. User prioritizes
sustained performance and memory, so keep this **source-only candidate;
do not automatically replace canonical .23** on a DSO code-size metric.
Before production adoption, repeat under suitably isolated controls and
physical ARM phone at equivalent scene/quality/thermal conditions. If
cold regression persists, retain separate canonical archives or measure
a narrower optional-editor layout/admission change, not speculative
quality or semantics compromises.

## Reproducibility

Pass exact immutable staged .23 source tree as first arg, scratch output
as second. All scripts verify exact pins before work:
- `build-arm.sh`: given RUSTC + NDK_LLVM, both A/full and B/closed shared
  candidates, B legacy archives rebuilt and byte-checked, exact link
  equality and export/ABI gate. B copy is scratch; original stage untouched.
- `build-host.sh`: given RUSTC + JAVAC, exact shared host candidate against
  pinned unchanged old artifacts and actual old/new test class fixtures,
  full existing regressions; restored originally separate prior EGL
  fixture scope, full read-only/D224 in one JVM.
- `run-readonly-bench.sh`: actual old/common read-only CPU bounded replay;
  additional exact same binaries repeat with
  `BENCH_CPUS=1,3 BENCH_PAIRS=16 python3 bench-readonly.py OLD COMMON OUT`.
- `run-exact.sh`: direct streamed byte oracle, deliberately **untimed**
  separate test instrumentation (no memory/perf comparison).
- `run-arm-layout.sh`: actual ARM object compile-time symbol size, not
  ARM execution; `reproduce-baseline-order.sh`: negative canonical
  fixture-order reproduction (actual expected failure).
No generated APK/DSO/raw trace/data in repo; parent may stage source-only
proof and raw timing CSVs. Actual application integration would require
separately reviewed narrow build/core closure patch, candidate gate and
matched physical testing. None performed here.
