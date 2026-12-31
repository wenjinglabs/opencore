# Actual optional single-in-flight GLES completion fence study

**Result: reject as a performance/default change.** Correctness-first
isolated source experiment; actual Mesa llvmpipe pbuffer results prove
a narrow completion/retirement transaction, but **complete CPU and wall
time do not show repeatable benefit**. Existing owned Android EGL renderer,
0.21 Activity, actual original-scene presenter and explicit default transfer
source remain untouched; no APK or production change. No new EGL context
owner/Android thread/lifecycle, real device/display, GPU utilization/FPS,
power, or external Minecraft/Java/foreign asset claim.

## Actual path and scope

`prepare.py` pins exact original presenter + previously approved explicit
default EGL presentation and actual scene/mesh/owner generation chain.
It extracts and duplicates frozen actual `draw_inner` in scratch as
`submit_draw_inner`, replacing only final synchronous
`Targets::finish_back` and front publication with unpromoted
(back, exact Receipt). Actual geometry proof, renderer choice/cache,
render work, budget, fault checks, exact owner/epoch/scene revision and
sequence remain original real baseline. Original `draw` remains
synchronous comparator. Actual `present_default` continues unchanged:
complete/current private-front authority, actual default-color blit,
its own original glFinish, route/lifetime/config/size checks and actual
EGL swap. Only **private offscreen completion proof** changes.

`FenceScene` wraps existing SceneService + existing DefaultSurface lease.
Caller owns **single exact EGL context/surface lifetime and owner
thread**. No normal raw GL target/sync names exposed; non-Send gate. One
in-flight back **per this wrapper**, no global registry across unrelated
caller-created contexts/presenters. Do not drop/replace pending/uncertain
service and allocate another in same old lifetime as timeout workaround:
only actual external caller-known retirement/context destruction permits
fresh lifetime. Existing EGL owner is sole authority; experiment does
not enforce foreign caller destruction or Android lifetime.

- Submit rejects pending owner transition, pending fence, wrong exact
  context/route/lifetime/size/config/fault. Opaque ticket includes
  presenter/context generation, monotonic checked attempt and candidate
  front sequence (attempt cannot be reused on discard). Real draw
  targets inactive private back. Old front/index/receipt untouched.
  Pending record retained before actual glFenceSync
  (GL_SYNC_GPU_COMMANDS_COMPLETE,0); require non-null actual sync + GL
  check + explicit glFlush + GL check. Failure leaves back pending/
  uncertain even if no usable sync name; no forged complete receipt.
- Poll exact stored ticket/context/presenter/surface/actual EGL
  display/read/draw/config/size. One bounded requested wait
  0..2,000,000ns, flags0 after flush. Bound does not guarantee wall
  duration (driver/scheduling). Actual GL_TIMEOUT_EXPIRED plus no GL
  error leaves pending/back and old complete front, never new draw.
  GL_ALREADY_SIGNALED or GL_CONDITION_SATISFIED plus GL check are sole
  successful statuses. Delete actual sync once, GL check, exact
  owner/context/actual route/back/sequence checks. Unexpected status,
  WAIT_FAILED, GL error or ambiguous deletion latches retirement
  uncertainty; never retry deletion or publish. Capture eglGetError
  **before** getters can erase prior thread EGL error, latch only exact
  owned route (submit: copy fault/no work, pending poll: uncertainty
  retaining sync/back); wrong/stale/foreign route refusal no latch of
  unrelated context. Check route again after deletion.
- Only if exact submitted scope still current, promote completed back
  and advance complete sequence once. Otherwise discard **after signal
  and deletion**, no front promotion/sequence advance. CPU-only
  original look/step allowed pending (no GPU/owner transition, scene
  revision can stale submitted frame); discard(ticket) marks cancel or
  pause intent without releasing pending resources. New draw/transfer/
  present, reset, close, owner shift/stage/commit/cancel blocked pending.
  Wrong token/context/surface/resize retains pending until exact
  original route restored; uncertain cannot close/reset/take over.
  Old complete pixels retained, presentation blocked while pending,
  stale or faulted. No automatic EGL recreation.
