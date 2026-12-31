# Actual original 3D scene current-front offscreen blit (source-only)

**Narrow isolated source experiment for future JNI, not Android display,
SwapBuffers, a production APK or changed gameplay/render policy.** Exact frozen
`original-scene-service-3d` and its recursively pinned `SceneView`, actual
Owner3D, original controller, mesh/cache and double-offscreen presenter.
`prepare.py` only changes generated scratch copy: bind an explicit additional
caller EGL lifetime token, track whether most recent actual draw succeeded,
and add private `transfer.rs` and service façade `service-transfer.rs`. No
change to original service geometry/admission/owner/scene commit/GL completion
policy. Legacy `SceneService::new` remains no-copy and cannot silently attach
a copy context later. Only `new_presentable` binds at actual creation.

## Checked offscreen transfer contract

1. Caller creates `CopyContext` on a known current live EGL lifetime, creates
   `SceneService::new_presentable(...,&ctx)` in that same lifetime. Presenter
   additionally retains its own original unique process-local `ContextToken`.
   Caller explicitly retires old context/presenter/targets and creates a fresh
   caller token on known EGL loss/destroy/recreation. Actual EGL display and
   context and both process generations checked. No claim numeric recycled EGL
   pointers reveal a new lifetime independently of caller lifecycle; old token
   must never be reused after known retirement. `CopyContext` and owned target
   are `!Send`; no external GL thread/surface/context manipulation.
2. Caller requests a **single explicitly owned** `CopyTarget` from bound service,
   providing positive explicit `Surface` dimensions (max512×512) and per-target
   attachment byte limit. It allocates one private framebuffer and two private
   immutable GL_TEXTURE_2D storages exact RGBA8 and D24, width×height as given;
   no arbitrary external framebuffer/texture names accepted or normal exposed.
   Creation checks actual live FBO attachment and restores prior caller
   read/draw/texture binding and enable state. `CopyTargetToken` contains
   opaque presenter generation / caller lifetime / unique target generation /
   dimensions. Explicit target close in creating context, no GL in Drop and no
   arbitrary cross-context deletion. No resize in place: retire old target and
   create new explicit dimensions/token; even same-size replacement rejects
   old token. Caller can create another target explicitly; the helper enforces
   **per-target**, not aggregate caller-created target count/memory. Future JNI
   route should own exactly one copy target at a time, retire before recreate.
3. `front_copy_token` available only from latest actual complete successful
   `draw` while original scene owner id, epoch and revision match latest front
   receipt. Opaque token binds complete exact latest receipt (including sequence),
   private presenter and copy-context generation and surface. Even a new draw
   of identical scene invalidates older receipt. Failed most recent draw,
   even if previous complete front remains current by base scene revision,
   removes transfer readiness; supported renderer reset alone is not a new draw.
   Only new complete successful draw restores readiness. CPU/pose advancement,
   commit/teleport, closed service and faults refuse old token. During pending
   uncommitted data, an exact still-current old committed front may transfer
   (no new staged scene read). Original front status remains useful historical
   evidence, not automatic authorization for copy.
4. `copy_front(&ctx,front_token,&mut target,target.token())` checks latest
   current front under one immutable current session lease, same exact service/
   context/target ids, same positive explicit width and height, live target,
   distinct source and target framebuffer/texture names before any transfer GL
   operation. Stale/foreign/dimension/budget/closed/wrong token refusals do not
   mutate destination or old historical copy receipt. Absolute same dimensions:
   no scaling, auto resolution or density reduction, no color-space transform.
5. With exact context live, check prior GL error flag, capture caller
   READ_FRAMEBUFFER/DRAW_FRAMEBUFFER/active-unit TEXTURE_2D bindings and
   scissor/dither enable states. Bind original front as READ, caller-owned
   target as DRAW. Verify actual live framebuffer/texture names, expected
   attached names, texture object type, level0, completeness, RGBA component
   sizes 8 each, depth24 and no stencil. Storage size/format comes from
   validated private immutable construction (ES3.0 attachment component/name
   proof, not arbitrary texture dimension query or external FBO attestation).
   Private FBOs use read/draw COLOR_ATTACHMENT0; explicitly disable scissor and
   dither (do not change scissor rect). Clear destination receipt before actual
   `glBlitFramebuffer(0,0,w,h,0,0,w,h,COLOR_BUFFER_BIT|DEPTH_BUFFER_BIT,NEAREST)`;
   actual `glFinish` and GL error check before receipt. Restore previous caller
   bindings and scissor/dither enable state and check restoration. Program/
   viewport/masks unchanged by transfer; private FBO routing canonicalized,
   no arbitrary external FBO modified. No readback in ordinary API.
