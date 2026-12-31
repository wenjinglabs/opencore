# Isolated F256 native finite pack route, original 3D single engine

Source-only actual JNI candidate, **not** part of any production APK,
Activity/Worker, D224 SDK or previous SWD2 save namespace. Pins frozen
NWP2 finite durable source and all reviewed D224/default-presentation
dependencies. Uses the same original Rust controller, stamped signed 3D
owner, OriginalSession and actual GLES3 Presenter. No second game-engine
algorithm, no Minecraft/Java mod or asset execution, no physical phone or
Android display claim. The native route owns one CPU session lease and
one exact active EGL context generation/route under its independent state
mutex. Future application integration must coordinate a **single active
gameplay mode** with existing routes, not concurrently instantiate them.

## Sample and authority

One explicit authored NMOD1 sample, exact manifest fingerprint and registry
fingerprint returned in report. Fixed distinct world ID `OpenCore-NWP2-3D`
and caller-selected signed seed/centerXYZ/local feet. Trusted
framework-derived app Context `getApplicationContext().getFilesDir()`
only (no Java user path/URI/FD), same D224 path and strict guarded private
NWP2 directory proof. Explicit create grants 8 slate in 8 slots, nothing
else; explicit reopen loads exact one complete authoritative pair, with
no refill, hidden save, migration or previous fallback. One approved
item and canonical block state maps to original material7 amber; no
select-material API or arbitrary foreign raw IDs. Sole named recipe ID1
is `native_demo:make_amber_tile`: actual NMOD1 recipe consumes2 slate,
produces1 amber. Placement consumes1 amber on exact successful stamped
ray; deliberate destructive removal no drops/refund/grant.

Fixed-demo reopen compatibility guard after whole NWP2 validation and
before publishing CPU lease: exact8 slots, all final sparse delta values
0 or7, `slate + 2 × held amber + 2 × non-base amber entries <= 8`.
Proof for legitimate histories: craft conserves sum; placing into
non-base air uses one held amber and adds at most one non-base amber;
placing into removed naturally generated amber consumes stock without
adding that entry; destructive removal can only decrease or leave sum.
This bound does not prove history, authentication, reach of crafted valid
bytes, or survival/economy behavior. Generic NWP2 codec/store is unchanged.
A fake but CRC-valid overstock or unsupported final delta cannot open this
fixed route; no auto-clamp or content rewrite. The prior PairDurable open
may create the private namespace/lock and performs actual fsync/readback
of the unchanged authoritative primary before the demo-specific guard;
semantic rejection means no active CPU lease, not zero filesystem work.

Craft, placement and removal each require **one exact latest accepted
explicit EGL swap receipt** under lease/current GL generation/current
CPU scene+paired generation+disk-operation/immutable selection/actual
front token/default route/accepted sequence/expected attempt. D224
`with_gl_entry` and actual edit-time default draw/read same EGL,
config/size and exact source token validated again before action; stale
scalar/foreign owner refuses without consuming current authority;
actual accepted attempt consumes authority on success, miss, insufficient
stock, recipe/owner/budget failure. Craft does not advance scene or SWD2
revision but advances pair generation and revokes previous accepted
authority; fresh draw/swap required before another craft/edit.
Historical front or accepted swap metadata is not actual EGL liveness or
physical display proof. Pbuffer swap is actual EGL acceptance only.
The route MUST be used by an explicit EGL owner loop, never inside a
GLSurfaceView.Renderer double-swap callback. Surface dimensions 1..512
explicit test cap, no automatic downscale claim. Trusted contextLost
notification only after actual non-preserving EGL context destruction,
never timeout/queue failure/attempted takeover. Fault/retirement
uncertainty and generation guards reused unchanged from reviewed D224.

NWP2 save exact complete old bytes CAS, actual stage/fsync/single primary
rename/dir fsync/readback, fresh live complete pair verification then
SWD2 resident stamped ACK and pair saved horizon. Pair generation
(including inventory-only craft) is not SWD2 revision. Dirty/staged
blocks world shift; blocked store refuses movement, craft, edit/save,
shift or close; draw may show retained CPU scene but no accepted edit
authority while blocked. Explicit exact old/candidate reconciliation and
one-use volatile discard uses actual durable token; distinct explicit
clean-close-rejection/recovery consent requires exact same typed
obstruction/read-only recheck, normal close takes precedence after
repair. No disk write/delete/retry/promotion/fallback from release
consent. True confirmation values are test fixtures here; future UI must
bind them to an actual user decision. Source-only report has no claim
of Android presentation or player-world persistence beyond tested local
synthetic Linux store protocol.

