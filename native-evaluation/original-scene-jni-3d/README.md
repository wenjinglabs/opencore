# Bounded original 3D JNI scene/offscreen-copy bridge (source-only)

**Not integrated into 0.19/0.20, not a phone display renderer or
Minecraft Java/modpack compatibility.** Exact approved
original-scene-service-3d plus approved original-scene-front-blit
dependency, generated from pinned source in fresh scratch using their
existing prepare scripts. No changes to either dependency or production.
No files, saves, persistence, imported assets, network, external game
content, second gameplay controller or automatic bounds widening.

## One native CPU lease and GL generation

This isolated JNI surface uses the exact OriginalSession methods and
Presenter methods from the approved service. The thin SceneService
facade is split only for lifetime ownership: one OriginalSession and
immutable registry behind a global CPU Mutex; !Send Presenter and
CopyContext (+ at most one private CopyTarget) in exact GL thread-local
owner. That permits CPU lease persistence between retired renderers.
There is no duplicate controller, mesh implementation or mutable
owner escape. Exact tested registry includes original approved eight
types plus the explicit unsupported sentinel (never generated as air or
rendered by approximation); same original deterministic multi-Y terrain.

Explicit Open accepts seed bits, caller-selected signed section center
X/Z -1,874,999..1,874,999 and layer -64..62 (entire fixed height2);
caller-selected finite local feet validated by actual original body
gate. One fixed radius1 × height2 window =18 hot 16^3 sections. No
implicit spawn or teleport. Profiles:
- 0: normal fixed payload budget bytes=36*HOT_BYTES+3*WIRE_BYTES,
  slots39, jobs2; renderer cache cap2 MiB.
- 1: identical payload budget, explicit diagnostic cache0.
- 2: test-only explicitly constrained payload bytes18*HOT_BYTES+
  2*WIRE_BYTES, slots20, jobs1; cache2 MiB. Exceeding refuses, never
  widens.
Same original generator/immutable owner, no persistent files.

Positive process-local monotonically increasing lease handle (one
active CPU only), positive monotonically increasing GL generation
within that lease and exact current EGL display/context + thread-local
identity for all GL mutations. Explicit RendererCreate with dimensions
1..512 each (test cap, NOT hidden resize or production phone resolution).
Main presenter has fixed proof/diagnostic scratch V=16,384 vertices,
24-byte original float records, named proof/diag each393,216B,
diagnostic old+incoming786,432B, cache CPU512KiB, cache GPU as above,
double offscreen RGBA8+D24 logical attachment16 bytes per pixel.
No automatic enlargement. A failed actual presenter/CopyContext
construction potentially loses tracked GL resources; bridge latches
RetirementUncertain for that exact generation even if construction had
partially cleaned. Explicit actual known EGL teardown required before
new generation. No false cleanup retry or automatic Drop GL call.

Movement/control requires exact scene revision and owner generation.
kind0 step(dt,strafe,forward), kind1 look(yaw,pitch), kind2 jump
(dt,strafe,forward). Unused controls must be exactly zero; bounded finite
dt[0,.1], axes[-1,1], angles[-pi,pi]. Each goes directly to corresponding
original shared controller method. No editing action supplied.
Explicit begin shift(dx,dy,dz each -1..1 and nonzero) or begin teleport
(exact chosen center and local feet) returns positive opaque bridge
transaction serial bound to underlying actual MoveToken. Stage one
incoming section per call (actual generated MCC1 encoded checked job),
DONE1 only when already complete. Commit only complete exact actual
owner+pose transaction, Cancel explicit; wrong lease/generation/ticket
refuses. Pending remains private; no normal controller movement or
local teleport while pending. Draw may show unchanged committed scene
during pending (never staged geometry). Old generation cannot resume
transaction; new exact generation can explicitly stage/commit/cancel
same CPU token, or g=0 explicit cancel after actual renderer retirement.
Close requires exact live scene revision, no active GL and Ready/no
pending; no automatic cancellation or hidden discard.

Release only under exact owning current EGL context. ContextLost is
trusted internal host/Android lifecycle signal ONLY after actual
context destroy/loss. Reject still-current local owner and any failed
TLS borrow; cannot independently prove another thread's destruction.
Never infer known loss from queue timeout, numeric recycled EGL handle,
simple unbind or wrong-context callback. No GL delete on known loss;
old TLS retained object drops without GL calls on its calling thread
exit or actual subsequent creation. Stale generation/lease always
refuses. Actual failure uncertain blocks same-context draw/reset/
release, known actual retirement only. Native CPU remains until
explicit close. No production UI or physical Android lifecycle proof.

