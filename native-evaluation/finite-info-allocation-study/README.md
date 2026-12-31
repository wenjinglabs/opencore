# Selected .26 Java immutable Info256 transfer experiment

Isolated source-only candidate for the original finite F256 JNI caller.
No native/production/Activity/APK change. Same actual selected native
implementation both arms (the previous authority first-key F candidate
was rejected and is **not** used in either A or B here). Only a safe
fresh JNI result transfer is explored: retain one immutable snapshot,
not pooling, reusing, mutating, or skipping strict validation.

## Exact source and ownership

Input authenticated by pinned hash: reviewed same-Next .26 APK
`b4a3e3a9dddd815e919ddf2a84db089de10242f4c859fd293fd35e5957c14fa4`
with exact actual native SHA
`8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643`
and selected DEX ac1b51a0…. .26 native closure331/modes are identical
to .25, selected separate F256 binder26 unchanged. Source commit
b6b356e153dfa37c1ab32e09f7b16fe8c97c0512, tree
68d0d2e08b53a325efe0daef63d7d81daa7a3f81. All selected Java sources
read from that commit and exact current selected bytes checked; strict
Info c1fc4f4d…, binder1a548168…, pinned production-like host A JNI
from independently reviewed authority study (manifest fcc75a49…):
libfinite3d.so 80ee7824…, jni.c161625b1…. The host has exact
selected 26 JNI +six test-only EGL helpers, not the combined Android
126-export layout. Same DSO loaded into both independent Java JVMs.

A is exact selected Java. B generated-only four source additions:
Info, Route, Execution, and final JniCalls. The previous arbitrary
`checked(raw,lease)` method **and entire original Info source except
terminal class brace** remain byte-for-byte identical, verified
as exact prefix; no fallback-path helper refactor. All private
structural CPU/rendering/durable checks untouched. Additional
private owned-native evaluator uses that same final
`durable(a)&&cpu(a,expected)&&rendering(a)` predicate exactly,
after null/length guard. Arbitrary/public package caller arrays
still clone before validation exactly as before. No boxing cache,
no unchecked parser fast path, no cache of results or visibility
shortcut and no change in source state schema or wire semantics.

JNI implementation actually uses NewLongArray(INFO), fills via
SetLongArrayRegion, returns that fresh local object. It never
publishes another reference/global ref to that Java array.
B NativeRead private constructor/fresh direct JNI factory *only*
accepts actual result internally, not caller arrays. Its private
array is never returned, nor copied out through arbitrary API.
Token binds exact receiver object (actual route Dispatch), read
phase (initial settle vs known-result recovery), exact lease,
current caller thread, and one-use. Consumption clears private
owned array before exact validation and returns only immutable
FiniteScene3DInfo. Older unconsumed same-thread/lease token from
another Dispatch, wrong recovery phase, wrong thread/lease,
consumed or mismatched receiver all refused; actual absent raw
distinct from present-invalid. Direct observer's receiver is a
private sentinel solely in isolated benchmark (not product).

Execution adds branch only for fixed final trusted JniCalls,
which invokes the same exact native Info endpoint once; fake
and arbitrary NativeCalls raw path unchanged. Existing
authorize/settle/readback guards for exact in-flight/unresolved
Dispatch, receiver, owner thread and state remain. Token
construction occurs immediately after known actual native result
outside route monitor just as old Info call, strict take/parse
still inside same synchronized settle/readback with exact
dispatch/lease. Known native call failure/missing observation
remains missing; invalid present/token mismatch does not become
absent. Parser exception behavior on consumption (no catch)
and known-status recovery no re-invoke unchanged. Route state
and existing recognized before/after/action/disk/consent proof
predicates unchanged. Interface is internal trusted route,
not an authentication protocol or authorization for arbitrary
read-only Info/lease discovery beyond existing binder.

Two pre-final pilot variants (then exact Dispatch+phase binding,
then original arbitrary checked body preservation) were used to
harden scope. Their timing/output is not mixed into final data.
Final generated private method duplicates only same final
predicate to preserve byte-for-byte arbitrary ingress.

## Correctness and build gates

Actual A/B JDK -Xcheck:jni, true current EGL Mesa surfaceless
pbuffer for Control and actual selected typed Route+Execution
owner commands:
- Five actual traces ×256 loop operations; complete observed
  snapshots and status/count/digests; old retained snapshot
  byte-exact after hundreds of later native reads, actual fresh
  arrays distinct and arbitrary raw mutation cannot alias either
  snapshot, fingerprint getter defensive copy.
- 30,000 hostile arbitrary raw reserved mutations and 256
  field replacements plus wrong/absent lease/retired, exact old
  parser acceptance/refusal. Arbitrary raw unchanged.
