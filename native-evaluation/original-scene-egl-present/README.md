# Explicit EGL default-color copy + swap feasibility (source-only)

**Actual host pbuffer feasibility, not physical display presentation, Android
UI/initializer, production APK or a second engine.** The frozen reviewed
`original-scene-front-blit` and recursively pinned original multi-Y
`SceneService`/Presenter/Owner3D/controller are unchanged. Generated scratch
copy appends only `default-present.rs` and `service-present.rs`. Existing
private same-size color+depth blit and original offscreen rendering paths are
unchanged. This adds a separate explicit default framebuffer **color-only**
operation, with one actual `eglSwapBuffers` call only after complete checked
copy. No new private target allocation, geometry/admission/quality reduction,
scaling, protected assets or automatic renderer selection.

## Narrow actual EGL contract

- Caller owns explicit EGL context/draw surface lifetime and a fresh
  `CopyContext` bound when `SceneService::new_presentable` creates Presenter.
  `acquire_default_surface(&ctx,expected)` observes actual current EGL display,
  context, **same** current draw and read surface (non-null, split read/draw
  intentionally unsupported). Accepts no externally supplied arbitrary EGL
  handles or framebuffer names. It creates an opaque `DefaultSurface` lease,
  unique process-local generation token bound to original presenter + caller
  context + actual observed `(display,context,draw,read)` and dimensions.
  Caller owns actual EGLSurface (not transferred to helper), explicit lease
  retirement is metadata only and never destroys external EGL objects. One
  route per known actual surface/context lifetime, retire before external
  destruction/resize/recreate. Fresh caller lifetime and route tokens on
  known actual lifecycle changes; EGL recycled pointer values cannot prove
  lifetime if caller violates contract. This is a single cooperative EGL
  thread/lifecycle; no arbitrary external same-context resource mutation
  security claim.
- Explicit `expected:Surface` must match original verified front dimensions,
  `eglQuerySurface(EGL_WIDTH/EGL_HEIGHT)` actual exact width/height. The
  observed current surface EGL_CONFIG_ID equals actual context EGL_CONFIG_ID
  (conservative narrower than arbitrary compatible configs); query exact
  config via `eglChooseConfig(EGL_CONFIG_ID)` and `eglGetConfigAttrib` actual
  values. Requires non-single-buffer BACK_BUFFER, RGB color type, 32-bit
  RGBA8 (8 bits each), **zero** depth/stencil/sample buffers/MSAA. Separately
  bind actual current default GL FBO and verify complete, GL_BACK attachment
  type FRAMEBUFFER_DEFAULT, color encoding linear, component type unsigned
  normalized, RGBA8 bits and actual GL red/green/blue/alpha/depth/stencil/
  sample counts. No bypass based on EGL config alone, no color conversion,
  format substitution or scaling. Actual default read/draw buffers GL_BACK or
  GL_NONE only; canonical back routing used for copy and restored. These are
  deliberately narrow experimentally proved assumptions, not all compatible
  Android configs; unsupported default RGB565/alpha-less, depth/stencil,
  multisample, sRGB or ambiguous configs rejected, no quality fallback.
- `present_default(&ctx,front_token,&mut route,route.token())` checks latest
  exact complete current original front (owner/epoch/revision/draw sequence,
  no failed latest draw, healthy Presenter, same actual caller EGL lifetime)
  and exact route presenter/context/surface generation/current pointer and
  dimensions again. On committed scene/pose change prior receipt stale; new
  draw required. Old complete committed front may still transfer if actual
  pending stage did not advance committed scene. Legacy service not bound
  to copying cannot use it. Closed/faulted/foreign/stale/size/config refusal
  no GL write or `eglSwapBuffers`. Same actual known surface size/config
  mismatch retires lease, caller explicitly chooses new valid route (no
  automatic resolution reduction/resize/substitution).
- Bind source private original front as READ framebuffer, default actual
  current DRAW FBO=0. Validate source actual immutable original attachments
  as previous reviewed private copy (real names/type/level/bits/complete).
  Set private source read COLOR_ATTACHMENT0, default draw GL_BACK, disable
  scissor/dither so full target color covered. Exact same-size
  `glBlitFramebuffer(0,0,w,h,0,0,w,h,COLOR_BUFFER_BIT,GL_NEAREST)` **color-only**;
  no depth copy, default requires no depth. Actual `glFinish` then GL error
  check. Restore default's previous read/draw routing GL_BACK/GL_NONE and
  caller actual prior read/draw bindings, current-unit texture binding,
  scissor/dither enables (rect untouched). No program/matrix/viewport/depth
  write change or readback in non-fault API. Original private full front
  (color+depth) never written. Test-only one-shot pre-swap RGBA8 capture
  explicitly normalizes/restores PBO/pack row length/skip/alignment to avoid
  unsafe caller pixel pack redirects; absent in normal Android compile-link.
