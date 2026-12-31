# Full original multi-Y renderer + local-ring end-to-end study

**Result: no measured complete-path performance benefit; reject automatic
or production integration on this evidence.** The earlier isolated exact
local geometry ring demonstrated a modest CPU-only control/lookup gain.
This study validates it through actual original multi-Y scene,
actual renderer and original explicit default-color transfer, but that
small scene gain is dominated by rendering and transfer/noise. Existing
frozen local-ring, original renderer, native scene, 0.21 Activity and
Android EGL-owner implementation untouched. Source-only opt-in study,
no hidden UI/default switch, APK, game/save/user data or Java/Minecraft
compatibility claim. **No GLES fence speed candidate** carried forward.

## Exact source and route

Pinned generator runs existing approved explicit default EGL generator
for baseline + existing approved section-pose-local-ring generator in
a new scratch subtree. Adds previously reviewed exact local ring/budget
helpers, previous generated RingSession and RingOriginalSession, and
original diagnostic ray accessor. Same exact signed owner/frame binding,
fixed local bounds, actual hot slot key check, live raw cells (unknown
remains barrier), no cached data/pointers, map init and refresh only after
successful committed-window shift. Same original static controller,
movement/collision/standing/gravity/contact-bisection and DDA math.
Actual source owner/planner/MCC1, scene proof and renderer mesh/material
modules shared. Existing committed-only scene_view copied verbatim except
RingWindowSession type name, same exact local anchor and projection and
clear-body gate. To avoid changes to baseline, duplicate actual presenter
and service namespace mechanically with only RingOriginalSession alias
and module names; shared mesh/cache/GL logic and original complete private
target glFinish/receipt and actual default transfer glFinish/color blit/
EGL swap unchanged. No new rendering policy, texture or queue, no
different graphics algorithm, no cache bypass, no lower resolution.
Study binary contains both implementations for comparison, no claim about
shipping binary duplication or code size.

One caller-owned surfaceless EGL pbuffer/context at a time; actual
baseline and ring constructing their own exact scoped scene/presenter and
explicit CopyContext lifetimes, tokens are different Rust namespaces and
own ID checked. Sequential alternating arms, not parallel draw or competing
EGL owners. Original main scene is **read-only**; diagnostic rays expose
exact existing DDA result only for this study, not new gameplay edit
function or ordinary scene render hook. Prior local-ring actual stamped
owner edits independently validated; full integration verifies unchanged
committed data/stamps while moving/retaining/transitioning.

## Actual exact full validation

Final `results/verify.txt`: actual Mesa llvmpipe original scene through
both logical routes:
- 27 paired complete frames /54 accepted actual pbuffer swaps across
  sizes160×120,257×193,512×512 and actual diagnostic/float-cache modes.
  **2,978,505 exact paired pixels** of actual RGBA8 and sampled D24,
  actual pre-swap default RGBA8 compared to same private front in both
  arms; private complete front unchanged after transfer. Own owner ID
  remains distinct and exact; receipt sequence, owner epoch, scene rev,
  mode, sections, draw/cache/rebuild/upload counts and swap receipt
  scope all equal. Same exact owner metadata/payload and renderer
  named memory accounting.
- Signed actual negative X/Z/Y initial scene,9 committed transitions:
  overlapping XYZ shift/reverse and far signed teleport near bounded
  ±30m, exact local position/global f64 pose and projection float bits
  and epochs/revisions, actual owner frame/stage. 36 pending/stale
  refusals, old committed scene/front still valid pending, invalid old
  front token after commit, then render correct new scene.
- 20 controlled steps/looks per configuration, actual jumps,360
  read-only diagnostic axis rays exact, rendered checkpoints all
  compared. Previously reviewed geometry map 96 inline bytes, exact
  WindowSession and SceneService size increase96 each (same contained
  map, not extra copies).

36 Rust tests PASS; unchanged existing actual default route regression passes
20 actual pbuffer successful swaps/414,401 exact preswap RGBA pixels and58
refusal/fault checks plus3 incompatible actual EGL configs. Independent
source and paired evidence validation reported separately.
Actual Android ARM64 normal GLES3/EGL API29 cross-link with real
glFinish/glBlitFramebuffer/eglSwapBuffers imports, four PT_LOAD all
16KiB aligned. Compile/link-only, no EGL call or device execution,
no physical screen confirmation.

## Actual complete performance measurement

