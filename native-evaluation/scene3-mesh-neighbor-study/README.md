# Actual 3D Indexed CPU mesh neighbor study (source-only)
Source-only separate selected `.25` F256/D224 clone, no default, APK or native ABI changes. Profiling actual selected F256 cold/cache/craft/paid edit/diagnostic/signed shifts, measuring indexed mesh build and emit thread CPU clocks separately from subsequent counting/reporting. Actual complete private RGBA+D24 and default preswap bytes / call trace equal to prior exact baseline. Profile source instruments only generated `mesh3.rs`; not timing evidence for whole draw. Candidate motivated and tested using separately caller-tagged measured actual geometry profile. Existing frozen original scene/cache/owner/registry/renderer sources unchanged.

Actual caller-separated profile (exact pre-existing GL trace byte-for-byte):
238 renderer Indexed builds and 144 separate pre-existing presenter proof
builds. Proof logic unchanged; only profile `#[track_caller]` classifies
sites. For steady diagnostic: 18 rebuilt sections, 33,025 known opaque,
23,291 interior (70.5%); 15,994 all-six-same raw (68.7% of interior,
48.4% of all opaque); 21,241 fully opaque (91.2% interior). 187,014 of
198,150 neighbor tests occluded (94.4%), 6,106 visible, 5,030 deferred.
Paid edit on cache: four rebuilt sections, 7,764 interior/5,342 all-six-same.
Cache steady, camera and craft hits incur zero mesh builds. Profile mesh
CPU varies substantially (steady diagnostic ~1.1–4.5 ms); not a frame
speed measurement. No change to existing proof rows or proof policy.

Candidate C (`interior.rs`) checks one fully-interior condition per known
opaque center, obtains exact six raw same-section neighbors. If all six
are equal to the already-classified opaque raw center, no exposed or
deferred faces; safe skip before six neighbor classifications. Otherwise
classify six exact raw values, then use the unchanged y,z,x and face
order, same color/position bits and `reserve6` sequence. Outside interior,
use original validated opposite neighbor lookups; unknown not air.
Control B omits same-raw skip, retaining direct interior offsets. A is
frozen actual Indexed build. No extra retained owner, array, cache,
quantization, greedy geometry or raw ID assumption. Local six-value
array only. Tests/bench use exact original generator and checked 3D
payload owner; synthetic adverse cases separately labeled. Actual
combined host renderer/ARM64 link verified; no physical Android execution.

## CPU-local benchmark and exact oracle

Actual frozen 3D `PayloadOwner`/MCC1 checked payloads, signed 3×2×3 keys,
exact extracted original procedural terrain function (seed 41), including
near and extreme far origins; known authored terrain totals 6,106
visible and 5,030 deferred exactly match the actual JNI profile. One
separate synthetic checked vertical-seam edit, not a claim of the same
physical clicked coordinate. Other fixtures independently authored
homogeneous, opaque diverse materials, dense/sparse/checker/unknown/
empty/vertical shape controls. The actual finite terrain uses vertex
limit16,384; deliberately high-output synthetic controls use existing
full allowed MAX147,456 to test behavior outside that small render cap.

A original Indexed body and its exact preflight/immutable signature,
B direct interior offsets but no equality skip, C both (actual isolated
candidate). Scalar reference for every section; 396 candidate/reference
ordered builds, 3,451,236 exact vertices including float bits, 975
stale/policy/one-vertex-under-cap refusals, same per-case Vec capacity,
no successful partial mesh on error. Prewarm all three output Vecs to
identical observed growth; timer starts after source setup and exact
oracles, reuses scratch allocation; no retained representation change.
CPU thread clock and wall separately with black-box output. Two
sequential pins0/1, 12 groups each (two of every possible A/B/C order),
11 workloads, actual 792 rows/264 balanced groups; paired median/worst
and wins. Different per-case build repeats shown in raw. Reported
scratch backing alone—not whole process nor physical stack/GPU memory.