- Present only idle, existing exact front-copy authority and original
  default transfer/swap. Counters distinguish submitted, poll,
  timeout, completed, discarded, failed and preflight submit/poll
  rejections (not every wrapper call), original Presenter counters
  only promoted frames, actual swap counters only accepted calls.
  Submitted, fence-proven completion, and successful EGL swap call
  are distinct; **none is physical display presentation**.

Caller decides when to poll; host loop requests ≤2ms per wait, sleeps
100µs after timeouts, 10s test deadline between waits. No busy spin,
automatic timeout takeover or forced refresh/FPS. Actual timeout
behavior demonstrated, not synthetic success. Pure return-status
test covers WAIT_FAILED and unknown status; actual fault tests use
genuine GL/EGL errors (not fabricated invalid opaque sync pointers).

## Correctness: actual Mesa

Final `results/verify.txt`, EGL/GLES host surfaceless pbuffer, llvmpipe
LLVM19.1.7 256-bit software:
- 8 actual fence-completed private fronts, 7 actual accepted swap calls,
  including6 baseline-paired exact frames at160×120,257×193,512×512 and
  diagnostic/cache modes. **661,890 pixels** full RGBA8 + original
  quantized D24 and pre-swap actual default RGBA8 exact; source full
  front unchanged after transfer, true distinct own owner IDs, exact
  sequence/epoch/revision/mode/sections/draws/hits/rebuilds/upload
  bytes. Other two completions are fault/new lifetime controls (one no
  swap, one accepted new owner swap), not paired pixel claim.
- 6 explicit discard or actual CPU-only stale revision completions
  discarded only after signal+delete; old front/counters preserved,
  stale receipt refuses actual swap. 8 actual timeouts in final
  verification (driver timing may vary); every Pending keeps old
  front/index/receipt and no new complete/swap. Held reply/wrong
  fence/context/actual surface/resize/refusals pending.
- 61 explicit refusal checks incl genuine invalid GL enum pre-poll
  (uncertain, no wait/delete/takeover) and actual invalid EGL surface
  query at owned submit/poll entry (earlier error not erased by
  successful getters, no false promotion), explicit actual context
  destruction before new owner. Old uncertain wrapper never resumes/
  takes over in new context.
- 35 Rust tests pass (pinned original tests + wait enum). Actual
  unchanged explicit default transfer baseline regression passes
  20 real pbuffer swaps /414401 exact pre-swap RGBA pixels,58 refusal/
  fault checks and3 incompatible actual configs.

## Equal complete-path performance (negative result)

A = actual synchronous private draw completion + same independent CPU
work + existing default transfer/actual swap. B = actual private draw
submit + sync/flush + same CPU work + bounded waits/sleep/delete/promote
+ same default transfer/swap. Work0 or65,536 recurrence iterations
per frame, explicit synthetic independent work, not actual gameplay.
No camera/scene mutation while timed work outstanding; no stale
discard counted as throughput. Same actual camera revision before
pair; warm targets/proof and initialization outside timing. Actual
mode and own exact owner IDs verified. Complete receipt equality
(except distinct own IDs), input work/digests identical. Full exact
private RGBA+D24 and pre-swap default color oracle **after each pair**;
capture/supplementary verification swaps excluded from timing.