- Actual direct final JniCalls route: stale queued command
  no dispatch and invalid control no state change; real
  acquire/draw/present(captured before actual pbuffer swap),
  craft slate2→amber1, place consumes amber, depletion refusal,
  no implicit save, explicit paired save and exact reopen stock.
  Actual RGBA8+D24 compare against reference plus same default
  colors (three authored frames, 57,600 pixels).
- Candidate-owned guards exact thread/lease/receiver/phase,
  no second consumption, 128 newer live native look snapshots
  preserve old immutable bytes, and native absent distinct.
- Six *actual* known native effects with initially missing,
  wrong lease, consumed, unconsumed older exact-thread/lease
  wrong Dispatch, wrong settle/recovery phase. Exact route
  remains blocked, no fresh completion or old state replacement
  until exact one readback, wrong-phase/receiver/lease
  readback rejected, no repeated native mutation or recovery.
- Whole authored A/B checkpoint binary 3,657,598B byte CMP
  SHA `28e456e6fe495b6be4f0195af731522c06f23dd7efffb32661d958f6e449abb5`;
  process-local lease/owner identity normalized only after
  verifying exact reference; other report fields retained.
  Actual pixels/pair wire included. Raw synthetic checkpoint
  files stay in disposable scratch, not in repository.

Inherited suites per A/B: 32,249 strict parser/immutable and
hostile tests, 40 synthetic exact gate/bound process and
known-result quarantine tests, 283 actual host manual-session
gate assertions (70 JNI calls, 4 EGL creates/destroys, 10
draws/accepted swaps, six explicit crafts, one placement,
one no-drop removal). Inherited actual suite deliberately
uses instrumented NativeCalls wrapper: verifies unchanged
raw path; new real final-JniCalls transfer branch separately
proved by actual route oracle above. No real user files.

Exact Android SDK35 Java8 source compile + isolated D8 API29
subset, including benchmark-only InfoReader (not product).
No APK assembly, no native link change/new JNI declaration.
SDK-compiled actual binder class exact bytes equal A/B.
No Android ART runtime or real window/physical display tested.
Native .26 ARM64 binary remains exact selected release, not
this Java experiment rebuilt as a shipped app.

## Actual allocation and performance method

Same x86_64 Dot cloud JDK21.0.13.1, host actual selected JNI
DSO, two independent JVM processes persistent across samples,
`-XX:-UsePerfData -Xcheck:jni -ea -Xms128m -Xmx256m`, software
Mesa EGL current exact owner when required. Two affinities
CPU5/7 sequential. Fixed warmup n/4 per arm/case, then
18 matched sample groups (9 AB +9 BA, alternating by case).
Five workloads:

|Case|Real operations per loop|
|---|---|
|raw_info|1 native Info only, raw fields observed, no immutable parse|
|checked_raw|0 native; arbitrary input pre-created raw, 1 defensive immutable parse|
|checked_native|1 actual JNI Info,1 immutable strict decode|
|mixed_native|1 real native movement/look/jump Control,1 actual strict readback, compare current identity/stock/next scene|
|route_mixed|1 actual selected typed authorized Route/Execution Control,1 actual Info+strict readback, exact completion/ownership and same before/after checks|

For each sample fresh explicit synthetic finite pair/renderer,
no file/renderer creation cost timed, no draw/swap timed.
Direct routes 8192 operations/sample, route 2048 operations
(sample route setup/GL/CPU worker creation outside timed
portion). 180 matched A/B groups, 360 actual rows, 2,506,752
loop operations total. All paired work/actual counts and
supplemental digest exact per sample and both affinities;
stronger full snapshot equality separately via oracle.

Direct loops measured Java current-thread thread CPU and
monotonic wall clock over whole loop. Actual route workload
uses real dedicated CPU and GL owner plus route UI thread.
Timed portion is `Execution.execute` owner invocation and
readback, summed per actual dispatched command; UI prepare,
queue scheduling/future wait and UI takeCompletion excluded
from timed allocation/CPU/wall. No missed status or inferred
success, actual Reply known/non-readbackOnly and exact
one-use Completion required each op. Counts reflect actual
one native Info/Control per normal route with exact selected
source and no reconciliation in measured operation; not
instrumented native inner calls. Per-call clocks have minor
non-identical query interval boundaries (CPU start/stop
surround monotonic query; wall excludes clock calls),
so do not interpret CPU/wall ratio as utilization. No
timed draw, presentation, durable I/O, whole Activity,
frame rate, full-process CPU or whole app memory.