**Full equal-work host operation**, not frame pacing or game FPS.
Two fixed sizes160×120 and512²; actual diagnostic streaming mesh
and admitted float-cache mode under identical budget. Three profiles:
static (no controls/rays, still actual renderer draw + complete front +
verified swap every sample), mixed (look + step/jump + two read-only
rays per frame), contact (step/jump near boundary + two read-only rays,
no look). Authored deterministic original signed seed41 scene, fixed
route, no chunk/window moves in timing (actual shift and teleport
correctness exercised separately). No automatic visual quality switch.
Actual warm owner/proof/render cache and initial frame built outside
timing; two paths each have own same scene+payload+renderer state.
Renderer receipt exact in every measured frame; actual own owner ID,
scene pose/global and diagnostics digest per frame identical, phase
work/counters and accepted swap always equal. Baseline vs ring final
frame pixels RGBA8+D24 + actual pre-swap default color exact
**after every AB group** outside timing (not readback every measured
frame; full validation above also separately compares selected frames).
Additional post-group capture/swap not counted in timed frames.

Rust1.97 -O -Ccodegen-units=1, x86_64 Dot cloud llvmpipe LLVM19.1.7
host software rendering, LP_NUM_THREADS=2, affinities5/8 sequential.
8 balanced AB/BA groups ×6 measured frames/arm per viewport/mode/
profile/affinity; **2304 timed complete host frame operations and real
accepted pbuffer swaps**, 1152 each,192 AB pairs,48 frame samples per
arm per exact case/affinity. Per-frame thread CPU and monotonic wall
for scene work (controls + exact diagnostic rays/pose digests),
actual draw including scene_view proof, actual existing verified
default transfer/swap including front token/status, and total
(initial phase boundary through accepted swap; extra timing overhead
included). No readback/extra post-group capture timed. Baseline and
candidate same phase instrumentation.

Exact timed operation totals **per arm**:
1152 accepted complete fronts/swaps,576 steps,384 looks,192 jumps,
1536 original diagnostic rays,720 hits,20,736 actual section/draw
count (18/frame),10,368 cache hits,10,368 diagnostic rebuilds and
530,260,992 declared actual upload bytes. Static path actually redraws
every frame; no frame reuse or bypass. Same exact owner/renderer
retained bytes, see below.

### Phase results

Paired median percent change (ring/direct per 6-frame group; negative
faster). All phases CPU/wall in summary; selected total:

| Resolution/mode/profile | Scene CPU5 / CPU8 | Total CPU5 / CPU8 | Total wall5 / wall8 |
|---|---:|---:|---:|
| 160 diag static | +9.5 / +20.1% | +19.0 / −10.1% | +6.9 / −8.3% |
| 160 diag mixed | −5.1 / −14.0% | −0.7 / −0.4% | +6.1 / −0.5% |
| 160 diag contact | −5.8 / −1.3% | −3.5 / +17.3% | −2.5 / +14.7% |
| 160 cache static | +2.0 / +15.8% | −6.6 / +1.4% | +1.2 / +4.8% |
| 160 cache mixed | −9.5 / −10.0% | +5.1 / +3.3% | +7.4 / −3.3% |
| 160 cache contact | −4.8 / −4.3% | +7.1 / +4.3% | +8.8 / +8.1% |
| 512 diag static | +15.3 / +10.9% | −8.6 / −5.8% | −8.1 / −2.9% |
| 512 diag mixed | −9.7 / −17.4% | −3.6 / +10.3% | −3.0 / +2.8% |
| 512 diag contact | −2.8 / −0.4% | +10.9 / −15.3% | +1.2 / −4.5% |
| 512 cache static | +16.0 / +19.5% | −5.5 / +4.2% | −7.3 / +1.6% |
| **512 cache mixed** | **−10.0 / −10.6%** | **+19.2 / +9.1%** | **−4.5 / +8.7%** |
| 512 cache contact | −6.0 / −0.9% | −19.3 / +8.1% | −11.0 / +4.4% |

At512 cache mixed, absolute CPU median times per measured operation
(6-frame total median divided by6):
- Scene controls + diagnostic CPU5 **4.44→4.07µs**, CPU8 4.58→4.53µs;
  paired wins8/8 and6/8, actual scene benefit tiny absolute.
- Actual draw CPU5 1.510→1.882ms, CPU8 1.785→2.054ms.
- Actual verified default transfer/swap CPU5 0.148→0.134ms,
  CPU8 0.201→0.209ms.
- **Full CPU**1.649→2.040ms /2.016→2.240ms,
  full wall8.242→7.944ms /9.214→9.603ms.
  Only2/8 CPU pairs win per affinity; actual scene phase saving
  smaller by orders of magnitude than GL path variation. Apparent
  draw/swap differences not attributable to changed renderer algorithm;
  same code and exact work. Paired ratio median vs ratio of medians
  may differ. Static control has no gameplay requests, retains clock/
  digest overhead and clear-body proof inside actual draw, not scene
  optimization. Negative controls and noisy tails kept.

### Full frame-operation P95/P99