## Complete offscreen front and explicit same-size copy target

Draw requires exact live scene revision, approved Presenter renders
actual immutable committed min-anchor scene into private back FBO.
Complete source/front receipt only after checked full renderer result
and actual GL completion; old verified front stays untouched on failed
draw or owner/pose change. CPU-current history vs latest successful
copy eligibility separately reported; no screen/display swap or
physical presentation claim. Recoverable pre-draw GL error can
explicitly reset tracked renderer while keeping old source front
intact (new successful draw required before copy). Ambiguous draw,
source/target attachment or cleanup error fails closed until actual
EGL context retirement. Any impossible inconsistent trusted receipt
also clears corresponding metadata and latches uncertainty rather than
claiming a new result.

Exact approved transfer extension bound during Presenter construction
using a new explicit CopyContext generation. No target automatically
allocated. Explicit CopyTargetCreate accepts width/height equal to
chosen Presenter surface and checked byte budget >=w*h*8 and <=512^2*8,
returns positive opaque target serial; only **one** target per active
generation/session. No raw framebuffer IDs, external handles, arbitrary
default framebuffer, screen destination or resize path. Target private
RGBA8+D24 immutable textures/FBO. Creation validates actual context and
attachments, separate named logical attachment8B/pixel. CopyCurrent
requires exact current CPU revision + exact current complete front
sequence + exact target serial + same generation; underlying opaque
FrontCopyToken verifies latest successful complete front, exact owner,
epoch/revision and same private target/context. Same-size nearest
actual GLES color+depth blit and actual glFinish, caller GL state
restored per approved transfer dependency. No physical presentation.
Target copy receipt exact source, target identity and monotonic copy
sequence, attachment and logical read+write16B/pixel. Old destination
receipt stale when source advances; preflight refusal no change.
Actual transfer failure invalidates destination receipt; old valid
complete source can remain exact unless source attachment itself is
ambiguous. Same-context close/reset forbidden when certain retirement
cannot be proven. Explicit target close; ordinary explicit renderer
release retires target first then Presenter. No duplicate target or
automatic reallocation; combined logical max attachment upper6MiB at
512×512 = 4MiB presenter +2MiB one target. Not driver VRAM/PSS.

## Exact JNI contract

Host signature fixture tests/io/opencore/voxelpreview/
OriginalScene3DPreview.java is not an Android Activity. New isolated
source-only class name and **18** JNI methods in native/jni.c:
Open, RendererCreate, Control, BeginShift, BeginTeleport, Stage,
Commit, Cancel, TeleportCurrent, Draw, Reset, Release, ContextLost,
Close, Info, CopyTargetCreate, CopyCurrent, CopyTargetClose.
Open/Begin*/CopyTargetCreate return positive lease/ticket/target or
negative error. Stage returns0 actual staged,1 already complete.
Other command0 success or stable negative:
-1 input/bounds, -2 stale lease, -3 busy, -4 stale/wrong EGL generation,
-5 stale scene revision/front sequence, -6 pending, -7 stale ticket/
target, -8 incomplete, -9 refused pose/body/precision,
-10 budget/mesh/validated codec refusal, -11 actual recoverable GL,
-12 renderer fault, -13 retirement uncertain, -14 internal,
-15 no eligible complete front. Failed result is never verified
progress. Raw host fault hooks only cfg(service_fault) + separate
SCENE_HOST_TEST JNI C methods, absent release exports.

Info returns immutable long[112] schema1 or null for stale lease.
Values copied under single CPU Mutex, no GL handles, arrays, paths,
player identifiers or loaded raw block data. Numeric f32/f64 bits
must be decoded as raw IEEE bits, not converted numerically.

