# Original editable signed streaming preview — isolated production candidate

This is a narrow local creative demo, not a Minecraft/Java modpack runtime.
One fixed original world identity, same original shared Rust Game/controller,
bounded signed radius1 horizontal window (9 sections), one loaded Y layer0,
original seven opaque cube materials plus air. Missing/unsupported remain
blocking/deferred. No asset import, foreign executable code, networking,
survival inventory, automatic migration, second gameplay implementation or
unbounded world allocation. The read-only streaming and older creative/
typed/finite routes remain unchanged. This directory is source-only until
release integration is explicitly approved and reviewed.

## Explicit identity and actual durable saves

- One fixed app-local demo identity, seed2027. Explicit Create vs Open.
  Caller chooses signed center x,z; default UI(-1,-1), fixed local spawn
  8.5/1.01/8.5. Out-of-range coordinates rejected before namespace I/O.
  The strict initial pose may be occupied by actual saved edits. This
  refuses Open, no hidden spawn search, auto-create, deletion or previous
  fallback. User may explicitly choose another center for the SAME world.
- JNI receives the trusted app Context only and obtains framework
  getApplicationContext().getFilesDir().getAbsolutePath() itself. No
  user path/URI, external storage or untrusted descriptor. O_DIRECTORY +
  O_NOFOLLOW ordinary parent directory open, exact original filesDir
  same effective UID/GID and mode0700/0771 check, fixed dedicated0700
  child, same guarded SWD store and cooperative exclusive flock lease.
  Intermediate path components belong to trusted app framework, not
  a general arbitrary filesystem sandbox. Same-UID uncooperative
  namespace mutation remains outside store trust boundary.
- Actual frozen durable Rust bridge: exact prepared SWD1 revision and
  stamped owner ray mutation, clean/dirty gating on window shift and
  strict close, save full previous bytes CAS + fsync + authoritative exact
  Ready readback + private live-cell acknowledgement. No digest-only
  comparison, synthetic receipt or automatic save. Prior/pending bytes
  retained, exact old/candidate reconciliation only. Candidate revision
  visible but not acknowledged until trusted readback verifies.
- Explicit discard/reopen requires confirmation, exact lease/live
  revision/durable operation and chosen signed center. Reads only exact
  authoritative old/candidate primary; validates newly staged actual pose
  before replacing volatile owner. Invalid center rejected without I/O,
  occupied pose refused retaining active world and lease; durable
  operation serial may advance for a valid attempted disk operation.
  Selection resets1 on successful discard. No file rewrite.
- Explicit recovery abandonment after blocked/unresolved condition:
  prepare read-only token binds exact world/lease/current Info, latest GL
  generation, operation and unresolved reason. Ready exact old/candidate
  refuses abandonment and requires reconcile. Confirm token only after
  exact GL generation retired; recheck still unresolved, drop volatile
  CPU session and lease only. No file deletion, staging repair, retry,
  implicit reopen or clean-ack. Any unacknowledged unsaved edits may be
  lost, disk residue remains and future normal open refuses until
  separately explicitly recovered.

## Native ownership and reports

CPU session serialized by global Mutex, one static immutable registry/
palette. One active GL generation at a time; thread-local renderer with
actual current EGL display/context equality and monotonic generation;
old session/thread/generation cannot mutate gameplay, save, or claim
ownership after explicit retirement. Context generation never inferred
from recycled opaque handles. Release verifies actual owner context; a
genuine cleanup error latches until trusted actual context destruction.
A retry with cleared GL names cannot claim successful retirement.

ContextLost is a TRUSTED internal Android lifecycle signal: only after
non-preserving GLSurfaceView.onPause returned or actual subsequent
onSurfaceCreated establishes old generation destroyed/lost. Never after
a timeout/queue failure or simple deactivation alone. Native rejects
an attempt to declare still-current own live EGL context lost; native
cannot independently verify another thread's EGL destruction. Java must
ensure actual teardown of old generation; old unbound TLS CPU scratch
is dropped on its thread's next attachment/exit, never delete stale GL
names in a new context. Tests actual destroy before trusted retire.
No claim of phone lifecycle test; actual UI contract needs review.

Frame performs sanitized movement/look/jump only then actual GLES3.
Ray edit is separate explicit remove=1/place=2, no movement/look,
requires exact expected live revision, durable operation and window
transaction serial. Selection only1..7. Move mode0 KeepPose,1 explicit
teleport to chosen center spawn; no change for same center KeepPose.
Failed move/edit/discard does not publish a new world/pose. Rendering
failure may occur after legitimate movement; does not imply rollback.
Disk operation allowed from owning GL thread or worker with g=0 ONLY
when no active GL generation. No disk check per frame. Explicit strict
close requires ref exact revision/op and retired GL, preserves lease on
failure. Every save/reconcile/discard UI command reads authoritative
result again (including errors) rather than assuming current horizon.

Exact JNI declarations are in tests/io/opencore/voxelpreview/
EditableStreamingActivity.java (host signature fixture only, never APK
Activity or framework source) and native/jni.c. New15 JNI exports:
open, renderer create, frame, select, edit, move, save, reconcile,
discard reopen, release, ContextLost, close, prepare abandon, abandon,
info. Open returns positive lease or negative status; prepareAbandon
returns positive token or negative status; other commands return 0
success or these stable negative values:
`-1` invalid input, `-2` stale lease, `-3` busy, `-4` stale/foreign
EGL generation, `-5` rejected signed move/blocked pose, `-6` GL failure,
`-7` internal, `-8` no change/ray miss, `-9` dirty, `-10` blocked save,
`-11` stale revision/op/window/digest/token, `-12` empty, `-13` recovery
required, `-14` unavailable/I/O, `-15` incompatible, `-16` corrupt,
`-17` confirmation required, `-18` budget, `-19` edit refusal,
`-20` already exists/Ready, `-21` exact old/candidate Ready (reconcile
rather than abandon). Actual store errors may return more specific
status with blocked Info; status alone never proves acknowledged state.

