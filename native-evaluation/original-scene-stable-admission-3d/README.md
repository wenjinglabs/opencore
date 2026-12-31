# Explicit stable-window cache admission (isolated 3D service experiment)

The sustained original 3D host stress showed 48 actual renderer mode changes at the 1 MiB
cache cap. This experiment investigates reducing that churn **without increasing any budget or
changing geometry, quality, controller, renderer or completion semantics**. It is a source-only
child of the exact frozen `original-scene-service-3d` and `original-scene-stress-3d` studies,
not a production change, Android/JNI integration or Minecraft/Java-mod compatibility claim.

## Policy

The ordinary constructor and explicit `Admission::Immediate` remain the original policy.
The only candidate constructor is explicit `new_with_admission(..., Admission::Stable3)`
in an isolated generated source copy. Added fixed inline history stores one exact
`(owner_id, epoch, Frame)` key and a saturating count 0..3. No heap allocation, wall-time
heuristic, hidden auto configuration, learned approximation, global position float,
quality degradation or staged-data authority.

- Until three successful **Ready** draws with the same exact committed key, use the existing
  bounded diagnostic path. The fourth eligible draw may admit the cache.
- A changed committed key first uses diagnostic again; a failed/attempted draw cannot earn
  credit. Credit is only written after actual complete backend finish and publishing the new front.
- Pending draws show the old committed scene. They do not earn new credit and cannot promote
  diagnostic to cache; an already admitted exact old-key cache may continue.
- Explicit renderer reset clears history. Original fail-closed/retirement-uncertain behavior is
  unchanged, no retry after ambiguous GL cleanup.
- Every draw still performs the existing exact geometry proof and the original selected
  renderer checks. At actual cache admission the original complete proof, CPU budget and
  conservative logical old+incoming GPU cap are applied unmodified. If the cache does not fit,
  stay diagnostic; if proof or diagnostic budget fails, refuse. No automatic widening.

The generated Immediate variant carries the same fixed inline history field overhead as Stable3,
so the experiment compares admission behavior in the same compiled artifact. The original
repository service source and native bridge are untouched.

## Reproduce

Generate in a new exclusive output directory. The generator checks exact frozen stress and
service files, then uses checked one-occurrence splices in fresh generated copies. The pure
history tests can run without GLES; the stress harness runs actual Mesa GLES with the same
strict independent reference and offscreen receipt contract as the frozen sustained stress.

```sh
python3 launcher-core/native-evaluation/original-scene-stable-admission-3d/prepare.py "$OUT"
rustc --edition=2024 -O --test launcher-core/native-evaluation/original-scene-stable-admission-3d/admission.rs -o "$OUT/admission-tests"
"$OUT/admission-tests"
rustc --edition=2024 -O --cfg service_fault "$OUT/stress.rs" \
  -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$OUT/stress"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true \
  "$OUT/stress" > "$OUT/forward.jsonl" 2> "$OUT/forward-renderer.log"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true \
  "$OUT/stress" --reverse > "$OUT/reverse.jsonl" 2> "$OUT/reverse-renderer.log"
python3 -B launcher-core/native-evaluation/original-scene-stable-admission-3d/analyze.py \
  "$OUT/forward.jsonl" "$OUT/reverse.jsonl" > "$OUT/summary.json"
```

Results contain raw bounded per-draw observations, strict derived summary and actual Mesa
renderer identity. Analyzer reuses the exact frozen schedule/strict integer/row utilities and
validates new policy order, complete route counts, every frame's epoch/revision/sequence,
probation, mode counters, same-epoch live memory, all CPU/wall sums, caps, exact end marker.
Five tests include 20 synthetic malformed field/credit/counter/receipt mutations, duplicate
escaped keys, partial/duplicate rows and body cap rejection. Pure history 2/2 tests cover exact
threshold/reset and 20,000 independent deterministic events with ignored pending/failure.

## Actual correctness

Each of two opposite orders runs the exact same four authored configurations: Immediate1MiB,
Stable3 1MiB, Immediate512KiB, Stable3 512KiB. Nominal 60Hz fixed-step route through positive,
negative and near-extreme signed coordinates with six actual stair ascents, 48 successful
explicit XYZ shifts, five far teleports, 3600 movement ticks. Exact same scene poses compare
bitwise at all 3600 ticks and 289 completed current offscreen frames among all four configurations,
including shifted and restored states. Each frame compares exact RGBA8 and quantized D24 bytes
against independent flat global-cell adjacency renderer. **5,548,800 pixel positions per route**
and 3,981,312 exact committed cells, prior state held across all 78 hostile refusals / 30 pending /
53 stale checks per route. Extra original retirement/cap proof remains active.

Dedicated actual policy gates: 39 draw attempts / 33 complete / 6 failed, checked against
actual renderer counters across four contexts. Two initial Ready draws + five pending old-world
draws do not trigger admission until third Ready completes and fourth Ready begins; already
admitted cache can show the exact unchanged committed scene during pending. New window starts
probation. Real pre-render failure + explicit reset clears history; subsequent three Ready
diagnostic draws then cache. Low exact cap remains diagnostic through 12 valid draws. Deliberately
insufficient geometry proof rejects five attempts with no front or completion. No actual
ambiguous GL error is converted into retry or successful front.

