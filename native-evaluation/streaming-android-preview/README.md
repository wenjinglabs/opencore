# Streaming original signed-window Android JNI preview

**Isolated native source proof for proposed preview; no current 0.16
production edit or APK in this directory.** It combines the already-reviewed
signed-section controller (mechanically derived from existing generic
Game controller, not a new gameplay algorithm), dense section owner,
exact original cube policy and section-local GLES3 renderer. Actual Android
UI/packaging and on-device gates are separate. No Minecraft client/files,
modpack support, Anvil imports, assets, JVM runtime, network, automatic world
expansion or persistent disk storage. Generated original read-only walk/look
and explicit window movement, not survival or second gameplay backend.
No placement/removal/jump action exposed (Game action=0).

## Bounded generated space

Fixed radius1 horizontal square 3×3 (9 exact MCC1 sections) at layer0, signed
section center X/Z ±1,874,999. Pure seed and global integer coordinates,
independent of anchor. Each section has 256 approved solid floor cells
(original colors) and at most eight pillars ×4 opaque cells, all original
canonical IDs. Center [5..11]×[5..11] above floor always air for explicit
spawn [8.5,1.01,8.5]. No unsupported source cells; missing sections remain
collision/ray barriers and deferred mesh faces. Registry immutable original
eight canonical extension states; no external payloads/raw IDs. Actual
validated MCC1 codec and immutable exact resident owner. Session owns one
Game, no duplicate full-world mesh; generated temporary encoded slices
dropped after command. No files opened. Owner preflight/commit preserves
exact overlap and refuses invalid/outside/blocked/precision-loss KeepPose.
Teleport only explicit mode1 fixed safe local spawn, never fallback.

- 9 resident u16 payloads =73,728B. Owner limit 19 reservations and
  155,708B logical bytes (old+incoming+one codec bound). Temporary generated
  encoded input ≤9×8,252=74,268B (reported maximum among successful open/move
  commands, not total allocator). Generation uses one raw8,192B array plus
  bounded codec scratch.
- Max opaque cells288/section, even six faces×6 vertices=10,368; renderer
  cap12,288 float vertices/section (294,912B scratch/transient logical
  bound), 9 cache entries, ≤2MiB cached logical GPU vertex payload. Exact
  geometry not truncated. Cardinal radius1 move retains6 CPU section
  payloads, but all9 mesh signatures may change because every overlapping
  column touches changed neighbor availability. Stable hit9/zero upload;
  no guaranteed shift cache hit. GPU bytes are logical vertex payload, not
  physical driver memory/VRAM/PSS. No phone performance/thermal claim.

## JNI contract

Static methods on io.opencore.voxelpreview.StreamingPreviewActivity.
Standalone proof DSO streamingpreview; production may link JNI shim and
Rust archive into existing native library after old ABI/gameplay verification.
Host test helper/stub not Android sources.

| Java signature | Role |
|---|---|
| long nativeStreamingOpen(int seed,int centerX,int centerZ) | CPU worker, exclusive one active session; positive process handle or negative status |
| int nativeStreamingRendererCreate(long session,long generation) | GL thread after actual EGL creation; positive increasing generation; prior active retired |
| int nativeStreamingFrame(long session,long generation,float dt,float strafe,float forward,float yaw,float pitch,int width,int height) | GL only; dt 0..0.1, controls finite [-1,1], angles radians ±π, viewport1..8192 (driver may refuse); action0 |
| int nativeStreamingMove(long session,long generation,int centerX,int centerZ,int mode) | GL only; 0 KeepPose, 1 explicit Teleport; successful revision +1 |
| long[] nativeStreamingInfo(long session) | read-only any thread, fixed snapshot, null stale/error |
| int nativeStreamingRelease(long session,long generation) | owner GL only, retires generation; CPU survives |
| int nativeStreamingAbandon(long session,long generation) | any thread, explicit known lost/retired EGL only; invalidates exact generation with no GL delete |
| int nativeStreamingClose(long session) | any thread after release/abandon; refuses active GL generation |