C vs A thread CPU, displayed ratios are median paired changes (not ratio
of aggregate medians), negative faster:

| Case | CPU0 μs/build A→C | CPU0 paired median / worst | CPU1 μs/build A→C | CPU1 paired median / worst |
|---|---:|---:|---:|---:|
| Actual authored near | 86.11→45.14 | −46.79% / −26.09% | 81.57→42.56 | −45.50% / −28.17% |
| Actual authored far | 76.75→43.60 | −45.49% / −10.82% | 90.78→41.64 | −48.60% / −41.61% |
| Authored+seam edit | 90.96→44.35 | −53.34% / −39.99% | 80.04→41.61 | −48.33% / +2.95% |
| Homogeneous solid | 166.51→48.01 | −71.98% / −58.04% | 169.32→75.52 | −62.40% / −44.28% |
| Diverse opaque | 147.69→103.52 | −28.87% / +8.95% | 174.01→114.89 | −30.30% / +16.50% |
| Dense | 209.38→184.75 | −7.02% / +13.45% | 251.59→195.19 | −22.48% / +15.86% |
| Checker | 288.49→245.15 | −18.81% / +76.92% | 286.83→316.72 | +7.90% / +73.98% |
| Sparse | 20.24→19.66 | −9.82% / +29.18% | 15.70→17.08 | +5.52% / +122.62% |
| Empty | 8.18→8.73 | −2.76% / +34.07% | 7.68→7.70 | −5.56% / +9.38% |
| Unsupported | 10.74→11.98 | +18.52% / +155.67% | 8.69→11.40 | +20.86% / +191.96% |
| Vertical | 27.35→25.97 | −3.34% / +44.23% | 25.75→21.99 | −6.45% / +80.54% |

Near/far/edit 71/72 paired wins, strong CPU-local authored workload
benefit, deliberately retain adverse unknown/checker/sparse and noisy
tails. A/C heap capacities identical; C uses six raw values and six
class values as bounded local arrays (compiler stack spills not measured).
No uploaded byte, culling, cache hit or draw-count improvement claimed.

## Actual selected renderer correctness gates

Profile and C actual one combined DSO with exact126 JNI plus27 host
helpers; C actual separate D224/F256 archive source and ARM cross-link
exact126 exports, four 16KiB LOAD, no executable stack, exact dependencies.
Actual ARM file size 1,873,544→1,876,808 bytes (+3,264), not process PSS.
Original full actual old/new JNI suites incl signed edits, fault/stale/
retirement/accepted swaps and unchanged prior save bytes pass. Independent
original 44 frame GLES oracle (844,800 exact RGBA+D24 pixels incl empty,
vertical seam, unsupported, checker, wrong current context and bounds)
A/C exact result CMP. Actual selected trace20 rows byte-identical for
GL calls, upload bytes, receipts and pixel digest. Code changes only
generated Indexed leaf, existing proof calls physically use same mesh
routine but no changed proof count/logic/cache-selection or render policy.

## Reproduce

Use separately extracted final `.25` Core `/source`, exact selected .25
host proof artifacts/classes and original ARM static outputs as inputs;
locked Rust1.97/NDK r27c/API29, JDK21/Mesa software EGL GLES. All output
dirs fresh external scratch. No APK signing or production source edits.

```sh
./build-host.sh "$SOURCE" "$HOST" "$PROFILE_HOST" profile
./run-profile.sh "$HOST" "$PROFILE_HOST" "$PROFILE"
./build-bench.sh "$SOURCE" "$BENCH"
taskset -c 0 "$BENCH/bench" > /tmp/mesh0.csv
taskset -c 1 "$BENCH/bench" > /tmp/mesh1.csv
python3 summarize-bench.py /tmp/mesh0.csv /tmp/mesh1.csv /tmp/mesh-summary.csv
./build-host.sh "$SOURCE" "$HOST" "$C_HOST" candidate
./build-arm.sh "$SOURCE" "$OLD_ARM" "$C_ARM"
./run-candidate-trace.sh "$HOST" "$C_HOST" "$TRACE"
../scene3-transient-upload-study/run-regression.sh "$HOST" "$C_HOST" "$REGRESSION"
./run-gles-oracle.sh "$SOURCE" "$GL_ORACLE"
./run-render-pairs.py "$HOST" "$C_HOST" 0,5 "$RENDER"
python3 verify-render.py "$RENDER/samples.csv" "$RENDER/summary.csv"
```