Allocation is actual JDK com.sun.management ThreadMXBean
worker cumulative Java allocated bytes delta (not
theoretical object size). Raw JNI-only arm distinguishes
fresh Java long[] allocation from parse/clone; arbitrary
checked_raw isolates pre-created caller array cloning and
parser; B transfer can be scalarized by host JIT in direct
path; selected actual route retains token allocation.
This is transient Java allocation churn, **not** retained
snapshot bytes, process RSS, peak memory, native allocation,
GPU memory or guaranteed ART behavior. Both arms retain
one immutable 256-long snapshot and same native payload.
No eliminated live backing or proven fewer real GC pauses.
Host shared CPU contention and JIT/GC variance; all raw
samples retained, median and paired percentage + nearest-
rank P95=max sample of 18 (not event/frame P95). Thread CPU
does not include other GC/GL worker CPU. No physical Android
claim.

## Final matched results: meaningful allocation win, no default

Median allocated Java B/op on both CPU5 and CPU7:

|Workload|A|B|Delta|
|---|---:|---:|---:|
|raw_info|2064|2064|0%|
|checked_raw|2176|2176|0%|
|checked_native|4240|2176|−48.679%|
|mixed_native|4240|2176|−48.679%|
|route_mixed|4328|2304|−46.765%|

Native-only raw result allocation 2064B matches host fresh
long[256] payload+header; not removed. Arbitrary-input clone
and parse remain exactly 2176B median. Actual selected typed
route removes 2024B of Java allocation per accepted
Control+readback despite receiver-bound transfer token overhead.
All 36 matched pairs per changed allocation route lower;
arbitrary/raw unchanged allocation. No snapshot capacity/
process RSS/GC/energy claim. Host route allocation tails
4328.027→2304.027 B/op too. Direct checked native B largest
sample2195.233/2204.286B/op vs A4240, reflecting VM escape
analysis/warmup variation, not guaranteed no token allocation.

Final separate median change and sampled P95 (largest of
18) change, CPU5 / CPU7, negative B faster:

|Workload|CPU median|Wall median|CPU P95|Wall P95|
|---|---:|---:|---:|---:|
|raw_info|+4.15%/+3.62%|+8.59%/+2.22%|+171.40%/−16.97%|+245.67%/−16.07%|
|checked_raw|+7.13%/+2.60%|−6.82%/+1.31%|+62.49%/+189.17%|+35.94%/+63.87%|
|checked_native|−20.38%/−24.82%|−25.72%/−12.88%|+23.34%/−36.60%|−24.40%/−45.14%|
|mixed_native|−11.39%/−5.22%|−7.17%/−6.14%|−15.01%/−50.12%|−16.36%/−2.35%|
|route_mixed|−12.99%/−4.31%|−19.05%/−5.02%|−7.38%/−16.32%|−20.80%/−47.42%|

Actual owner route CPU median A18862.622→B16413.254ns/op
on CPU5, A4342.079→B4154.823ns/op CPU7; paired medians
−10.553%/−9.112%, individual wins 13/18 and 16/18.
Actual route wall A21193.584→B17157.193ns/op and
A4041.397→B3838.539ns/op; paired −25.018%/−10.206%,
individual wins12/18 and14/18. All six changed-path
CPU/wall medians lower in both affinities. But representative
checked-native CPU5 tail worse (+23.34%), unchanged raw
controls and byte-exact arbitrary path show large noisy
adverse sample tails even with identical allocation and
original method source. CPU5 absolute time several times
CPU7 due shared load/frequency; report paired pairs,
no hidden trimming, do not equate host observations with
ART/physical FPS. Source-only promising allocation candidate;
do not switch production/default before actual phone route,
GC and latency/memory evidence. No claim faster frame or
physical memory saving.

## Reproduce

Requires exact .26 signed APK, reviewed source checkout and
prior exact actual selected authority-study A host directory
with matching libfinite3d.so and generated source tree/
Java classes (prior runner in finite-authority-jni-study;
strict hash pin deliberately refuses another build/layout).
Same host JDK21, Mesa EGL/GLES libraries, SDK35 android.jar
and D8, CPU5/7 available. No credentials or network required.
From this directory, with fresh stage and separate empty
output dir:

```sh
mkdir empty-results
JAVAC=/path/to/javac ANDROID_JAR=/path/to/android.jar D8=/path/to/d8 \
  bash run.sh /path/to/OpenCoreVoxelPreviewNext-0.26.0-arm64.apk \
  /path/to/prior-exact-A/host absent-stage empty-results
```

Runner regenerates only selected Java into separate scratch,
strict source/actual pin proof, SDK/D8 isolated subset,
actual oracle/guards, all matched raw samples, inherited
strict/fake/actual suites. Normalized binary oracle in scratch,
small raw CSV/log artifacts only tracked.
`sha256sum -c results/SHA256SUMS` verifies final source and
evidence; `summarize.py results/host-cpu5.csv results/host-cpu7.csv`
recomputes all30 metric rows from raw. No production changes.

