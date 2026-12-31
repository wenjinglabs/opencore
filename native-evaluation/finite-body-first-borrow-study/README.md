# F256 collision E: borrow first exact committed section once

Final narrow isolated source-only follow-up on frozen A/B/C
and D studies. D actual idle lower but direct first-hit/seam
and broad-route tails regress, and its initial scalar lookup
followed by borrow duplicated section resolution. E asks whether
**reusing the first immutable committed slice after exact direct
first-cell check** avoids this overhead. No production edits or
default, no new engine, no state cache, no terrain, save/schema,
owner/channel/revision, ray/material behavior changes. Same
original finite F256 Rust controller, not Minecraft Java or
whole JNI/Android renderer.

Empty box returns false before reads. Dispatch based only on
signed inclusive box extents: any horizontal seam or >2 Y
sections calls original entire scalar ordered loop immediately
(no additional world lookup/raw work); eligible same X/Z and
one/two adjacent Y sections checks local bounds, nonempty
outside Barrier. Signed valid anchor and low4 index are same
original exact Euclidean mapping. Resolve actual first committed
slice once, no staged or cached pointer; absent means Barrier,
raw not equal policy.air (incl unsupported/raw0) means solid.
First raw solid returns immediately, known-air single-cell false.
Reuse first slice for rest of row, remainder of first x's
y rows, remaining x's rows. Original x/y/z order within
slab, no repeated first raw read, range low4 ≤15 means +1
safe and empty range works. Adjacent Y slab borrowed only
if no hit in first; disjoint exact coverage, reorders pure
boolean OR across two Y groups only, ray unchanged. Borrowed
immutable current data, no mutation can occur while read.