Statuses 0 success; -1 invalid input; -2 stale session; -3 busy (another
session open); -4 stale/wrong/active context; -5 move refusal (old exact
committed window/pose/revision retained); -6 GL failure; -7 internal/overflow;
-8 same-center KeepPose no change. Same-center explicit Teleport is a
successful move revision increment. No implicit teleport.

EGL handles can recycle. Separate positive monotonically increasing
per-session serial issued by Java for actual context generation, published
after renderer setup succeeds. Global active generation under wrapper mutex
+ TLS exact session/generation + current EGL display/context all required
before controller/renderer mutation. No implicit takeover; release or
explicit abandon first. Normal caller must release before context destroyed;
abandon only after known loss/retirement followed by destruction, never
replacement for cleanup on same live context. Old resource objects dropped
without GL deletion into potentially-new context, actual resources reclaimed
by EGL context destruction; keeping arbitrary old contexts alive outside
contract. Bad controls/wrong context never step. Real draw failure may occur
after valid movement; frame report invalidated but pose not rolled back
or claimed rendered. Release retires even if GL cleanup fails, foreign
context release does not retire. CPU close refuses active generation.

Exact long[35], schema1:
```
 0 schema, 1 session ID, 2 active generation (0 paused), 3 committed move revision (initial1)
 4 radius=1, 5 layer=0, 6 centerX, 7 centerZ, 8 resident count=9, 9 staged count=0
10 resident payload bytes, 11 owner peak reserved payload bytes
12 peak logical encoded input bytes on successful commands
13 frame_valid 0/1, 14 cumulative successful frames
15 known faces, 16 deferred faces, 17 unsupported cells
18 draws, 19 rebuilt sections, 20 cache hits, 21 upload bytes
22 cached logical GPU bytes, 23 transient logical GPU bytes
24 scratch backing bytes, 25 cache metadata backing bytes, 26 entries
27..29 global X/Y/Z Double raw bits as signed long
30..31 yaw/pitch Float raw bits zero-extended to long
32 owner metadata backing bytes, 33 owner peak retained payload bytes
34 controller preflight peak bytes
```
15..26 zero when frame_valid=0 (before first successful draw of current
generation/revision, after release/abandon/successful move or GL failure).
Zeros mean no current validated frame report, not physical resource size.
Successful frame count/CPU pose/window revision retained. Fixed bounded
JNI array only on explicit query. No large Java payloads, credentials,
network, file writes or diagnostics identifiers.

## Reproduce host and ARM compile/link

Verified Rust1.97, OpenJDK21, Mesa llvmpipe ES3, pbuffer160×120. JNI_INCLUDE
is compatible JNI header directory (verified NDK JNI header also works
for these standard host calls); JAVAC path to javac or JDK compiler wrapper.
```sh
export RUSTC=/path/to/rustc JNI_INCLUDE=/path/to/jni/include JAVAC=/path/to/javac
./build-host.sh /tmp/streaming-host
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true java -Xcheck:jni -ea -Djava.library.path=/tmp/streaming-host -cp /tmp/streaming-host/classes io.opencore.voxelpreview.StreamingHostTest
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --test -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 native/lib.rs -o /tmp/rust-tests
/tmp/rust-tests
export NDK_LLVM=/path/to/ndk/r27c/toolchains/llvm/prebuilt/linux-x86_64/bin
./build-arm.sh /tmp/streaming-arm
```
Actual JDK JNI+pbuffer: initial visible pixels, stable exact digest, signed
KeepPose overlap/old pose, far refusal, bad coordinates/mode/controls, walking
action0, far teleport, foreign EGL same thread, active close refusal,
release/recreate, lost-context abandon/recreate exact pixels, retired old GL
thread tries frame/move/release after new owner, concurrent info, stale CPU
ID and same-seed replay. Rust31 tests include 1024 real action0 steps exact
cells/stamps/dirty unchanged, six overlapping payloads bit-exact, bounded
±30M signed extremes. ARM API29 DSO links real EGL/GLESv3 and exactly eight
streaming JNI methods, four 16KiB-aligned PT_LOAD; compile/link only, not
ARM runtime. Raw results and source SHA-256 in results. No standalone APK
assembled/signed/installed by this experiment.