## Exact JNI / report contract

Distinct `io.opencore.voxelpreview.FiniteScene3DPreview` with 26 scoped
`nativeFinite3D*` methods. The exact Java declarations and C shim are
generated in scratch by `prepare.py` from hash-pinned D224 declarations/
shim. Same D224 method argument order, with **d = pair generation, NOT
delta revision** in every horizon-taking method and fixed selection
serial1/material7. Replace D224 Select with:
```java
static native int nativeFinite3DCraft(long s,long g,long r,long d,long o,
    long selection,int recipe,long front,long route,long acceptedSwap,
    long expectedAttempt);
```
Recipe only1. Edit only action1 removal, action2 placement, material
exact7; action3 cannot be requested through Edit. Craft uses internal
action3 solely for historical receipt. Valid action return 0 changed;
1 actual ray miss (no mutation). Descriptor no-match/refused stale/
scope/BAD preflight no fresh attempt. Negative statuses unchanged D224
-1 BAD, -2 lease, -3 busy, -4 EGL/gen, -5 stale, -6 pending, -7
ticket/consent, -8 incomplete, -9 pose, -10 budget, -11 GL, -12 fault,
-13 uncertain, -14 internal, -15 no front, -16 surface, -17 config,
-18 dirty, -19 blocked disk, -20 store recovery/incompatible, -21
store IO/guard, -22 confirmation canceled, -23 empty, -24 exists/busy
store, -25 repaired clean obstruction (owner retained, normal close).
Added -26 insufficient stock, -27 recipe output no room, -28 item/
recipe policy. A valid actual failed stock/craft action consumes current
accepted stamp and records attempt status. All inputs/report limits
bounded; null Info = no known valid current lease/panic/invalid scope.

F256 returns exactly signed long[256], **not D224**:
- Base fields0..131 same positional CPU/EGL/owner/renderer/accepted
  receipt layout as documented in reviewed `multi-y-editable-jni/README.md`,
  but v0=3, v1 lease; v108 latest eligible private front and v119
  historical accepted swap source eligibility. v55 alone is historical,
  not presentable. 512 surface cap and 18-section owner.
- v132=2 finite paired durable extension; v133 live **pair generation**,
  134 saved pair,135 disk operation,136 exact prior pair gen,137 SWD2
  entry count,138 paired dirty (or dirty stamped owner),139 blocked,
  140 candidate flag,141 candidate pair gen. Prior/candidate SHA256
  components v142..149 four signed LE64 each. Saved/operation/CAS
  reports use **pair gen**, not old D224 delta rev.
- v150=7 immutable material,151=1 immutable selector,152 metadata
  current one-use action eligibility,153 attempt count.
- v154..168 existing historical attempt scope/result, action1/2/3;
  before/after live fields are pair gen. v169..181 actual stamped ray
  receipt ONLY (v169=1), same signed coordinates/local index/raw before
  after/actual SWD2 delta rev at v176/owner stamp; craft has no world
  receipt and no changed pixel claim.
- v182..190 dirty/blocked discard consent, v192..204 actual disk history,
  v200 changed,201 complete NWP2 wire bytes,202 named paired verification
  transient peak capacity,203 live delta backing,204 owner budget peak
  (not process RSS). v205 seed; v208..223 distinct clean recovery schema/
  actual historical clean close rejection/consent. Old reserved positions
  zero. Disk command scope contains live/saved **pair** generation.
- v224=1 finite stock extension, v225 live SWD2 delta revision,
  226 saved delta,227 actual Inventory process-local revision,
  228 slot count8,229 amber stock,230 slate stock,231 fixed recipe1,
  232 material7,233..236 pack fp signed LE64,237..240 pack-registry fp.
- If historical actual attempt exists v241=1;242 before amber,243
  before slate,244 before Inventory revision,245 after amber,246 after
  slate,247 after Inventory revision,248 after SWD2 delta revision,
  249 successful craft receipt flag,250 actual output count,251
  consumed count,252 before SWD2 delta revision. No attempt all zero,
  action1/2 (or failed/miss) craft flag/fields zero. v253..255 zero.
  Actual successful craft checks stock change (-2 slate,+1 amber),
  no owner epoch/scene/delta change and paired generation+1. Successful
  stamped place checks actual owner receipt + stock−1/delta+1/pair+1/
  scene+1. No-drop removal checks unchanged stock and stamped world
  edit. Actual refusal/miss verifies unchanged stock/pair/delta/scene/
  owner epoch. Unexpected invariant inconsistency latches uncertainty;
  no fabricated success. Treat historical receipt as historical:
  require exact fresh attempt and caller scope; no new receipt on
  stale/preflight failure. v152 is CPU metadata only, actual EGL gate
  rechecks before action.

