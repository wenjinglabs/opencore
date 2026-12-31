# Original bounded 3D default-EGL presentation JNI candidate (source only)

This extends the approved **original** read-only signed 3D scene service and
private offscreen JNI bridge. It is not a second world engine, Minecraft
runtime, asset import, persistence or mod execution. It does not change the
released 0.20 code. It is an isolated integration candidate and a four-file
recipe for later reviewed native packaging, **not** a shipped APK or Android
Activity. It adds no network, file, analytics, audio or user-data API.

## Scope and provenance

* The prior exact 18-entry scene bridge and 112-slot info ABI are preserved.
  `prepare.py` byte-pins the earlier source and the separately approved
  `original-scene-egl-present` extension (recursive owner/mesh/controller/
  renderer source pin chain). It writes only a new generated build tree,
  attaches the additive scoped module, and fails closed on patch mismatch.
* One process-local CPU owner/session and one thread-owned exact EGL context
  generation. Existing original multi-Y world/controller and pending section
  transaction remain unchanged. Height two, radius one, 18 hot sections,
  existing fixed CPU/render caps; explicit bounded 1–512 dimensions only.
* The presenter privately renders complete RGBA8/D24 first; default-surface
  transfer accepts only the exact latest eligible completed front, same
  dimensions, current EGL display/context and identical current actual draw
  and read surface. Exact RGBA8 linear, no sample/depth/stencil default EGL
  configuration, back buffer. No scaling, conversion, guessed config,
  external framebuffer ID or arbitrary raw handle passed to Rust/JNI.
* Color-only private-front blit to actual framebuffer zero, GL completion
  and state restore, independently checked actual EGL configuration/size,
  exactly one explicit `eglSwapBuffers`. A successful receipt means EGL
  accepted the swap call; a host pbuffer swap does not physically present
  anything. No Android screen, correctness of presentation timing,
  compositor/frame callback, GPU VRAM, battery or performance claim.
* A custom, dedicated explicit EGL owner/render loop is required for any
  future Android surface user. **Never** call this API inside
  `GLSurfaceView.Renderer.onDrawFrame`: framework automatically swaps and
  would duplicate the swap. SurfaceView plus a separately owned EGL render
  thread is a possible next design, not proof. Platform resize/loss may race
  the final EGL queries and swap; EGL provides no atomic query+swap guarantee.
  On resize/loss, explicitly retire old lease before surface replacement and
  establish a genuine new known context/lifetime generation when needed.
  Numeric recycled EGL handles alone never establish lifetime authority.
* No default surface owns or reallocates caller EGL resources. Private
  presenter attachments still cost 16B/pixel (two sets RGBA8 + D24 logical);
  optional independent private front-copy target 8B/pixel; the default
  transfer adds no native attachment allocation and names logical RGBA
  read+write traffic 8B/pixel. EGL caller/compositor resource memory,
  physical GPU allocations, deferred deletion, driver staging and test-only
  readback allocations are not counted by these logical indicators.

## Four additive JNI entries

Class `io.opencore.voxelpreview.OriginalScene3DPreview`, same library namespace
as the prior scene bridge; final combined candidate is one
`libvoxelpreview.so`. Exact prior 52 app exports + 18 scene + four additive
exports = 74 production dynamic JNI exports, no test helpers in ARM release.

* `long nativeSceneDefaultAcquire(long lease,long gen,int w,int h)`: positive
  opaque route serial only after actual matching EGL/GL configuration checks.
  At most one per generation; duplicate returns BUSY. No implicit renderer,
  EGL allocation or initial swap. Serial not raw EGL handle. Explicitly new
  route after retirement gets a fresh never-reused serial within CPU lease.
* `int nativeScenePresentDefault(long lease,long gen,long sceneRevision,long frontSequence,long route,long expectedCompleted)`:
  exact current eligible source, positive route and CAS expected previous
  accepted swap count. A success increments accepted count once and returns
  0 **after** actual swap reports EGL success. If Java loses result, read the
  coherent authoritative report; do not blindly retry. Same eligible front
  may be requested again ONLY deliberately using new expected count.
  Old/stale bridge preflight failures do not call transfer or increment its
  counters. Lower-layer actual surface/config refusal increments request and
  refusal only; on foreign/missing actual surface drop cached receipt
  eligibility conservatively. A GL/EGL/attachment ambiguity clears swap
  receipt and copy authority, latches uncertain fault and requires known
  actual context destruction; does not claim rollback of default bytes or
  physical swap. Existing source attachment corruption clears front receipt.