6. Success publishes `CopyReceipt` only after complete blit + restoration:
   exact source `Receipt`, target generation/copy sequence, surface and named
   logical attachment/read+write bytes. Target history alone may be stale;
   `copy_status` checks current source complete latest receipt again. No claim
   physical display presentation, external target visibility or swap. Transfer
   never writes old source framebuffer; same storage alias rejected. Copy is
   not an alternative rendering path or dynamic resolution policy.

Actual GL errors (including preexisting error flag, during blit or state
restoration) and structural source attachment refusal permanently latch
copy fault and original presenter's strict `RetirementUncertain`. Destination
receipt invalidated (could be partial); no subsequent same-context draw/reset/
close/copy success, caller must explicitly retire known actual EGL lifetime.
A destination-only structural attachment mismatch without GL error invalidates
that target and receipt, no copy; original complete front stays untouched and
caller may explicitly create another valid target (faulted target retired on
known context destruction). Failed construction/uncertain cleanup also requires
known context retirement rather than assuming deletion success. Closed target
cannot accept copy; no hidden retries. This intentionally conservative probe
assumes cooperative exclusive private GL ownership. It does not defend against
malicious same-context code guessing names, deleting and recreating a same
numeric name/attachment, or caller violating actual EGL lifetime contract.
No arbitrary externally supplied/default framebuffer, Android window surface
or multisample/resample path. A genuine later display-copy implementation
would need explicit native surface/context contract, color format compatibility
and actual presentation/latency tests.