Fixed authoritative long[64] schema1:
| Index | Meaning |
| --- | --- |
| 0..10 | schema, lease, active generation or0, last generation, operation, live revision, saved revision, last verified revision, delta entry count, blocked reason0/1 store/2 readback/3 ack, pending revision or0 |
| 11..14 | old authoritative SHA256 as four raw little-endian signed longs |
| 15..18 | pending SHA256 same encoding or all0 |
| 19..27 | centerX, centerZ, radius1, layer0, window revision, selected material1..7, dirty0/1, successful frame count, draw valid |
| 28..39 | known faces, deferred faces, unsupported cells, draws, rebuilt, hits, upload bytes, cached GPU logical payload, transient GPU logical payload, scratch backing, cache entry backing, cache entries; zero when draw invalid |
| 40..47 | resident count9, staged count0, resident payload, peak reserved, metadata backing, peak retained, preflight peak, delta backing |
| 48..53 | global x/y/z IEEE64 bits; yaw/pitch/vertical IEEE32 raw bits unsigned |
| 54..60 | edit receipt0/1, exact signed keyX/Z, cell index, before, after, revision; entire group0 if absent |
| 61..63 | reserved0 |

Last successful drawValid may remain from an earlier frame if bad input
or stale call rejects before GL; disk horizon can change without new
pixels. UI must require actual success and increased frame serial under
same exact lease/generation/window and durable horizon before displaying
fresh diagnostics. Do not infer fresh draw or successful save from a
historical draw flag. Edit receipt bound to exact deliberate result;
must not infer replay of last receipt as a new edit.

Logical limits: 9*8192=73,728B resident payload; owner peak reserved
155,708B, staged preflight bounded by existing owner proof; 16,384
total delta entries, max wire196,716B (+1 store EOF-proof read capacity).
Derived cache ≤2MiB logical GPU payload + one transient section; one
scratch dynamically grows to exact safe maximum147456 float vertices
(3,538,944B worst-case logical capacity), not preallocated or duplicate
full-world mesh. Old context TLS may retain bounded scratch until old
thread reattaches/exits; no PSS or driver allocation, battery, FPS or
physical ARM performance claims.

## Evidence and reproduction

Frozen durable bridge itself: 81 actual host tests incl exact SWD store
process cuts, actual EGL color + quantized depth oracle, private receipts,
full max readback/recovery. Independent 9,732,096 exact cells in prior
source-only proof. This integration mechanically attaches Android child
to frozen durable files; generate.py checks all exact source SHA-256
pins. Existing root store, controller, delta and renderer unchanged.

- Actual host JDK -Xcheck:jni / Mesa GLES3 main suite1830 checks plus
  second JVM281: original ray remove/place amber, changed visible
  pixels, actual fsync/CAS and exact digest/bytes incl previous, held
  lease across second JVM Busy, exact saved pixel reopen and revert/save,
  stale op/rev/window/digest, wrong current and stale generation,
  legitimate far signed teleport, nonpreserving actual context teardown,
  actual GL cleanup failure latch, explicit recovery-abandon without
  file write/delete, unresolved reopen refusal. Actual ray places cube
  in default spawn, saves; default reopen fails -5 preserving bytes,
  explicitly chosen alternate opens same world; explicit alternate
  discard/reopen safely refuses occupied pose or succeeds valid target.
  Authored full16,384-entry canonical wire196,716B exact Ready load,
  actual no-op save, actual full-cap new edit budget refusal retaining
  live/store state, strict close.
- Independent actual JDK/EGL88 checks: multiple GL owner threads, old
  actual EGL destroyed before trusted loss, replacement generation and
  old TLS stale frame/edit/select/release all refused; exact saved bytes
  and pixels, wrong-context disk actions and old report semantics.
- Same JVM one libvoxelpreview.so: actual editable place/save and close
  do not change prior read-only world pixels/pose or original legacy
  VXL bytes/material/slot, all three render.
- Prior actual old JNI tests on same linked DSO: typed viewer/inspector,
  creative, multi-slot, finite pair two JVM, native declaration and
  read-only streaming14,696 checks, all pass. Old code/ABI preserved.
- Exact four-file proposed production patch, no production modifications
  in this experiment. Canonical independent A/B closed198 source paths
  (prior180 + exactly18 in release-closure-extra.txt; typed standalone
  dependency allowlist unchanged) actual ARM64 API29 DSO bytes identical
  976,784B SHA256
  fdf8e4ea24e53686f26aa1eccbb7289096c1f0f36a3e1e0806c58ba60c98d81a;
  old37 + new15 exact scoped JNI exports only, four 16KiB PT_LOAD.
  Existing single DSO 797,056B -> +179,728B (~22.5%); no new APK library.
  No combined Rust std duplicated exports or test EGL helper in APK.
  Source-only evidence, not installed or physically run on Android.

Reproduce standalone candidate combined source:
```sh
export RUSTC=/path/to/rustc
export NDK_LLVM=/path/to/ndk/r27c/toolchains/llvm/prebuilt/linux-x86_64/bin
./build-combined.sh /tmp/editable-arm
export JNI_INCLUDE=/path/to/host/jni/header
export JAVAC=/path/to/javac
./build-host.sh /tmp/editable-host
```
The actual canonical production recipe is production.patch, applies
against current frozen0.18 native scripts and exact generated source;
do not apply without review/authorization. After integration run the
existing extended voxel-opt/typed-inspector-qa/run-host.sh plus exact
durable prior suite. Results text only, no binary/user files/maps/secrets.
