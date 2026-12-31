# Staged Android data-only benchmark route (0.18 candidate, not production)

**Released 0.17 APK retained unchanged; no device execution.** This directory preserves the reviewed isolated staged source and recipe, initially applied only to a copy of the permission-free 0.17 Android tree. Root subsequently authorized exact narrow production-source integration for future 0.18; version/signing/packaging remain separate. No native symbol, save or network change.
The earlier isolated streaming-benchmark-plan parser/runner contract is reused,
with tiny staged-only setup failure/progress/deadline adapter methods. One
existing combined Rust JNI DSO, original read-only stream only. No executable
hot update or imported world/mod/JAR/script, arbitrary commands/URLs/paths,
game input/edit/save, account, telemetry or automatic report.

## User experience

Launcher **导入测试方案（JSON）** → Android ACTION_OPEN_DOCUMENT local user choice,
16 KiB strict data parse, exact bounded plan preview (each action/tick/controls/
target/expected outcome), explicit **开始已校验测试方案** only after user review.
No automatic run when picker returns, no automatic plan resume/restart. File
must target actual installed package version and compiled native variant
streaming_section_cache_gles3, contract1. This is a signed-release capability
pin, not a value trusted from data; current native Info decoder independently
checks ABI/schema and actual owner/start. If next release changes variant or
native ABI, its release owner updates this pin. Current released 0.17 has no
import feature. Staging retains version17 for package gate; root bumps actual
release separately. User can explicitly **复制本版本示例 JSON** to system clipboard,
save as local JSON and import, so the sample always targets actual installed
version. No new permission or file write.

Bounded plan choices idle/walk/look/explicit cardinal KeepPose shift or explicit
signed teleport; fixed simulation dt20ms, 1..128 steps, 1..6000 ticks total,
≤32 window commands, expected exact move status. Wall bound separate 120 s
timed run; fixed dt is not a real-time FPS target or guarantee. Preserve actual
user-selected callback request target (continuous/30/60), no quality/pacing
change; one route phase per actual GL callback, no dropped scenario ticks.

Canonical fixed original native-generated seed2027, initial center−1,−1,
9 sections/one layer; no existing world file. Fresh native open → actual
context creation generation1 → valid viewport → actual zero-dt/zero-input
warmup with exact canonical spawn/angles/one verified cumulative draw →
timed runner. Direct benchmark frame API keeps 20ms dt even first idle tick
after a move (does not reuse normal roaming's zero-first-frame control
semantics). Move/verify exact status/proof; actual controller and GLES3 renderer
same old native API. No user movement/touch controls in dedicated scene.
Visible progress actual completed native frame-status count and independently
verified steps, no presentation FPS claim. Stop/return, focus loss, pause,
context recreation, actual size/pacing change, deadline, native error or
unexpected expected move result makes run invalid, no resume.

Terminal **复制报告 JSON** explicit local clipboard only. Distinct schema1
kind streaming_plan_replay; same exact valid/invalid fields as earlier model.
Invalid emits reason/progress only, no partial performance timings. Prescope setup abort reasons exactly start_proof, clock, interrupted, deadline, native_status; callback_target_hz omitted and zero completed/verified counts.
Actual native call/step wall boundary measurements are not GPU time,
presentation FPS, battery or whole-app PSS. No auto upload, no clipboard
unless tapped, no new permission. User can decide whether to share.

## File/launch/owner/lifecycle safeguards

- ACTION_OPEN_DOCUMENT content URI only. No getPath(), Intent payload bytes,
  persistent grants, raw source URI/name/path or exception logging. A worker
  holding the transient selected URI reads at most16,385 actual bytes from
  ContentResolver stream (length cap+1; handles unknown lengths/short reads/
  zero read), then parser rejects >16,384. No provider metadata trust. Exactly
  one outstanding process-wide read and bounded buffer; a user-selected
  provider can stall/sync independently, app itself has no network permission.
  No further queued reads during stall. Weak-reference result callback,
  exact one-use Activity picker/read token; cancel/stale result/recreation
  suppresses output, no auto launch. URI exists only for the worker's read,
  no persistence/retention for later use. Explicit plan data is immutable
  process memory only, cleared on non-picker pause/destroy or successful launch.
- Launcher WorldSlotGate OPEN_PREVIEW reserves same-visit authorization before
  starting actual Activity, exact rollback on launch failure; normal world
  open/create and existing typed viewer entry refuse while shared streaming
  native entry is pending/active/retiring. Shared StreamingEntryGate has
  ROAM/BENCHMARK typed tokens (old no-argument methods remain ROAM): stale
  wrong Activity cannot take another mode's pending handoff. Separate
  BenchmarkLaunch exact token/plan process-memory handoff, no Intent extras/
  Bundle/URI, no auto resume after process death. No overlap of benchmark/
  roam or launcher slot launches; existing CPU save/world state may remain
  in-process but no benchmark game-slot activation occurs.