| Fields | Meaning |
|---|---|
|0..6|schema, lease, current GL generation or0, last generation, owner ID, owner epoch, scene revision|
|7..10|phase0 Ready/1 Pending, staged, total, opaque transaction serial or0|
|11..18|center X/layer/Z, radius1, height2, exact signed minimum anchor X/Y/Z|
|19..21|global feet IEEE64 raw bits|
|22..27|local feet XYZ/yaw/pitch/vertical IEEE32 unsigned raw bits|
|28..31|pending target X/layer/Z (phase guards), profile|
|32..40|budget current bytes/slots/jobs, peak bytes/slots/jobs, configured bytes/slots/jobs|
|41..49|owner resident/staged payload counts, resident/staged bytes, peak retained bytes, peak reserved payloads/bytes, metadata/peak metadata bytes|
|50..53|offscreen width,height,profile; fault0 healthy/1 recoverable/2 uncertain|
|54..65|verified historical source front present, source CPU-current (not new draw proof), receipt sequence, owner ID, owner epoch, scene revision, mode1 cache/2 diagnostic, sections18, draws,hits,rebuilds,upload bytes|
|66..72|renderer attempts, complete, failed, proofs, cache frames, diagnostic frames, switches|
|73..82|presenter attachment logical bytes, proof scratch peak, proof inline metadata, renderer named CPU/current logical GPU/peak logical GPU, cache CPU/GPU peak, diagnostic scratch/GPU peak|
|83..92|CPU steps,look requests,jump requests,begin requests,begun,staged,commits,cancels,local teleports,refusals|
|93..95|reserved0|
|96..99|private copy target present, opaque serial, logical attachment bytes, logical read+write bytes|
|100..107|copy receipt present, CPU/current latest source match, source sequence/epoch/revision, actual target id, target copy sequence, source owner ID|
|108..111|latest successful source copy eligible (not physical presentation), reserved0×3|

Absent receipt/target fields zero; inactive renderer generation clears
all renderer/copy metadata. Front metadata on arbitrary worker thread
is last verified receipt, not independent GL/context-validity or
display proof; only exact owner native draw/copy returns newly verified
receipt. CPU control may occur with known recoverable render fault
unless a future UI disables it explicitly.

## Actual host and ARM evidence

Host JDK -Xcheck:jni + actual Mesa GLES3, original synthetic fixtures,
160×120 offscreen. 326 actual original shared controller step/jump
calls (no force-pose to climb) cross Y16 stairs, max actual global feet
Y17.172515869140625. Exact signed horizontal and vertical min-anchor
KeepPose, far explicit center(1,874,999,-64,-1,874,999), same actual
committed global pose for overlap, actual pending stage and incomplete
commit/CRC/blocked/tiny budget refusals, old front unchanged pending/
failed actual draws. Cache and diagnostic complete front exact against
independent flattened global-cell reference. Same-size private offscreen
copy exact actual source RGBA+quantized D24; wrong size/budget/target/
sequence/gen/duplicate/old front refused without hidden fallback.
Actual pre-draw GL error recovery, real ambiguous inside-draw error,
real post-copy GL error preserves old valid source and invalidates copy
receipt; no false retirement. Actual failed presenter construction
uncertainty latch, foreign context/thread, actual old worker EGL destroyed
before trusted retirement, stale old worker recreated unrelated context
cannot mutate new generation. Concurrent immutable info; explicit
inactive pending cancel and Ready close. No persistence or user assets.

Final actual host74,158 checks,18 exact complete front frames
(345,600 exact RGBA8/quantized D24 pixels per compared image), nine exact
source-destination copies. Independent JDK/EGL184 checks covers
pending old-committed current copy and cancel, repeated exact target
recreate and sequence, same-revision failed draw historical CPU-current
front but transfer ineligible after reset until fresh draw, foreign
context and actual retired pending explicit g0 cancel/close.
Run results in results/final-host.txt, independent.txt and arm-proof.txt. Read exact
source-inputs SHA pins before reproducing. ARM64 API29 actual isolated
DSO 18 JNI dynamic exports only, four 16KiB PT_LOAD segments and
actual GLES color/depth blit symbol; host test JNI absent. Never
invoked on a physical phone; stripped506,368B SHA256
030f4fcc6aa9c3066132b21ae2f1619e19f9a41495a531d551943f2a37e64ad3.
This is not a separate shipped game DSO
or change to production 0.19/0.20.

    export RUSTC=/path/to/rustc
    export JAVAC=/path/to/javac
    export JNI_INCLUDE=/path/to/jni/header
    ./build-host.sh /tmp/scene3-host
    export NDK_LLVM=/path/to/ndk/r27c/toolchains/llvm/prebuilt/linux-x86_64/bin
    ./build-arm.sh /tmp/scene3-arm

All generated source trees/artifacts kept outside repo; source and
text-only evidence retained. No binaries/assets or actual user records.
