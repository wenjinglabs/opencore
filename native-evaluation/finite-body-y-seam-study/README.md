# F256 original finite gameplay: early-solid + narrow Y seam

Follow-up separate isolated **D**, against exact frozen A from
`finite-body-slice-study` (source/results manifest e4b6d35f…).
No production changes, no second algorithm/engine, no new
storage/occupancy cache, no generated-world or NWP2/SWD2 hash
change. Actual original F256 finite Rust controller/owner, not
Minecraft Java simulation, JNI, Android or FPS.

Prior C grouped arbitrary bounded seams and used one borrow for
same-section. Its actual idle CPU −36% on both host affinities;
committed lookup140000→20000 (−85.7%) per10k controls; but
solid-first and mixed-axis direct raw seam probes regressed,
C seam raw P95+143/+172%. Those previously paired A/B/C
results motivate a sharper decision, not a concurrent A/D
performance baseline. LLVM [LICM](https://llvm.org/docs/Passes.html#licm-loop-invariant-code-motion)
motivates hoisting an invariant exact section resolve; our immutable
pure query proof, not a compiler or physical CPU guarantee.

D first performs exactly original first scalar collision on a
nonempty box, immediately returns if solid including unknown/
outside/missing barrier. If first known air, one-cell false.
Then exact outside bound rejection. For a same-X/Z section and
same or adjacent Y sections, borrow only one/two actual immutable
committed slices, directly test the exact remaining cells. Skip
the already-tested first known-air cell or whole one-cell first
slab. Reordered pure boolean OR across two Y groups only. For
all horizontal seam or ≥3-layer Y shapes, continue original
scalar x,y,z order without repeating first query. Skip first
by shifting z range by1 for only original first x/y row,
after checked finite local bounds (no overflow).
Every further raw cell is compared to actual policy.air, same
boolean as original; ray material/ordering unchanged. Exact
owner current view, never pending or cached pointer. No caller
can modify cells while borrowed.

Underlying generator, actual finite world, owner, controller,
full-state verifier, additional independent all32 shapes
oracle, motion/raw benchmark and allocation/count/ARM probes
are pinned from previous study. D generated via exact B's
trait and immutable helper addition, only replaces one collision
method, optional separate count instrumentation. Same source
inputs validated on every generation. Complete results below,
no performance default or phone claim.

## Completed exact oracle and work attribution

Actual D full independent scalar oracle **5,100,040 boxes** all
small local seams including outside/empty, edited/reopened/moved,
unsupported raw0 and far signed world. Every 70,000 actual
control state, pose/global position/horizon/inventory revision and
checkpoint raw cells/NWP2 bytes exactly equal original A,
9,618,534B SHA
d128eb2eba16bf0ed318cb7a81d1e6adf8536a745d6939ae19ff7d80c2eac04c.
Complete actual finite craft/placement/no-drop, canceled/committed
transition and reopen; no new durable schema. Separate prior
reviewer-authored pinned independent mathematical oracle freshly
compiled for D: all32 frame shapes,64 signed extreme worlds,
160,324 boxes,40,329 true/119,995 false, exact retained B/C
independent result including large fallback and i32 extremes.
Reviewer separately audited D source empty/first/outside/fallback
and exact grouped raw indexing. Inherited 49 Rust tests with
overflow checks and Mesa surfaceless actual finite renderer
reopen pixel regression pass49/49; not actual Android.
All generator, delta, prepared, pair, finite and original
source hashes byte identical A/D (`results/shared-source.sha256`).

Separate thread-local instrumentation count only, 10,000 actual
controls per route:

|route|A lookups/raw|D lookups|D raw reads|
|---|---:|---:|---:|
|idle|140,000|40,000|60,000|
|square|58,949|51,722|58,941|
|wall+jump|119,514|50,245|119,038|
|mixed|196,568|127,807|196,319|
|seam|63,329|63,329|63,329|
|edited|249,604|132,586|249,186|
|look-only|0|0|0|

Idle lookup reduction71.4%, mixed35.0%, edited46.9%, wall58.0%.
D still resolves first known-air cell separately, so count
savings smaller than C; not a performance prediction. D raw
reads match C for this actual fixture incl idle (pure OR order),
but generic horizontal seam path here identical A. All state
digests and exact control counts agree, no observed lookup
misses. Unknown/outside/missing still solid by exact source
and independent correctness proof. A count/alloc/ARM and full
state reference artifacts are byte-pinned verified prior A,
not silently remeasured in separate count/alloc probes.
Fresh A/D timings on same current host with retained exact A
binary and matched orders, no cross-batch B/C percentage claim.

## Complete balanced A/D normal-path timings (no default)

Host virtual x86_64 Xeon8573C/Rust1.97 LLVM22.1.6 release
opt3/codegen-units1. Same fixture, workload file and code
generator verified for A and D, fresh sample setup outside
timing. Current host affinities5 and7, independent persistent
process per arm, warmup1000 operations per case/arm, then
18 matched pairs per case/affinity (nine AD/nine DA).
**432 matched pairs /864 side rows /48 summary metrics**.
30,000 actual finite motion controls per side or 200,000
prebuilt direct body boxes. Exact returned operations and
end state/boolean digest equal each pair. Full raw timing
and paired/separate medians retained. CPU thread clock and
wall monotonic. P95 with n=18 is maximum sampled batch
time per operation, not per-control latency percentile.
Shared virtual host and code layout/frequency noise;
no temperature/power, ARM execution, game, renderer or
physical FPS claims.

|actual motion|D CPU median change vs A, affinity5 /7|
|---|---:|
|idle|−31.53 / −37.81%|
|square|+6.48 / +4.74%|
|wall+jump|−14.41 / −15.04%|
|mixed|+10.35 / −9.14%|
|seam|+16.29 / +2.41%|
|edited|−8.72 / −5.96%|
|look-only|+25.59 / +3.22%|

Idle A→D 1.936→1.325µs /0.724→0.450µs
per control. Both CPU idle maximum batches lower (−25.35%,
−21.02%). Wall+jump median lower both, but CPU max +1.0%/
+41.38%; mixed CPU max −4.22%/+81.00%; square CPU max
+51.24%/+41.28%. Actual seam raw count unchanged from A;
measured CPU median still higher. Look-only has no body
queries, so the measured difference is negative control/noise
or code-layout signal, not collision work. Do not subtract
it from other results or assert measured cause.

Actual motion CPU median changes −37.81..+25.59%,
CPU max −28.73..+81.00%; wall median −39.89..+30.21%,
wall max −47.37..+81.00%. Summary includes balanced paired
medians (may differ from separate medians).

|direct prepared box workload|D CPU median change vs A, affinity5 /7|
|---|---:|
|air same section|−53.06 / −58.41%|
|solid first|+6.51 / +18.78%|
|multi-axis seam query|+45.98 / +41.99%|
|mixed query|−23.43 / −36.35%|
|outside query|−33.03 / −16.56%|

Air same section A→D206→97ns/192→80ns.
Solid-first A→D48→52ns/29→34ns (still regression despite
the smaller early scalar guard). Multi-axis seam A→D141→207ns/
93→132ns; direct raw seam includes horizontal seams, not
an isolated Y-seam microbenchmark. Actual idle is the Y-seam
test. Raw CPU max ranges −43.76..+38.62%, wall max
−44.10..+38.62%. The outside direct predicate improvement
is not observed in normal actual motion P; no typical claim.

Separate Rust global allocator wrapper in same measured-equivalent
control scope (7×10k controls D, pinned prior equivalent A):
**all 14 rows zero** allocations/reallocations/frees/cumulative
requested/net/peak incremental heap. No new retained metadata
or occupancy/pointer cache, actual logical owner and pair
budget unchanged. No stack/RSS/physical memory improvement
claim. Count independent checker exact A/D digests, actual
lookup/read and allocation records.

**Decision: reject D as default.** D is safe and useful for
idle and some actual workloads, but additional first lookup
reduces theoretical reuse and multiple measured medians/tails
regress. Do not adapt automatically on this host evidence.
A narrower future source variant might borrow the first section
once and check first cell directly, retaining its immutable slice
for remaining same-section/Y work; needs independent proofs and
new matched measurements, not assumed win. Prior B/C timing is
historical separate batch, not concurrent D comparisons.

Actual D isolated diagnostic Rust-ABI DSO cross-linked ARM64
Android API29 NDK clang18.0.3, AArch64 ELF four PT_LOAD
0x4000 alignments,4,640,936B unstripped (+568B vs pinned A).
Actual D SHA
d97c4aa92b6b27d06e9eb9fbe724297d1650fe1ae526fae4504b734b594e99b2.
Two diagnostic exports and collision implementation symbol
present; no production library ABI or phone execution claim.
`results/arm-D.txt` retains evidence.

Reproduce the fresh matched source experiment (not APK):

```sh
RUSTC=/path/to/rustc NDK_BIN=/path/to/ndk/llvm/bin \
  CPU1=5 CPU2=7 VERIFY_CPU=3 ./run.sh /path/to/fresh-scratch
```

Same prior generated sources are pinned and checked in full.
Fresh script compiles both A/D; current retained A was already
compiled and fully verified by previous study, used unchanged
for new matched timings. Current artifacts/test/digests exact,
no user data. Historical WIP checkpoint is superseded by
complete source/results SHA manifest and retained in Git history.