Primary API references: [Khronos GLES 3.0.6 specification](https://registry.khronos.org/OpenGL/specs/es/3.0/es_spec_3.0.withchanges.pdf)
(framebuffer read/draw bindings, attachment parameters, `BlitFramebuffer`,
matching depth formats, `NEAREST` for depth, scissor, and immutable texture
storage). [Android EGL/GLES](https://developer.android.com/reference/android/opengl/EGL14)
provides EGL lifecycle context; this study uses original native GLES/host only,
no Android display claim. Original code, not protected game assets.

## Actual exact verification

- `verify-copy.rs` actual surfaceless Mesa llvmpipe LLVM19.1.7 complete source
  front and destination **21 same-size copies**, 160×120 plus explicit odd
  257×193; 433,601 RGBA8 + quantized D24 pixels exact source/destination (frozen
  flat independent global-cell original oracle also normal route), nonempty
  source, repeated receipt exact and actual checked state restoration with
  deliberately different READ/DRAW FBO and scissor rectangle1×1, dither and
  texture binding. Source remains byte-identical after copy. No readback in
  normal API, only `--cfg service_fault` private test hooks.
- 59 explicit stale/foreign/mismatched token/size/budget/closed/lifecycle/
  failed-draw refusal cases incl new same-scene sequence, pose update, pending
  committed-only copy, actual far teleport commit, unchanged scene pre-draw
  fault (base old receipt current but transfer refused), reset before redraw,
  actual ambiguous back draw failure, legacy unbound service, target resize
  replacement and old token, same live EGL foreign lifetime tokens and
  presenter, actual different EGL context and restore. Actual known EGL context
  destruction and recreation with old objects retained as CPU metadata: new
  generation rejects old source/target, fresh context works (not a simulated
  physical GPU reset or proof of automatic `GL_CONTEXT_LOST` detection).
- Test-only deliberate actual destination depth attachment detach refuses
  target and preserves old source; new valid target works. Separate source
  detach refuses and latches, prior destination pixels unchanged. Real
  GL_INVALID_ENUM before transfer and real error injected after valid blit
  before receipt (could have written destination), both strict no receipt or
  retry/reset/close. Explicit known context retirement in tests. Source still
  exact where not deliberately tampered.
- Recompiled original frozen service test against generated extended Presenter;
  **byte-exact aggregate base-regression.json** vs original frozen `host.json`
  (9 frames/policy, 326 original controller steps, exact prior memory/counters,
  all old retirement cases). No behavioral change to original normal service.
- Actual **normal non-fault** Rust1.97 Android ARM64 API29 NDK r27c compile/link
  of original session, Presenter, copy target and both cache/uncached service
  path, real `glBlitFramebuffer`, `glReadBuffer`, `glDrawBuffers`, attachment
  queries, `glFinish` and EGL symbols. Four PT_LOAD p_align0x4000. Private probe
  `opencore_scene_front_copy_probe` SHA256
  `e736adbee5073e94e2fe63f100dbb118ba587c669eeae7013a5a4a92ed94927f`.
  No phone, no physical rendering/display or production integration.

## Named logical attachment/copy traffic and host cost

Source original service two RGBA8+D24 attachments = pixels×16 conservative
bytes (4 color + 4 depth each per target). Explicit destination one target =
pixels×8 additional logical backing. Per **one complete copy** read source +
write destination = conservative pixels×16 logical byte references, not measured
physical bandwidth, allocator/VRAM/PSS/RSS or GPU storage precision (D24 actual
packing implementation-dependent). No new per-copy retained mesh, CPU expanded
pixel buffer or automatic scale; actual GPU transfer, validation state small,
caller-owned test capture excluded from named caps. Explicit per-target cap
≤2,097,152B (512²×8), does not cap all GL driver allocations or aggregate number
of caller-created targets.

| explicit resolution | original two attachments | extra one target attachment | conservative read+write/copy |
|---|---:|---:|---:|
|160×120|307,200 B|153,600 B|307,200 B|
|320×240|1,228,800 B|614,400 B|1,228,800 B|
|512×512|4,194,304 B|2,097,152 B|4,194,304 B|

Dot cloud x86_64 Mesa llvmpipe, Rust opt3/codegen1, two Mesa workers pinned
with logical CPU6 / CPU7. `bench-copy.rs` constructs real same-size source/dst,
actual front drawn before timing; repeated validated copy of same current
front, **72 balanced AB/BA pairs / 144 raw rows / 2,304 timed copies**, 32 calls
per sample. A sync-only control `glFinish+glGetError` with no copy/geometry,
B actual validated complete front copy including context/receipt/attachment
checks, same-size color+depth blit, completion, restoring state and receipt
publication. **Not** an equal-work rendering speed comparison; report absolute
copy cost and paired additional cost above empty sync. Same source/dest exact
full RGBA8/D24 at setup and after every complete pair (72 group-end source and
destination readbacks, 8,595,456 exact pixels each path across three explicit
sizes; all intermediate successful copy receipts count exact, not every
intermediate pixel captured). Readback and renderer setup/draw excluded from
copy timing equally. Compiled test hooks solely for readback, fault injection
off during timing. Current thread CPU not all Mesa worker CPU; wall includes
actual `glFinish`. Shared noisy host, no phone latency, swap cadence, actual
GPU execution duration or power claim.

| explicit resolution | median copy CPU6/7 | median completed wall CPU6/7 | paired extra wall over sync CPU6/7 |
|---|---:|---:|---:|
|160×120|9.585/8.622 µs|9.583/8.624 µs|9.371/8.464 µs|
|320×240|47.489/89.178 µs|47.506/89.415 µs|47.380/89.250 µs|
|512×512|442.458/528.735 µs|442.479/529.190 µs|442.329/524.907 µs|

Raw range including 512×512 worst sample-average 1,130.9µs CPU6, 910.3µs
CPU7; 160×120 worst sample-average 148.0µs CPU7. Not per-frame P99 or stable
GPU bandwidth, not a recommendation to lower resolution. Source+one target
logical attachments at512×512 sum6,291,456 B before GL overhead; target
explicit caller scope. Existing front generation `glFinish` separate, future
real presentation fence/surface/driver costs untested. This exact proof is
useful for JNI offscreen lifecycle, **not** an Android screen presenter or
universal performance path. No production integration, no direct display
copy, no automatic selection.

Reproduction in fresh scratch trees:

```sh
RUSTC=/path/to/rustc CPU=6 ./run.sh /tmp/new-copy6
RUSTC=/path/to/rustc CPU=7 ./run.sh /tmp/new-copy7
# Copy host.csv to matching results/host-cpu{6,7}.csv; compare verify/base-regression.
python3 summarize.py results > results/summary.csv
RUSTC=/path/to/rustc NDK_LLVM=/path/to/ndk/llvm/bin ./run-arm.sh /tmp/new-copy-arm
```