## Actual complete render+accepted pbuffer swap timing: reject universal/default

Separate from mesh-only: 2 pinned CPUs0/5, four balanced AB/BA pairs each
(16 fresh JVMs), actual full selected F256 route on both cache and
Diagnostic profiles. Exact whole initialized world sequence cold,
stationary, look/craft, paid edit, signed far/return (10 frames/profile).
Warm each JVM with a complete separate disposable two-profile sequence,
then fresh measured owner/context/scene. 320 measured actual frames +320
excluded warm frames, exact RGBA+D24 against actual independent reference,
exact accepted default pre-swap bytes, pinned baseline receipt work and
pixel digest and exact A/B selected state hashes. No trace/profiler in
timed builds; CPU thread and elapsed wall measure real draw and accepted
present individually, total includes intermediate Info/inject overhead.
Setup/edit/save/readback outside time. Distinct worker pins but shared
host and other independent activity; retain noisy controls. Four pairs
per stage, no credible within-stage P95/P99 claim (raw worst retained).
Cold renderer includes fresh Mesa context/shader/cache setup, not game
startup or phone estimate. Source logs and exact 240 paired stage stats
in `results/render-{samples,summary}.csv`.

Selected stage total thread CPU A→C, paired median and worst individual
pair (negative faster). Whole-frame result does **not** approach the
45–53% CPU-local mesh improvement consistently:

| CPU | Path/stage | A→C total CPU ms | paired median | worst pair |
|---:|---|---:|---:|---:|
| 0 | cache cold | 140.72→125.35 | −8.4% | +40.2% |
| 5 | cache cold | 237.53→212.95 | −2.7% | +51.2% |
| 0 | cache paid edit | 3.20→2.73 | −23.8% | +47.7% |
| 5 | cache paid edit | 5.45→4.54 | −19.1% | +19.7% |
| 0 | cache far | 3.78→2.74 | −23.5% | +8.8% |
| 5 | cache far | 9.19→7.65 | −0.3% | +38.8% |
| 0 | cache return | 5.00→3.82 | −18.5% | −6.9% |
| 5 | cache return | 7.27→6.95 | +8.3% | +100.7% |
| 0 | diagnostic aim | 2.66→2.03 | −20.3% | −14.5% |
| 5 | diagnostic aim | 4.07→4.84 | +9.3% | +45.5% |
| 0 | diagnostic paid edit | 3.72→2.62 | −28.1% | +14.9% |
| 5 | diagnostic paid edit | 7.15→10.26 | +46.1% | +628.8% |
| 0 | diagnostic far | 4.23→3.07 | −22.3% | +10.0% |
| 5 | diagnostic far | 8.50→6.72 | −25.0% | +23.5% |

GPU/driver, actual pbuffer completion/Info costs, shader start and
variable host scheduling mask some CPU-local gains. Do not attribute
control variation to this candidate; e.g. unchanged cache edited-stay
on CPU5 paired total CPU +115.5%, unchanged cache crafted worst pair
+525.4%; large wall tails also. The robust result is **mesh generation
on measured authored terrain**, not an end-to-end or mobile FPS gain.
No universal default, no production inclusion, no auto/adaptive path.
Preserve candidate as optional future evidence only; unknown path
regressions and full-render noise require a better isolated physical
ARM GPU/the exact device comparison before rollout. No inferred watt/
battery/temperature, memory or mod compatibility claim.