- After successful completed GL copy and restoration, **recheck** actual
  context/current draw/read surface, `eglQuerySurface` exact dimensions and
  EGL config again, then only if all success actually call
  `eglSwapBuffers(display,observed_draw_surface)` and check boolean and
  `eglGetError()==EGL_SUCCESS`. Only then publish exact `SwapReceipt` (source
  latest receipt, route id, monotonically checked accepted swap sequence,
  dimensions, named color read+write logical bytes). Counters track requests,
  actual blit/swap attempts and accepted swaps distinctly. No error/partial
  back-buffer copy can publish accepted receipt. Prior route receipt is
  historical acceptance only; `default_status` rechecks current source and
  observational actual lease dimensions/config, **not pixel preservation or
  current on-screen content**. EGL buffer contents after real window swap may
  not be preserved. EGL queries and swap are not an atomic platform resize
  lock: caller must serialize known surface lifecycle / stable size; a native
  asynchronous resize after last query is not ruled out by this proof, and
  `eglQuerySurface` describes EGL surface (not native-window compositor state).
- Actual GL/EGL/source attachment fault permanently latches previous strict
  Presenter `RetirementUncertain` and route fault, no last accepted receipt
  or next same-context draw/reset/close/present success; explicit known actual
  context retirement required. Capture previous per-thread EGL error at entry
  before successful EGL getters may overwrite it; latch only after current
  owned route/receipt checks, foreign/stale requests never swap. Accepted
  context/config/size checks re-run after copy; a detected changed surface
  retires old route, no swap receipt. Preflight logical mismatch safe refusal;
  no hidden retries or stale/default target copy. No test fault code in normal
  build.

