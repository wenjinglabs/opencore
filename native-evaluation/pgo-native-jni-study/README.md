# Actual host-only native JNI PGO investigation (source-only)
Exact selected `.25`/`.26` native331 source. One stable external source/generator tree; all six selected separate Rust static archives plus typed dependency rebuilt in A baseline, P actual instrumented, B merged-profile-use. Same Rust1.97 LLVM22.1.6 original compiler flags, C wrappers/links and exact 126 JNI+27 host helpers. No product/native Android build flag or APK change. PGO guided hot/cold layout/inlining is compile-time only; no user runtime telemetry, phone profile, or x86 profile cross-use on ARM.

Actual plain cc static archive P link initially failed on undefined LLVM profiling runtime symbols. Solved with exact official restored Rust1.97 host `libprofiler_builtins-65f27e75a3a5820b.rlib` (hash pinned) and force its init symbol only during P linking. This compiler-runtime dependency is neither third-party code nor added to A/B. Profile initialization/file writes actually verified. P exact 153 JNI/helper exports, actual DSO8,117,080B; A6,501,216B and B6,446,312B, B no profile runtime symbols/zero LLVM mismatch/missing-function warnings. File bytes −0.84%, not necessarily code size or process RSS. B mapped text/data sum slightly increases, keep exact named sizes. Details `results/build-proof.json`.

13 actual existing pinned JNI training routes across legacy/typed/manifest/streaming/SWD1, finite legacy create/reopen, editable3D/F256 and actual diagnostic/RO3D. Existing test assertions passed. Twenty real profraw files (10,670,224 bytes); exact matching LLVM22.1.6-rust-1.97.0-stable merge into 814,240B indexed profile, 1,896 function records, 46,382 blocks, 776,230,006 counter sum. 1,290 function records have a nonzero block; others legitimately unvisited or cold, not universal coverage. CGU-prefix breakdown with global/unqualified separate, exact executed `voxel_frame`, `fs3_open`, `fs3_draw` records. No raw profile/binary/paths committed; route aggregate and hashes only. Training assertions not evaluation benchmarks; held-out distinct procedural seeds/centers, generated legacy fixture and control sequence not in training.

Actual A/B held-out smoke108 exact row identities including legacy full RGBA and save bytes, finite F256 actual RGBA+D24 independent reference/accepted default swap and typed inventory/durable save/reopen. Formal held-out whole route complete on two pinned CPUs, 4 balanced AB/BA fresh JVM pairs each; retain raw wall/CPU tails, exact same work/receipt/pixel/save. B separately passed all 13 existing training-route correctness suites with no additional profile data (not a second training round and not used for held-out timings).

## Direct compiler consumption proof

Independent LLVM IR emission of exact same generated F256 source and
compiler flags (inspection only, not the timed/linked object) confirms
B actually consumes profile data: A vs B function-entry-count metadata
nodes 0→86, branch weights 25→1,011, value-profile nodes 0→70, profile
summary 0→1. In B actual named `fs3_open`, `fs3_draw`, `fs3_control`,
`fs3_save`, `fs3_commit` each have materialized nonzero entry profile
metadata (15, 21, 7, 9, 4 respectively). These are compiler metadata
weights, not user invocation counts/CPU instruction counts. Original A
has no profile summary or function-entry weights. `results/ir-proof.json`
only aggregated counts/IR hashes, no raw IR/program binaries. PGO can
therefore choose different inlining/branch layout without guessing at
source-code execution frequency or adding production telemetry.

## Actual held-out protocol and correctness