* `int nativeSceneDefaultRetire(long lease,long gen,long route)`: exact
  route metadata-only retirement, no GL delete, EGL destroy/swap/automatic
  retry. Stale/foreign owner refuses. Required before ordinary
  `nativeSceneRelease`; release returns BUSY while a route lives. On
  uncertainty neither retire nor release implies valid cleanup, and existing
  trusted `nativeSceneContextLost` only after actual known context
  destruction clears route/copy/GL receipts. CPU/pending state retained.
* `long[] nativeScenePresentInfo(long lease)`: atomic immutable 132 signed
  64-bit slots, old 112 exact prefix under same lock, new extension:

|Slot|Meaning|
|---:|---|
|112|extension schema 1|
|113|route exists 0/1|
|114|opaque route serial|
|115–116|actual checked width,height|
|117|runtime EGL config ID (process diagnostic, not device identifier)|
|118|accepted historical EGL swap receipt exists|
|119|receipt is latest source/CPU-current eligible; **not actual EGL liveness or display**|
|120–126|accepted swap sequence, opaque native surface ID, source front seq, owner ID, owner epoch, scene rev, logical RGBA copy read+write B|
|127–131|transfer requests, blit attempts, swap attempts, accepted completed, refused|

When no route, 113–131 zero. When no retained receipt, 118–126 zero.
Counters are named logical attempts; `swap_attempts` can exceed
`completed` on failed EGL call. The CPU can move while a prior receipt exists;
119 then false. Likewise old base 55 is simply historical complete-front
horizon; 108 is latest successful eligible front. Neither old nor new report
alone authorizes display or proves actual surface lifetime. UI must tie
exact successful fresh command result and expected+1 acceptance to exact
lease/generation/source/route. An off-thread read cannot establish current
EGL. All APIs are internal, no externally controlled surface handle.
Existing negative codes preserved; -16 actual draw/read surface mismatch or
retired route; -17 unsupported exact default config; -1 size/input, -2 stale
CPU lease, -3 busy, -4 wrong EGL owner/generation, -5 stale CPU/front, -7 stale
route/accepted-count, -13 uncertain GL/EGL/attachment requiring actual
retirement, -15 no eligible front. Other prior codes unchanged.

## Reproducing the source-only candidate

Run from this isolated directory in the pre-application release worktree.
The proof intentionally refuses an already modified old release source.
Required verified Rust 1.97, NDK r27c API29, Java 21, Mesa host EGL/GLES3 and
trusted prior original 0.20 Core ZIP. On Dot's x86_64 cloud (no physical ARM
device), generate two distinct candidate trees using:

```sh
python3 prove-combined.py /authorized/OpenCoreNativeCore-0.20.0-arm64.zip /tmp/new-proof
export RUSTC=/verified/rustc NDK=/verified/ndk JAVAC=/verified/javac
bash /tmp/new-proof/A/native-evaluation/voxel-opt/native/build.sh /tmp/new-proof/A-out
bash /tmp/new-proof/B/native-evaluation/voxel-opt/native/build.sh /tmp/new-proof/B-out
bash /tmp/new-proof/A/native-evaluation/voxel-opt/typed-inspector-qa/run-host.sh /tmp/new-proof/host-out
cmp /tmp/new-proof/A-out/libvoxelpreview.so /tmp/new-proof/B-out/libvoxelpreview.so
python3 verify-combined.py /tmp/new-proof
```

`production.patch` (regenerated by `patch-recipe.py`) changes exactly four
existing files: native build, exports map, host regression script and
Core bundle exact source whitelist. No source change to previous old engines,
no broad directory allowlist, no permission/manifest/version/UI/signing
change. `prove-combined.py` checks all previous 198 allowed source bytes exact
against released Core ZIP, explicitly adds only 49 new closure files
(`release-closure-extra.txt`), compares A and B common bytes, and operates only
in a fresh scratch tree. A contains generator/test source dependencies for
full host tests; B contains only exact release source closure (247). Host
test helpers include real EGL same-context foreign read/draw surface and
actual GL/EGL failure injections, absent in the ARM DSO. No raw fixture
pixels or user data in evidence. Check `results/` for final actual proof.