**Integration restriction:** this is explicit caller-controlled EGL loop
semantics. Do **not** call explicit `eglSwapBuffers` inside a
`GLSurfaceView.Renderer.onDrawFrame` or framework that automatically swaps
already; that would double-swap. A custom native/Android EGL lifecycle that
owns actual swap or a separately scoped framework-owned swap API would be
required. No UI, Android system window, display or physical presentation
permission used. Khronos [EGL 1.5 specification, §3.10](https://registry.khronos.org/EGL/specs/eglspec.1.5.pdf#page=86)
explicitly distinguishes pbuffer/single-buffer swap (no display effect) from
window swap. [EGL surface/query semantics](https://registry.khronos.org/EGL/specs/eglspec.1.5.pdf#page=52)
and [GLES 3.0.6 specification, framebuffer/blit](https://registry.khronos.org/OpenGL/specs/es/3.0/es_spec_3.0.withchanges.pdf)
define dimensions, component formats, blit and state. This host result does
not prove real display scanout, color management, system compositor latency,
power or target Android driver equivalence.

## Actual exact verification

`verify-present.rs` uses actual caller-created Mesa llvmpipe EGL pbuffers and
verified original 3D scene fronts, 160×120 and explicit 257×193. **20 actual
accepted `eglSwapBuffers` calls**, actual pre-swap whole RGBA8 **414,401 pixels**
exact vs private verified source; original full source RGBA8 + quantized D24
unchanged after transfer, normal-route independent flat reference parity.
No default depth copy (actual config depth0/stencil0). GL caller prior
independent read/draw FBO bindings, texture, scissor/dither, default draw and
read both deliberately GL_NONE, and test-only pack alignment/row length/
skip/PBO binding all exact restored. Source render retains full depth for
original renderer. Exact acceptance after pre-swap color parity, not display.

**58 refusal/fault checks**: latest same-scene new draw sequence, pose stale,
actual pending stage old committed vs commit new stale, recoverable failed
last draw even same scene, reset without redraw, different caller token and
presenter, foreign live context, two actual same-size pbuffers, split
actual draw/read surfaces, explicit actual differently-sized new pbuffer,
old route retirement/new token, actual context destroy/recreate with old Rust
metadata retained (known retirement not simulated physical GPU reset), source
attachment tamper, actual GL errors before and after blit, actual preexisting
EGL bad-surface error, and test-only **real `eglSwapBuffers` failure with
EGL_NO_SURFACE** after successful GL copy. All assert no false swap receipt /
no actual swap attempt before successful GL copy; forced EGL error counts
actual failed call but no accepted receipt, permanently latched strict
retirement. Three actual incompatible EGL configs (RGB565, D24/stencil8,
4-sample MSAA) explicitly rejected before copy. No system window or permission.

Normal non-fault Android ARM64 API29 cross-link exact generated source,
Rust1.97 / NDK r27c, four PT_LOAD p_align0x4000, real EGL swap/query/config/
current surface and GLES3 blit/finish/draw imports. Single private
`opencore_scene_default_swap_probe` export SHA256
`3459e782ccc9dab1db3cacf738e4712f1e650d3b1513d5fc438df4ac7fc894d7`.
Cross-link only, no Android execution or actual display.

Frozen previous tests recompiled against extended Presenter from fresh generator:
`private-blit-regression.txt` byte-identical original 21 exact offscreen copy /
59 refusals; `base-regression.json` byte-identical original 9 frames/policy,
326 actual shared-controller steps and original aggregate memory/retirement
counters. No normal base source behavioral changes.

## Named logical color traffic and actual host cost

Source original two RGBA8+D24 targets = pixels×16 conservative logical backing.
Default surface color store already belongs to caller EGL platform; one
logical RGBA8 color image is pixels×4, **not an additional allocation by this
helper** or actual swapchain size. One same-size color copy reads source and
writes destination = pixels×8 logical byte references (no depth transfer),
not measured physical bandwidth/VRAM/RSS/PSS/driver padding. No private
additional offscreen target (contrast previous separate caller-owned RGBA+D24
private copy); external EGL may own multiple stores, unknown. Test-only
readback buffer not part ordinary path. No automatic resolution reduction.

| explicit pbuffer | source two attachments | logical default color image | color read+write per copy |
|---|---:|---:|---:|
|160×120|307,200 B|76,800 B|153,600 B|
|320×240|1,228,800 B|307,200 B|614,400 B|
|512×512|4,194,304 B|1,048,576 B|2,097,152 B|

Dot cloud x86_64 Mesa llvmpipe software renderer, Rust opt3/codegen1, 2 Mesa
workers inheriting logical CPU6 then CPU7 affinity. Actual exact queried
RGBA8/no-depth/no-MSAA live pbuffers at three explicit dimensions. 72 balanced
AB/BA timing pairs /144 raw rows, 32 calls per sample, **2,304 actual accepted
validated copy+swap transactions** and 2,304 swap-only control calls. Control
A `glFinish` + actual `eglSwapBuffers` + error check (pbuffer no display
operation), B complete validated current front → default color-only copy +
`glFinish` + restore + actual EGL revalidation + `eglSwapBuffers` + success
receipt. **Unequal work, not a rendering speedup comparison**; report absolute
B cost and paired extra vs control. Actual front drawn once, equal fixed
source within each size, no new geometry or caller target allocation timed.
Test-only one-shot pre-swap readback outside measured region at setup and
extra checked swap after each pair (72 group-end exact color checks,
8,595,456 pixels, same source full RGBA+D24 stable; not every timed pixel
captured). Timed path still compiled cfg service_fault for test capture
but capture flag false. No real driver/display/present cadence; pbuffer swap
by spec has no display effect. Current thread CPU and completed wall with
Mesa workers/noisy shared host, individual sample-average min/max retained.

| resolution | median current-thread CPU6/7 | median complete wall CPU6/7 | paired extra wall above empty swap control CPU6/7 |
|---|---:|---:|---:|
|160×120|106.643 / 85.483 µs|451.039 / 494.259 µs|424.167 / 493.738 µs|
|320×240|308.597 / 143.554 µs|1,753.665 / 1,487.757 µs|1,751.751 / 1,487.141 µs|
|512×512|379.602 / 312.452 µs|5,382.301 / 4,836.521 µs|5,381.524 / 4,835.814 µs|

Actual 512² worst sample-average ~6.02/5.68ms completed on CPU6/7, significant
vs many real-time frame budgets; don't extrapolate to physical Android GPU.
Differences include actual Mesa software default-buffer path, GL completion,
validation and restore/recheck; contributions not isolated. Prior private
color+depth blit probe's lower measured times on different private targets
cannot be directly attributed to depth/color payload or assumed here. Pbuffer
swap-only ~0.4–0.8µs, no actual display. No P99/device frame duration claim
from these samples. No recommendation to reduce resolution: future actual
explicit EGL presentation and fence/latency thermals need real-device data.

**Decision:** feasible exact same-size linear RGBA8 default-color transaction
and real EGL success gate under host pbuffer/exact trusted lifecycle narrow
contract; not production display proof, not a performance default or existing
GLSurfaceView integration. Native combined adapter can use this separately
reviewed candidate with explicit route ownership. No production source/APK
changes, physical Android/window test still required.

Reproduce fresh:

```sh
RUSTC=/path/to/rustc CPU=6 ./run.sh /tmp/new-present6
RUSTC=/path/to/rustc CPU=7 ./run.sh /tmp/new-present7
# Copy host.csv into matching results/host-cpu{6,7}.csv.
python3 summarize.py results > results/summary.csv
RUSTC=/path/to/rustc NDK_LLVM=/path/to/ndk/llvm/bin ./run-arm.sh /tmp/new-present-arm
```