Separate authored legacy VXL1 fixture with nonuniform floor and
independent structures (not training's simple flat fixture), two renderer
paths (float/packed). Exact raw saved world after deliberate place/remove
and actual full160×120 RGBA byte hash from separate test-only readback
(JNI helper verifies current pbuffer, read framebuffer0, no pack-buffer,
zero pack row/skip and no GL errors). Legacy EGL helper requests depth16;
no legacy D24 parity claim. F256 paired worlds seed173/239, centers
(−3/−5,−2,−3), alternating small look and step controls, deliberate
craft/place, explicit whole-pair save and actual signed far shift then
reopen (distinct from training seed41 route). Actual F256 private
RGBA+D24 compared with independent reference, accepted default pbuffer
pre-swap color, work/route/state bytes/digests, exact old→saved NWP2 and
reopened unchanged across runs. All synthetic authored fixtures private
and disposable. No Minecraft data, external game, phone or user save.

A/B fresh JVMs on CPU0 and1 (4 pairs per affinity, two AB and two BA,
16 JVMs total, 108 measured rows each =1,728), distinct affinity workers
concurrent; shared host effects remain, no claim of two hardware models.
Cold stages measured separately; repeated 20-frame look/control groups
report medians, nearest-rank P95/99 (P99=max of 20), and worst paired
ratio. Single-event stages paired single observations (not invented
P95/99). Thread CPU and wall clocks reported separately. Legacy measured
native frame (control+draw) only; F256 `primary` draw-only and `total`
includes control, draw, actual present and intermediate calls. Open,
explicit save, shift, reopen measured separately. EGL/setup, RGBA/depth
readback, file inspection/hash and non-timed Java checks excluded. Route
`summarized sum_measured` is sum of these measured intervals, **not**
continuous startup-to-play latency or a physical frame rate. No training
profile written or merged while A/B timing. Fresh instrumented P training and B regression each ran all 13 actual
old/new correctness suites; A is the exact same-source uninstrumented
baseline and executed the complete new held-out route (not a separate
fresh A13 regression run). Held-out A/B identity exact incl cross-affinity.

## Actual results (paired median, negative faster)

Strong and consistent CPU-local cold/materialization/durable effects:

| F256 route / stage | CPU0 A→B thread ms | CPU0 median / worst | CPU1 A→B thread ms | CPU1 median / worst |
|---|---:|---:|---:|---:|
| Cache initial open | 14.613→8.367 | −40.5% / −30.7% | 17.065→8.768 | −51.8% / −20.5% |
| Cache explicit save | 7.653→4.276 | −43.9% / −11.6% | 8.535→4.398 | −46.0% / −39.1% |
| Cache far shift | 3.517→1.962 | −40.5% / +11.0% | 4.158→2.633 | −41.1% / −18.6% |
| Cache reopen | 7.736→4.626 | −40.1% / −19.0% | 9.129→3.909 | −54.6% / −43.0% |
| Diagnostic initial open | 11.099→7.198 | −35.1% / −32.8% | 13.745→5.948 | −57.8% / −42.7% |
| Diagnostic explicit save | 7.490→5.009 | −41.2% / +63.1% | 9.730→4.224 | −57.8% / −24.5% |
| Diagnostic far shift | 3.695→2.429 | −32.9% / +41.5% | 3.751→2.281 | −33.3% / +19.9% |
| Diagnostic reopen | 11.000→5.647 | −52.4% / −24.6% | 8.596→4.373 | −51.4% / −40.2% |

Legacy and F256 actual renderer/control outcomes are mixed; capture
adverse tails rather than claim whole-path speed. Repeated-group total
thread CPU median / P99 paired percent and total wall P99:

| Route/look or controls | CPU0 CPU median / P99 / wall P99 | CPU1 CPU median / P99 / wall P99 |
|---|---:|---:|
| Legacy float look | −9.6% / −0.2% / +20.2% | +6.5% / −22.0% / −26.6% |
| Legacy packed look | −14.0% / −42.5% / −44.4% | +7.1% / +24.4% / +48.1% |
| Finite cache controls | −11.2% / −28.9% / −10.8% | +1.9% / +9.5% / +18.9% |
| Finite diagnostic controls | +6.1% / +34.8% / +18.4% | +9.2% / −7.4% / +42.0% |

Worst paired legacy packed CPU1 wall P99 +839.3%, diagnostic CPU0
control total CPU P99 +166.4%; noisy, small balanced groups, do not
interpret individual maximum causally. Finite cache sum of timed total
CPU intervals −5.0/−9.7%; total wall −4.8/−8.7%, whereas diagnostic
sum CPU −2.7/−2.6% and wall +2.4/+4.1%. Actual fsync wall may regress
while save CPU falls (cache CPU1 save wall +48.2%, CPU0/1 −43.9/−46.0%
thread CPU); no disk latency/energy guarantee. Actual host DSO file
−54,904B despite `.text` +25,463B (+1.43%) and named mapped section
variations, not phone memory.

**Reject universal PGO/default and production inclusion.** This actual
profile-guided CPU cold path evidence is worth pursuing with per-crate
or explicitly separated durable/materialization compiler paths, provided
new source is independently reviewed, matching representative training
held separate from evaluation, hot render path and ABI preserved. Do not
train on these held-out seeds or cross-apply x86 weights to Android. No
physical ARM device, performance/FPS/temperature/battery or whole-app
memory claim. Compiler flags are experimental host-only and unchanged
production build remains authoritative.

## Reproduction (fresh external scratch, exact inputs)

`SOURCE` is separately extracted final `.25` Core `/source` exact331
native closure (`.26` native unchanged); `HOST` exact selected host proof
archives/helper class bytes, verified by saved manifest. `RUSTC`, `JAVAC`
and `LLVM_PROFDATA` matching locked tools. No arbitrary newer NDK18
llvm-profdata or cross-target profiles. Same generated source tree for
all variants A/P/B, separate route directories (shared generator siblings
would collide). Profiles under scratch only; no training binaries/raw
profiles/IR/archive/source paths in repository.

```sh
python3 -B prepare.py "$SOURCE" "$PREP"
mkdir -m700 "$PREP/raw"
./build.sh "$PREP" "$HOST" A "$PREP/raw"
./build.sh "$PREP" "$HOST" P "$PREP/raw"
./train.sh "$PREP" "$HOST" "$PREP/train"
python3 merge-profiles.py "$LLVM_PROFDATA" "$PREP" "$PREP/coverage.json"
./build.sh "$PREP" "$HOST" B "$PREP/merged.profdata"
./regression.sh "$PREP" "$HOST" "$PREP/regression-B"
./prepare-eval.sh "$HOST" "$PREP/eval-final"
./run-pairs.py "$PREP" "$HOST" 0,1 "$PREP/formal"
python3 verify-pairs.py "$PREP/formal/samples.csv" "$PREP/formal/summary.csv"
./compiler-evidence.sh "$PREP" "$PREP/ir"
```

Recorded merged profile/input hashes and code/IR hashes describe this
actual run. Fresh training can produce different counts/timings, not
assert byte-identical profiles across runs; require exact functional
work, source, compiler and ABI before comparative claims.
