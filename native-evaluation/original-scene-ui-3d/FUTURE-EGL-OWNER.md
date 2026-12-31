# Future explicit presentation / Android EGL ownership (design only)

No implementation, no app/manifest or production integration in this study.
Native additional default-color copy / one explicit swap extension must be
independently approved and adopted with exact final signatures/Info132
schema; Info112 offscreen contract remains separate and unchanged.

- Dedicated SurfaceView + explicit single EGL14 owner thread, **not
  GLSurfaceView** (GLSurfaceView automatic swap would introduce an extra
  swap after native explicit swap). No UI-thread GL calls, no duplicate
  rendering/controller, no arbitrary framebuffer id, no automatic fallback.
  One app-internal typed entry lease for original 3D demo, mutually exclusive
  with other live native previews.
- Offer clearly labeled **user-selected test render buffer** 320×240 or
  480×270, <=512 each. Set fixed buffer dimensions only after explicit
  choice. SurfaceView/display may visually scale; no claim of native
  full-screen/physical panel resolution. SurfaceHolder callback carries exact
  visit/surface generation and immutable chosen buffer. Query actual EGL
  draw/read context/surface/config/dimensions, require exact approved linear
  RGBA8 no depth/stencil/MSAA config, real window-surface compatibility.
  Unsupported size/config, stale Surface or invalid holder fails closed
  without hidden resize/downgrade, different native API or software fallback.
- EGL thread creates display/context/surface, makes current actual pair,
  only then uses scoped exact route Attach. Native default route acquisition
  binds exact EGL context/surface/config; route ID and current complete
  eligible front sequence/revision required for explicit native Present.
  Use exact previous accepted-swap counter CAS; verify exact *new* source
  and swap receipt after call, never historical metadata alone. Failed or
  ambiguous transfer has no success claim. Successful eglSwapBuffers return
  is accepted EGL swap, not actual delivered pixel/vsync/display FPS.
  No implicit EGL swap by Java. No physics/dt change or automatic quality
  setting in this initial preview.
- Main thread scope invalidates immediately on pause/focus/surface replacement
  or destruction; queued commands exact tokens, old dispatched operation may
  complete, stale UI receipt withheld. Need directed real SurfaceHolder
  callback/owner retirement tests before any device release. On normal retire:
  explicit default route retirement FIRST, native renderer Release under
  owning EGL, stop all rendering/copy/swap, actually unbind and destroy
  old EGLSurface/context with valid returns, terminate only owned display
  lifetime when safe. All owner work serialized; next surface attached only
  after proven prior owner safely retired, monotonic generation. Pending CPU
  staged transaction remains private until explicit stage/commit/cancel.
- If actual GL/EGL uncertainty or teardown error, stop commands, do not
  assume Release success or force earlier lease loss. Trusted ContextLost
  can be called only after real EGL context loss/destroy proof, not on a
  timeout, unbind, numeric handle reuse, failed callback/queue or merely
  stale Surface reference. In-flight platform call may not be interruptible.
  Quarantine exact old owner/lease until actual retirement; no takeover,
  hidden retry or second scene. Android callback cannot be advertised as
  safely retired before platform teardown proof. Need measured lifecycle/
  blocking/ANR-safe implementation and device tests, docs honest.
- Report only user-requested local original synthetic preview/offscreen
  logical bytes/accepted native receipts, no identifiers, no network.
  Physical game FPS, power, display timing, MC compatibility not inferred.

Coordinate actual dedicated Android EGL loop with native presentation owner
and independently reviewed Info extension; this source-only design and
Info112 contract do not grant authority to integrate or package.