Rust1.97 -O -Ccodegen-units=1, x86_64 Dot cloud, actual Mesa software
renderer LP_NUM_THREADS=2, affinities5/8. Two sizes (160×120,512²),
both diagnostic and float-cache actual modes, two work conditions,
8 balanced AB/BA pairs per size/mode/work/affinity, 6 actual complete
frames per arm per group. 256 rows/128 pairs/**1536 actual timed
completed fronts and successful swaps** (768 each). Fenced arm970
actual polls incl202 timeouts. Full thread CPU / wall includes
submission, independent work, fence creation/poll/delete/sleep, final
checked color transfer and swap, timing overhead. Phase medians
separately recorded: A submit already synchronous proof, B submit
only submission; B submit-to-complete includes independent work.
**Only full path equal-work totals compared for benefit.**
P95 nearest rank=max8 per six-frame route sum, not display latency.

Paired median % change B/A (negative faster):

| Resolution / mode / work | CPU5 CPU | CPU8 CPU | CPU5 wall | CPU8 wall |
|---|---:|---:|---:|---:|
| 160 diagnostic / none | +6.28% | +7.81% | −0.24% | +2.34% |
| 160 diagnostic / work | +5.35% | −2.09% | +2.09% | −3.20% |
| 160 cache / none | +7.36% | −0.11% | +11.51% | +0.99% |
| 160 cache / work | +4.70% | +8.02% | +1.09% | +6.62% |
| 512 diagnostic / none | +0.20% | −4.65% | −7.00% | +2.57% |
| 512 diagnostic / work | −12.89% | −2.31% | −5.21% | +2.56% |
| 512 cache / none | +1.93% | +7.97% | +3.19% | +3.11% |
| 512 cache / work | **+17.43%** | **+27.70%** | +6.20% | −3.98% |

512 cache/work absolute CPU medians per frame2.320→2.767ms CPU5,
2.266→2.637ms CPU8; wall10.371→10.799ms and10.287→10.095ms.
Paired-ratio medians need not equal ratio of medians. Worst paired
CPU +172.93/+108.20% here, only1/8 and3/8 CPU pairs improved.
Diagnostic CPU gain not robust wall improvement (CPU8 wall +2.56%
and worst +217.31%). Both no-work/work preserve adverse cases, raw
all final records and phase/paired/worst/wins retained. Earlier
preliminary runs before reviewed EGL error gate not accepted as final
benchmark; no speed claim from earlier partial proof or submit alone.

Same two private RGBA8+D24 attachments logical307,200B at160×120
and4,194,304B at512²; no additional color/depth target or queue.
Gate named inline size296 bytes plus one actual driver sync allocation
(size/driver overhead **unknown**), not measured VRAM/RSS.
Original logical color transfer8 bytes/pixel remains (not measured
DRAM bandwidth). No vendor/mobile GPU or device energy/FPS claim.

**Decision:** no repeatable complete-path gain. Reject as performance
or production default. Retain source-only correctness experiment
for later truly useful CPU overlap on same single actual owner with
full mobile pacing/latency/power/lifecycle validation. Do not integrate
into 0.21 or replace production synchronous path.

## Reproduce

New scratch build path. Verified Rust + Mesa EGL/GLES host libs and
previous original generator source pins required.

```sh
B=/tmp/opencore-fence-study
python3 prepare.py "$B"
RUSTC=rustc
flags="--edition=2024 -Awarnings -O -Ccodegen-units=1 --cfg service_fault"
link="-Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1"
"$RUSTC" $flags "$B/verify-fence.rs" $link -o "$B/verify"
"$RUSTC" $flags --test "$B/verify-fence.rs" $link -o "$B/tests"
"$RUSTC" $flags "$B/bench-fence.rs" $link -o "$B/bench"
"$RUSTC" $flags "$B/verify-present.rs" $link -o "$B/baseline"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
"$B/verify"; "$B/tests" --test-threads=1; "$B/baseline"
taskset -c 5 "$B/bench" > "$B/host5.csv"
taskset -c 8 "$B/bench" > "$B/host8.csv"
```

Android ARM64 actual **compile/link-only** API29, four PT_LOAD
align0x4000, GLES actual fence and original default symbols resolved.
Export only references actual Rust methods to retain linker symbols;
does not create context, submit, poll, abandon or take over a service
when invoked. Never an app endpoint; no runtime execution.

```sh
"$RUSTC" --edition=2024 -Awarnings -O -Ccodegen-units=1 \
 --target aarch64-linux-android --crate-type staticlib "$B/arm-fence.rs" -o "$B/libfence.a"
printf '{ global: opencore_scene_fence_probe; local: *; };\n' > "$B/probe.map"
"$NDK_LLVM/aarch64-linux-android29-clang" -shared \
 -Wl,-u,opencore_scene_fence_probe -Wl,--no-undefined,-z,max-page-size=16384 \
 -Wl,--version-script="$B/probe.map" "$B/libfence.a" -lGLESv3 -lEGL -ldl -llog -lm -o "$B/libfence.so"
"$NDK_LLVM/llvm-readelf" -h -l "$B/libfence.so"
```

Verify frozen raw with `python3 summarize.py`; rerun other machines
with available affinity IDs (not identical performance). Source pins
and actual measurement/test/ARM evidence in results. No binaries or
external game assets committed.