- Nonexported StreamingBenchmarkActivity, same existing eight private native
  methods on StreamingPreviewActivity exposed via package-only Api accessor
  (no new JNI methods/exports), System.loadLibrary("voxelpreview") single
  original Rust DSO. No native bridge source changes. Existing native lock
  refuses another streaming CPU owner. All frame/move/verify/create/release
  on actual owning GL thread; worker open/close shared with roam.
- BenchmarkSession one-use owner/generation. Fresh exact open proof, one
  renderer creation attempt, no context reattach/reload if invalidation.
  Duplicate actual onSurfaceCreated marks old EGL known obsolete, cancels,
  no new renderer. Before warmup valid initial viewport updates allowed;
  after warmup actual dimension/callback target change cancels. GL owner,
  current scope identity, exact primitive dispatch token and trusted wall
  timing per action. Foreground initial startup absence allowed; any later
  loss irrevocably cancels. Android onPause never restarts after resume.
- 15s setup cap from BenchmarkSession construction, monotonic pre/post actual native open/create/warmup checks independent of late Handler. Actual late native completion invalidates instead of starting run; resources still must close. Separate 120s timed run deadline (monotonic actual GL call gate plus main Handler watchdog armed from checked runner start time).
  Native call already authorized may still finish after cancel or timeout,
  but no false pass or timing result. Explicit stop/deadline switches
  render requests off and queues exact release before pausing main-side GL
  view (does not synchronously block the watchdog on in-flight native call).
  On actual Android onPause, existing GLSurfaceView pause can wait; OEM/
  physically blocked native thread behavior still requires real-device test.
  GL preserve=false, knownStopped only after actual view.onPause returns or
  actual new onSurfaceCreated proves old context obsolete. Release exact
  current owner; if known retired and exact still-active generation1,
  explicit abandon (no GL deletes), verify same actual CPU pose/window/
  inactive generation then close. Native close rejects live active generation.
  Worker serial with open; late open canceled before GL still closes CPU.
  Never abandon unknown/live context or unblock another world on failed
  cleanup; user can restart process if cleanup cannot be confirmed. Exact
  native confirmed close releases shared entry; no world/save side effect.
- User-facing manual report/clipboard and return panel retained for terminal
  result; scene redraw requests stop, screen-on flag for actual active scene, cleared on terminal/onPause. Report does not include plan URI,
  filenames, session IDs, device/user identifiers, position or raw contents.

## Explicit recipe / staged checks

prepare-integration.py requires explicit destination Android tree and verifies
0.17 permission-free version+unique source anchors before writing. Copies
10 Java classes including typed replacement of StreamingEntryGate, plus
only narrow LauncherActivity, StreamingPreviewActivity package API accessor
and AndroidManifest addition. No version bump, native or signature in recipe.
The root release owner controls production later.

Actual staged source gate on copied Android tree (before separate production apply):
- 79 pure assertions: bounded InputStream max bytes/zero read, exact picker/
  read/consumption/stale/typed ROAM-vs-BENCHMARK handoff, one-use native owner,
  actual fixed20ms requested after move, late open/late authorized frame, pre/post setup clock/open/create/warmup deadline without Handler, truthful setup status errors, focus loss/resize/duplicate actual context/failure/known retirement and exact
  close gate. Fake native boundary, not actual device.
- 37 actual canonical combined 0.17 libvoxelpreview.so JDK -Xcheck:jni /
  Mesa software EGL pbuffer **Android-shaped BenchmarkSession** adapter tests.
  Two fresh sessions exactly same seven rendered step digests as independent
  plan prototype, actual focus/resize/known-retired cleanup. No host timing
  comparison/device claim.
- Existing plan117,402, existing roaming143+103 actual JNI/EGL, fixed-slot
  34,201, typed7,137, finite14,207+39 existing route assertions all rerun
  staged source PASS. Exact manifest/SAF/launch/JNI/no-persistence source gate.
- Full SDK35 Java8 compile, D8 min29 staged full DEX331,964 B and AAPT2
  manifest-only link/badging PASS, same package io.opencore.voxelpreview,
  version17/0.17.0, sole exported LauncherActivity and zero app permissions.
  This is a staged DEX/manifest test, NOT an APK built/signed/installed.
- Physical Android ARM64 still needs actual select/cancel/provider read,
  compatible/incompatible plan, launch/stop/background/rotation/pacing/
  timeout, exact GL owner cleanup, clipboard and actual frame/performance
  test before broad release. Host evidence is not device presentation or
  battery/GPU timing.

Run tests/run-stage-tests.sh <explicit-staged-android-tree> with optional
HOST_JNI_DIR=<canonical combined host DSO/classes> for actual host adapter.
Root explicitly approved narrow source application after independent review; versioning/packaging controlled by release owner.

Final independently approved staged compile used 79 pure +37 actual host adapter assertions and SDK35 Java8/D8/AAPT2, full DEX331,964 B. No APK generated by this recipe.

Root-authorized production source application used exactly the reviewed recipe; full Android source tree and manifest matched final staged freeze byte-for-byte before release-owner version update. Production-path tests and compile repeat the staged gates; no additional native, telemetry, signing or existing-save changes in this UI application. The already released 0.17 APK remains unchanged.