Nearest-rank percentiles of **48 individual measured host complete
operation samples** per arm/case/affinity, not sums-of-group means
and not physical presentation. P99 = max48 (small sample). CPU and
wall tails in summary (96 arm/clock sets). Selected wall values ms,
baseline P95/P99 → ring P95/P99:

| Route | CPU5 pinned | CPU8 pinned |
|---|---:|---:|
| 160 cache mixed | 4.02/8.48 → 4.37/5.43 | 4.54/5.31 → 4.84/6.22 |
| 512 diag mixed | 12.50/15.05 → 12.88/13.89 | 37.53/77.36 → 31.64/82.69 |
| 512 cache mixed | 16.18/58.19 → 10.09/14.52 | 12.17/12.60 → 14.53/39.74 |
| 512 cache contact | 8.15/11.22 → 8.08/11.94 | 8.85/16.95 → 15.62/25.17 |
| 512 cache static | 10.04/15.70 → 12.47/15.67 | 13.73/15.27 → 15.62/92.48 |

Large variation/outliers retained, not filtered or claimed GPU/
physical display P99. Raw every timed frame and exact post-pair pixel
digest in `results/host{5,8}.csv`, `summary.json` all192 paired phase
CPU/wall stats incl max/ties/wins and96 host frame tail sets. No
higher whole path performance conclusion.

### Memory and allocation

Actual fixed current owner18 dense sections payload147,456 bytes,
current named metadata1,440 bytes in timed routes, both identical.
Renderer named CPU196,608B diagnostic/402,112B cache; named GPU logical
live3,744B diag /920,592B cache, identical. Actual private target pair
RGBA8+D24 logical307,200B at160×120 /4,194,304B at512², unchanged.
Actual default color transfer logical8 B/pixel read/write, not measured
DRAM traffic. Additional map96 inline bytes, same Session and full
Service size difference96, not three allocations or copies.

Separate actual Rust thread-local requested allocation probe on warm
160×120 full path, both modes and all3 profiles: **12 records ×6
frames**, both implementations zero Rust alloc/realloc/free and
requested net/peak-delta beyond warm preallocated owner/renderer.
Previous isolated map build zero heap. No startup/streaming allocation
claim, GL driver C heap/allocator overhead/physical GPU/VRAM/RSS not
measured.

**Decision:** keep existing full renderer/default path unchanged. CPU
local-ring candidate remains prior source-level optional isolated
optimization, but full path observed regressions/tails mean no
end-to-end/default recommendation or claim it increases Android FPS.
Next work should target measured rendering/draw/transfer or actual
mobile GPU bottlenecks rather than advertise local lookup microbench.

## Reproduce

Fresh scratch only, pinned original generation chain:

```sh
B=/tmp/original-scene-ring-study
python3 prepare.py "$B"
RUSTC=rustc
flags="--edition=2024 -Awarnings -O -Ccodegen-units=1 --cfg service_fault"
link="-Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1"
"$RUSTC" $flags "$B/verify-ring.rs" $link -o "$B/verify"
"$RUSTC" $flags --test "$B/verify-ring.rs" $link -o "$B/tests"
"$RUSTC" $flags "$B/bench-ring.rs" $link -o "$B/bench"
"$RUSTC" --edition=2024 -Awarnings -O -Ccodegen-units=1 "$B/alloc-ring.rs" $link -o "$B/alloc"
"$RUSTC" $flags "$B/verify-present.rs" $link -o "$B/baseline"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
"$B/verify"; "$B/tests" --test-threads=1; "$B/baseline"
taskset -c 5 "$B/bench" > "$B/host5.csv"
taskset -c 8 "$B/bench" > "$B/host8.csv"
taskset -c 5 "$B/alloc" > "$B/alloc.csv"
```

Android API29 ARM64 link-only (no execution, exported probe only keeps
actual checked source methods during link, not runtime UI entry):

```sh
"$RUSTC" --edition=2024 -Awarnings -O -Ccodegen-units=1 \
 --target aarch64-linux-android --crate-type staticlib "$B/arm-ring.rs" -o "$B/libscenering.a"
printf '{ global: opencore_scene_ring_link_probe; local: *; };\n' > "$B/probe.map"
"$NDK_LLVM/aarch64-linux-android29-clang" -shared \
 -Wl,-u,opencore_scene_ring_link_probe -Wl,--no-undefined,-z,max-page-size=16384 \
 -Wl,--version-script="$B/probe.map" "$B/libscenering.a" -lGLESv3 -lEGL -ldl -llog -lm -o "$B/libscenering.so"
"$NDK_LLVM/llvm-readelf" -h -l "$B/libscenering.so"
```

Choose available affinity IDs; measured other hardware/load not same
result. `python3 summarize.py` validates checked-in raw pairs and
all phase/tail values. Source pins in `results/source-inputs.sha256`.
No binaries or external assets committed.