Official LLVM [LICM](https://llvm.org/docs/Passes.html#licm-loop-invariant-code-motion)
principle motivates hoisting invariant lookup; this is our
explicit immutable owner experiment, not proof other compiler/
hardware cannot optimize or physical ARM claim. All prior
actual source and result hashes pinned from complete studies.
Actual original A reused in current fresh A/E matched timing;
fresh reproduction compiles both. No cross-batch direct
percentage vs old B/C/D. Complete results below.

## Exact actual truth and section work

Fresh E full actual finite state/pose/horizon/inventory and raw/
NWP2 checkpoint oracle PASS **70,000 per-control states +
5,100,040 independent scalar boxes** all small local seams,
empty/outside/unsupported raw0, far signed, edited/reopened/
moved. Complete 9,618,534B state byte cmp original A and
prior B/C/D, SHA
d128eb2eba16bf0ed318cb7a81d1e6adf8536a745d6939ae19ff7d80c2eac04c.
Fresh portable independent reviewer-authored prior oracle
all32 shapes,64 actual opposite-edge signed worlds,
160,324 boxes (40,329 true/119,995 false) exact output.
Generator/original/pair/delta/prepared/finite SHA byte-equal,
no world-format or game behavior change.

Count-only thread-local separate generated variants:
10,000 actual controls/route, all exact state digests.

|route|A committed lookups=raw reads|E committed lookups|E raw reads|
|---|---:|---:|---:|
|idle|140,000|20,000|60,000|
|square|58,949|40,389|58,941|
|wall+jump|119,514|29,365|119,038|
|mixed|196,568|74,865|196,319|
|seam|63,329|63,329|63,329|
|edited|249,604|80,077|249,186|
|look-only|0|0|0|

E idle−85.7% resolves, raw−57.1%; mixed−61.9% resolves,
edited−67.9%, wall/jump−75.4%. Raw reads all exact D on
this fixture; first-slice reuse eliminates second resolve
from D and preserves original horizontal seam's scalar
read count. No observed lookup misses; original missing/
unsupported/outside semantic barrier retained. Work counts
are not CPU speed. A pinned old exact count/alloc/build/
state reference, new paired actual A/E timing below.

## Complete paired actual A/E data and negative decision

Same virtual x86_64 Xeon8573C, Rust1.97/LLVM22.1.6 opt3
codegen-units1; separate logical CPUs5 and7, persistent A
and E processes, fresh setup outside timing, warmup1000
per case/arm, then18 matched pairs per case/affinity,
nine AE/nine EA. **432 balanced pairs /864 side rows /48
summary metrics**. 30,000 actual finite motion controls or
200,000 prepared direct body-box probes per side. Exact
returned count and whole end-state/boolean digest equal
within all pairs; CPU thread clock and wall monotonic.
Raw timing, paired medians/separate medians, P95 (n18
nearest-rank = max of sampled batch-per-op, not per-control
latency) retained. Shared virtual system/code-layout and
frequency noise; no device/thermal/power/renderer claim.

|actual route|E CPU median change vs A, affinity5 /7|
|---|---:|
|idle|−43.52 / −34.61%|
|square|−3.98 / −14.54%|
|wall+jump|−15.52 / −23.05%|
|mixed|−12.33 / −12.16%|
|seam|+17.26 / −1.11%|
|edited|−13.32 / −16.72%|
|look-only|−6.66 / +8.15%|

Idle A→E1.514→0.855µs /0.544→0.356µs per control.
Mixed 2.473→2.168µs /1.411→1.239µs. However CPU5
idle max **+110.67%**, square max+113.60%, wall max+85.66%,
seam max+16.08%; CPU7 square max+31.84%, look-only
max+32.40%. Actual motion CPU median −43.52..+17.26%,
max −60.25..+113.60%; wall median −43.81..+17.26%,
wall max −60.25..+114.51%. Zero body work in look-only
so its measured variation cannot be attributed to collision.
Horizontal seam reads exact A but current CPU5 median regresses;
dispatch/layout/noise possible but no asserted cause.

|direct raw box workload|E CPU median change vs A, affinity5 /7|
|---|---:|
|same all air|−69.39 / −71.11%|
|solid first|+33.13 / +15.69%|
|multi-axis seam query|+29.87 / +25.39%|
|mixed query|−37.36 / −39.73%|
|outside query|+61.24 / +40.43%|

Same-air A→E447→137ns /276→80ns; solid-first A→E54→72ns/
31→36ns; solid-first CPU5 max **+327.55%**, CPU7+74.87%.
Raw outside query median also regresses, fallback other
seams intentionally retains old scalar query, additional
dispatch overhead possible; not observed in actual prior
motion. Raw multi-axis seam not direct isolated Y seam;
actual idle is Y seam workload. Raw CPU max −79.04..+327.55%,
wall max −79.05..+325.75%. No quality changes or selected
favorable data, no arithmetic comparison to previously
measured B/C/D independent timings.

Separate allocator wrapper in actual control-equivalent scope:
all14 A/E rows (7×10k controls each) zero allocations,
reallocations/frees/cumulative requested/net/peak incremental
requested bytes. Reused exact old A allocator reference.
E adds zero retained memory/cache and unchanged owner budget.
Not total stack/RSS/physical heap. Count/alloc checker exact
same operations/digests, E lookup≤raw reads and no misses.

Inherited actual finite/core/controller/owner tests E with
overflow checks and Mesa software surfaceless EGL **49/49
PASS**, incl actual craft/place signed seam, pair persistence
reopen same pixels, atomic rejection and clean transition.
No Android renderer/FPS evidence. Actual isolated diagnostic
Rust-ABI E ARM64 API29 cross-link with NDK Clang18.0.3,
AArch64 ELF4×PT_LOAD 0x4000; unstripped4,641,456B (+1,088B
vs A), two diagnostic exports and collision implementation.
Exact DSO SHA
46cb9576e3ef2cc16559c82070ca3de0d02dd2ed51255248f2ed9d093c4dc509.
No actual ARM runtime, production ABI or package claim.

**Decision: no performance default. End this collision family.**
Multiple exact useful routes and lower committed resolutions
are not broad stable gains; both direct first-hit/multi-seam/
outside and actual CPU5 high tails fail. Earlier B/C/D also
failed robustness. Preserve negative evidence and move to
another independently profiled execution path, not another
collision variant. Production unchanged.

Reproduce with exact prior generated sources and locked tools
(fresh compile both arms):

```sh
RUSTC=/path/to/rustc NDK_BIN=/path/to/ndk/llvm/bin \
  CPU1=5 CPU2=7 VERIFY_CPU=3 ./run.sh /path/to/fresh-scratch
```

No user data. Raw full state captures/binaries stay scratch,
retained source/raw/test/diagnostic evidence in repository.
Historical WIP checkpoint is superseded by final full manifest;
Git history retained.
