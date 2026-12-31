# Experimental per-draw diagnostic VBO bind hoist

Source-only, no production default, APK or quality/renderer-policy change.
Current exact .25 selected single original Rust engine's separate
D224/F256 JNI routes use float24 cache and float24 diagnostic; prior
RO3D, owner/epoch/proof/selection, inventory/durable and shared authority
remain untouched. Actual final Core source331 is validated by expected
byte/mode manifests. Only one generated diagnostic.rs leaf in each
isolated D224/F256 route changes (same patch, SHA df9334d2…). Original
diagnostic SHA f14dcf81…, all frozen source unchanged.

Forward-only actual selected .25 F256 Mesa pbuffer GL-call trace (20
draws, 10 each on cache profile0 and diagnostic profile1) independently
compares RGBA8+D24 and real accepted explicit pbuffer swaps for equal
profile sequences, including cold, stationary, aim/craft, paid edit,
signed far/return. It is instrumentation, not timing or GPU utilization.
Cache steady hits already perform zero upload/ARRAY_BUFFER bind. Actual
paid edit rebuilds four sections (278,640 uploaded bytes). Diagnostic
18 nonempty draws per frame, each uploads all float bytes (~875–880KB)
and repeatedly binds the identical ARRAY_BUFFER VBO 18 times, 17
redundant same-buffer binds **within one synchronous draw**. Zero
equal-size consecutive same-VBO uploads in all ten diagnostic traces:
no basis for same-size glBufferSubData experiment here. Keep exact
glBufferData, STATIC_DRAW, upload size/copy and GL error completion checks.

Narrow candidate: lazily bind that diagnostic VBO on first nonempty
section of each checked synchronous draw; subsequent sections use the
same binding. Local bool only, no retained cross-frame state, no memory
representation/quality/geometry/draw order/budget or renderer-selection
change. If no sections draw, exact old empty clear branch still binds
and clears old VBO. Failure check after each upload remains exact. No
scope beyond that checked thread/current context and actual code without
caller/GL-state-changing callbacks inside the section loop.