## Named memory and work (exact in both orders)

All caps unchanged, no automatic broadening:
- Owner 319,668-byte proposal, 39 slots, two jobs; observed 311,416 reserved bytes +2,232
  metadata peak; 147,456 bytes committed and no live job/staged bytes at ready boundaries.
- Separate exact proof scratch393,216 + inline proof8,104; double offscreen
  attachments307,200 logical bytes.
- 1 MiB named cache CPU402,112 / logical GPU old+incoming917,424 peak; diagnostic CPU196,608 /
  logical GPU old+incoming267,264.
- 512 KiB cache CPU/GPU0; diagnostic same exact peaks. Rust requested retained and draw-window
  peak minus fixed harness baseline are 550,800/944,016 B at 1 MiB and 345,984/739,200 B at
  512 KiB for either policy. Fixed all-Rust test baseline534,114 B. Same-epoch same-mode requested
  live counts exact in 235 Immediate and 223 Stable3 1 MiB pairs (235 either low); close/drop
  returns exact baseline. Net successful realloc requested sizes, not internal physical transient,
  C Mesa, GPU physical, stack, allocator metadata, fragmentation or RSS.

| work per 289 complete offscreen frames | 1 MiB Immediate | 1 MiB Stable3 | either 512 KiB |
|---|---:|---:|---:|
| cache / diagnostic | 155 / 134 | 187 / 102 | 0 / 289 |
| actual native renderer selections (incl initial) | 49 | 24 | 1 |
| actual changes after initial | 48 | 23 | 0 |
| section draws | 5202 | 5202 | 5202 |
| cache hits | 2340 | 3150 | 0 |
| rebuilds | 2862 | 2052 | 5202 |
| upload bytes | 145,221,984 | 105,558,336 | 261,835,488 |

The 1 MiB candidate reduced observed actual mode changes by 25/48 (52.1%), rebuilds by
810/2862 (28.3%), uploaded bytes by 39,663,648/145,221,984 (27.3%), and increased cache hits.
Although admission is delayed, more later completed frames use cache: this exact route's rapid
changes previously forced conservative old-cache+incoming fallback. The stable route's first
changed-key diagnostic period releases old cache before later admission; no broader cap, eviction
assumption or quality change. Same 512 KiB work and modes: no evidence of a low-cap benefit.

## Host timing observation by matching order

Process CPU includes Mesa worker threads; monotonic wall around actual successful service
draw (including GL finish/receipt), no reference readback/assertion time, no device FPS or
physical GPU/power. Complete 289 samples of each configuration per order, no pacing thermal
or exclusive machine reservation.

| cap / policy | forward CPU total | forward wall | reverse CPU total | reverse wall |
|---|---:|---:|---:|---:|
| 1 MiB Immediate | 2.702 s | 2.766 s | 2.671 s | 2.758 s |
| 1 MiB Stable3 | 1.480 s | 1.486 s | 1.747 s | 1.721 s |
| 512 KiB Immediate | 0.989 s | 1.073 s | 0.993 s | 1.000 s |
| 512 KiB Stable3 | 0.846 s | 0.913 s | 1.342 s | 1.454 s |

The route groups in raw-derived summary overlap deliberately; not additive categories:
54 first-draw-of-epoch cold frames; 66 draws in short epochs with ≤3 completed draws
(rapid); 187 draws with ≥3 earlier same-epoch completed draws (steady/eligible). 1 MiB
candidate process CPU reduces rapid group 1.612→0.487 s / 1.630→0.506 s in both orders
and cold group 2.211→0.664 / 2.197→0.756 s, but steady/eligible group worsens
0.405→0.667 / 0.386→0.835 s (includes candidate later cache promotion costs).
Initial/mode-change draw group CPU 2.193→0.938 / 2.177→1.089 s. Raw summary also records
full-cache-hit/same-epoch groups, CPU/wall nearest-rank P50/P95/max, and exact 15/30/60 logical
second checkpoints. Full route high candidate wall P95 45.76→36.59 ms / 44.38→39.64 ms.

**Decision: keep Stable3 as explicit opt-in experimental candidate only.** On this shift-heavy
synthetic host route the lower churn and traffic are exact and high-cap observed time improves
in both orders; steady group regresses and low cap timing changes sign while exact work is
identical. Two order reversals cannot establish causal/p99/mobile speed. Do not install, change
production defaults, widen budget, infer universal best threshold, or claim displayed FPS.
A later study should test long stable and independent mobility/real phone thermal workloads.

ARM64 Android API29 complete test executable cross-links (NDK r27c, Rust1.97),
AArch64 ELF four 16 KiB PT_LOAD, actual libGLESv3/libEGL/libc/libm/libdl dependency;
SHA256 aa3226478ee354b9a9a0d895ea311d1cc467009e69db62d16818a061d7351b25.
Cross-link only, no ARM device or shipping fault hooks.