## Bounds and source reuse

Same original regular owner caps 319668 payload bytes,39 slots,2 jobs,
18 committed hot sections =147456 payload bytes; tiny profile2
163960 bytes,20 slots,1 job, diagnostic profile1 disables cache GPU.
Same reviewed renderer V=16384, proof/diag scratch V×24, diag old/new
GPU logical2×V×24, cache CPU512KiB and GPU2MiB or0, actual attachment
logical surface×16. No second active original world; one static immutable
sample Pack + existing Registry, bounded parser, fixed inline inventory
304B and preplanned scratch, no growing raw item tables. Same NWP2 wire
max262784; +1 valid read cap, named explicit save proof transient upper
1313691 B plus live delta backing/owner pool/stack/store-stage inspection/
allocator/driver/caller copies. These are named/logical values, **not**
whole-process RAM/VRAM or measured phone performance.

`prepare.py` verifies exact prior manifests and generated dependency
leaves, copies only approved default EGL renderer extension and actual
edit-time surface guard, mechanically adapts exact D224 bridge with
small CPU facade, finite action invariant checks/report extension and
unique C/JNI names. Prior source not changed. Host fault hooks only
`scene_edit_jni_test`; normal ARM exact scoped exports, no fault helpers.
Host Java test uses actual JDK -Xcheck:jni, actual explicit Mesa pbuffer
EGL, independent flat RGBA and quantized D24 oracle and actual pre-swap
color; no Android UI, no physical display/phone FPS/power. Actual disk
tests use only synthetic private fixture dirs. Run `build-host.sh`
with verified RUSTC, JAVAC, JNI_INCLUDE and Mesa; `build-arm.sh`
verified NDK_LLVM r27c API29 link proof. No private user saves/assets.

`prepare-shared.py` + `build-shared.sh` are **isolated code size / common
module feasibility**, not a production patch: verify exact same shared
controller/owner/original/renderer source bytes except scratch absolute
#[path] rebasing, compile those modules once with both isolated route
adapters, compare 52 scoped JNI DSO with same old D224/new F256 linked
as separate Rust archives. Same shared actual host DSO tests old D224 and
new F256 sequentially and proves prior SWD2 file bytes untouched. This
demonstrates safe **code reuse**, not permission to expose two active modes.
Before any eventual app integration, centralize route lease/GL generation
ownership with one global active mode and retain existing ABI/production
regressions; avoid duplicate static compiled game modules and unnecessary
separate registries. ARM links are not runtime on ARM.

## Observed results (Dot cloud host and link-only)

Final isolated F256: 1,941 actual JDK/JNI checks, twelve exact RGBA8 and
quantized D24 frames (230,400 pixels per format), twelve actual accepted
explicit pbuffer swaps with exact pre-swap color; four crafts, three actual
stamped placements (including signed y=-17/-16) and one actual
destructive no-drop removal. Independent final source and actual rerun
passed. Exact ARM64 API29 standalone DSO **747,552 B**, 26 scoped JNI
exports, four 16KiB PT_LOAD.

Common source proof: identical 52 scoped exports in both ARM64 builds;
separate Rust archives **1,026,760 B**, one common module crate
**848,352 B** (178,408 B / 17.4% fewer native code bytes). Same actual
shared-host DSO old D224 full 37,912 checks, new F256 1,941 checks in the
same JVM sequentially, 12 old complete SWD2 primary files byte-identical;
existing independent D224 three-profile 4,034 checks also passed. This is
a code-size/ABI/correctness comparison, not whole-game or user-device RAM,
FPS, battery, latency, or physical-screen evidence.

Separate independent authored F256 profile gate retained and rerun against
both standalone and exact shared DSO: 1,126 actual checks, 9 exact RGBA8
and quantized D24 frames (172,800 pixels/format), 9 accepted pbuffer
swaps; profiles0 normal,1 diagnostic,2 tiny yielded identical final
pixels and complete NWP2 bytes. Tiny far shift refused budget−10 with
unchanged logical owner/stock/bytes. Both shared and isolated proofs
independently approved.