Primary reference: [OpenGL ES 3.0.6 specification §2.10.1 and vertex
array buffer association](https://registry.khronos.org/OpenGL/specs/es/3.0/es_spec_3.0.withchanges.pdf)
describes buffer binding and vertex attribute associations. This is a
same-target binding observation under this code's explicit ownership,
not a general cross-frame GL state-cache permission or a claim about
Adreno/Mali physical driver costs. No physical mobile GPU/FPS/memory/
power conclusion from Mesa llvmpipe.

## Actual gated results before timing

Both isolated candidate routes compiled into a real combined host JNI DSO
and ARM64 API29 DSO (exact 126 exports, four 16KiB segments, exact
shared dependencies and no executable stack). ARM shared-library bytes
1,873,544 → 1,873,624 (+80); not mobile working memory. See
`results/build-proof.txt`.

Exact observed A/B call trace `results/{baseline,candidate}-profile.csv`:
all twenty actual F256 private RGBA+D24 renders and accepted swaps, all
cache rows unchanged. In every diagnostic row, 17 redundant binds
removed (170 across ten frames). All other traced GL calls, upload bytes,
receipt work and exact pixel digest identical. `verify-profile.py` checks
this. Cold diagnostic has 20→3 ARRAY_BUFFER binds (initial VAO setup),
steady 18→1. No upload bandwidth or VBO capacity improvement claimed.

Full actual selected separate D224/F256 host candidate suites (old 3D,
SWD2, F256, exact authority, typed inventory/craft/fault/save and cross-
route isolation) pass. See `results/regression-proof.txt`; inherited
"shared/common module DSO" labels refer to one combined DSO, not to
merged Rust archives. Extra actual `run-disturb.sh` generates two
otherwise exact old 3D verifier trees and binds an unrelated valid
16-byte VBO immediately before every diagnostic draw; verifies its
size remains unchanged and exact independent RGBA+D24. Both A and B
44-frame/844,800-pixel proofs byte-identical, including nonempty→
empty old-buffer clear, actual vertical seam, bounds, pending/stale and
wrong-current-context cases (`results/disturb-proof.txt`).

## Reproduction and timing scope

All paths in commands are caller-provided scratch locations. `SOURCE`
means separately extracted actual final .25 Core archive `/source`,
not a checked-out mutable project. `OLD_ARM` means separately rebuilt
postpack ARM exact artifacts; `HOST` means exact selected .25 proof
host archives/classes. Use verified rustc 1.97/NDK r27c/API29, JDK21,
Mesa EGL/GLES (software pbuffer only). No credentials/remote/phone.

```
python3 -B prepare.py "$SOURCE" "$FRESH_PREFLIGHT"
./build-host.sh "$SOURCE" "$HOST" "$B_HOST"
./build-arm.sh "$SOURCE" "$OLD_ARM" "$B_ARM"
./run-profile.sh "$HOST" "$A_TRACE"
./run-profile.sh "$HOST" "$B_TRACE" "$B_HOST"
python3 verify-profile.py "$A_TRACE/profile.csv" "$B_TRACE/profile.csv"
./run-regression.sh "$HOST" "$B_HOST" "$REGRESSION"
./run-disturb.sh "$SOURCE" "$DISTURB"
./run-pairs.py "$HOST" "$B_HOST" 0,5 "$TIMING"
```

Paired complete timing protocol: two distinct CPU affinities, two profile
paths (cache control and diagnostic), stationary and alternating small
look workloads. Four AB/BA-balanced pairs per group (2/2) ×2 affinities
×2 profiles ×2 workloads =64 fresh JNI/JVM runs, eight discarded warm
frames and 32 measured frames each. Exact per-frame private/reference
RGBA+D24 and default pre-swap copies, work and selected owner/pose/
revision receipt digests compared outside timed ranges. CPU thread and
elapsed wall intervals include actual native draw and explicit default
present, total span includes intermediate Info/injection. No tracing
hooks during timing. Each pin worker sequential internally; two run
concurrently on disjoint pinned CPUs, shared host effects retained as
noise. Nearest-rank P95/P99 (P99 is max of each 32-frame sample), paired
medians and worst pairs; no phone GPU or power inference.

An initially longer serial 8-pair-per-group pilot was stopped after the
first five completed **cached-control-only** pairs because full-color and
depth readbacks made the protocol too slow. No timing values inspected
before deciding to use the balanced 4-pair parallel protocol above;
pilot rows not mixed into formal results. The complete formal matrix passed
all 2,048 actual frames, 32 balanced A/B pairs, exact work/receipt hashes,
and cross-profile exact RGBA+D24. All 144 CPU/wall median/P95/P99 summaries
independently recomputed with rational arithmetic. Retained raw and
summary CSV and `verify-pairs.py` (`results/timing-proof.txt`).

## Complete actual results: do not select the candidate

Timing: median of within-pair percentage differences (negative faster),
not ratio of the displayed aggregate medians. Actual total includes
pre-/post-native call overhead between draw and accepted pbuffer swap.
Rounded milliseconds are medians of the run medians; tails are medians
of paired percentages, with worst individual pair retained. One software
x86_64 host, not two independent devices or mobile GLES driver.

| Host CPU | Path/work | total CPU median ms A→B | paired total CPU median | total wall median ms A→B | paired wall median | paired total wall P95 / P99 | worst wall P99 pair |
|---:|---|---:|---:|---:|---:|---:|---:|
| 0 | cache steady | 1.439→1.445 | +2.00% | 2.342→2.418 | +6.07% | −16.88% / −1.19% | +57.63% |
| 0 | cache look | 1.304→1.400 | +7.25% | 2.133→2.243 | +8.79% | +69.02% / +101.84% | +279.82% |
| 0 | diagnostic steady | 2.873→2.992 | +4.23% | 3.706→3.897 | +5.16% | −28.71% / −28.08% | −19.76% |
| 0 | diagnostic look | 2.884→2.834 | +0.41% | 3.571→3.834 | +8.78% | −3.71% / +10.18% | +100.53% |
| 5 | cache steady | 2.907→2.786 | −1.53% | 4.794→4.673 | +2.21% | −7.53% / −23.34% | +1.02% |
| 5 | cache look | 1.813→2.076 | −5.14% | 3.479→3.621 | +1.86% | +15.38% / +51.68% | +519.94% |
| 5 | diagnostic steady | 3.947→3.852 | −2.29% | 5.332→5.069 | −4.90% | −54.77% / −56.90% | +19.78% |
| 5 | diagnostic look | 7.907→7.430 | −17.11% | 9.613→9.479 | −10.59% | −1.92% / −28.69% | +88.12% |

The diagnostic draw CPU paired medians were +5.48% / −3.13% on CPU0
and −5.89% / −19.15% on CPU5 (steady/look); total CPU median and tails
do not consistently improve. CPU5 diagnostic look worst individual pair
was +133.95% total CPU median and +203.19% at P99. The unmodified cache
control itself showed large noisy tails (e.g. CPU0 look total CPU P99
paired median +208.88%, worst +495.95%). Therefore neither a robust
performance benefit nor a causal regression is established. Counted
17 redundant binds removed is the only reliable gain, and the existing
cached rendering path already has zero steady upload/bind. Actual
geometry upload bytes, logical VBO/scratch capacity and quality
unchanged; +80B ARM DSO file size. **Do not integrate or set default.**
Retain the negative/uncertain study and original renderer. Analyze
larger same-quality stage costs before another phone candidate; require
actual physical ARM GPU comparison for any device performance/power
claim.
