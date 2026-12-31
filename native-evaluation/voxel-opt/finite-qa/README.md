# Production native finite demo JNI/EGL gate (0.15 candidate)

This is one new explicit separate original finite crafting test mode
(external slot4, internal NWP1 pair slot1). The shared generic Game
controller, original legacy/VXL1 and all three VXS2 typed creative slots
are preserved. No Java mod execution, arbitrary imported modpack, full
survival/drop/refund or physical mobile performance claim. No APK version
bump in this native change; UI coordinated independently.

## Native boundaries

Framework filesDir path only (bounded absolute, no parent traversal,
final nofollow, UID/GID must match process, no world write; normal AOSP
0771 parent supported). Create/open fixed separate
`finite-demo-private-v1` child with mkdirat then nofollow actual dirfd,
owner UID/GID and exact mode0700 check, fsync parent. Reviewed PairStore
uses its own fixed `native-inventory-world-pairs-v1/pair1.nwp1`, lock,
exact-old NWP1 complete CAS, previous complete backup, no-clobber rename,
truthful errors. No migration/copy or path overlap with existing legacy
or VXS2; no silent fallback/recovery. User-approved fixed new demo starter
slate4/amber0/four inventory slots, exact two approved original materials,
recipe slate2→amber1. Codec-valid foreign/overstock data is rejected, not
refilled. On reopen count both placed custom world cubes and inventory,
slate+2×amber<=4. This bounds finite stock without claiming tamper-proof
provenance; same-UID malicious modifications not authentication.

External slot4 active state owns one finite native Game<FiniteWorld>,
one pair Session+Pack/Catalog, one exact CAS prior bytes, one held dedicated
store lock. Never simultaneously retain a VXS2 typed active and finite
active; original legacy Game remains resident unchanged as previous release.
Switch to other slot only when clean (explicit save or confirmed reload).
Same-path same finite active resumes current in-process dirty session (not
a durable-ready status); different path denied, other process lock Busy.
Status worker calls independent of GL owner, mutation/game APIs check
current game generation and exact EGL context. Finite frame additionally
checks exact owner before movement or block pulse; wrong owner never steps.
Existing legacy and VXS2 material/packed/save/reload routes deny finite
and retain original behavior. No new render path; finite uses the same
existing exact typed float reference face/color/CCW mesh helper, VXS2's
optimized table route unchanged. Finite craft/selection only updates
inventory/selection, not geometry revision. No per-frame inventory
getter/JNI polling by native logic. Actual placement uses shared reach/ray/
overlap/empty gate and bound finite token; no stock is a nonfatal frame,
not silent free item. Remove is deliberate destroy/no drops/refunds,
not survival. Explicit synchronous GL-owner queued save/reload/craft,
no per-frame I/O; caller resets timing window around operations.

- Launcher `nativeFiniteStatus(filesDir)`: 0 empty,1 durable-ready,
  2 recovery-needed,3 malformed/corrupt for expected codec,4 unavailable,
  5 incompatible stock/identity,6 active same-path in-process session,
  7 busy other lock. `nativeCreateFiniteDemo(filesDir,seed)` no overwrite.
- Existing GL `nativeActivateSlot(filesDir,4)`, `nativeActiveSlot` returns4.
- `nativeFiniteInfo()` returns int[6] [slate,amber,selected(1 slate/2 amber),
  dirty0/1,needsReopen0/1,lastAction(0 unchanged,1 changed,2 no stock/
  insufficient recipe,3 blocked)] or null wrong owner/inactive. Last action
  sticky until another action/craft/selection; idle frames no getter or
  marker reset. Selection resets marker. `nativeFiniteSelect(1/2)`,
  `nativeCraftFinite()`, `nativeSaveFiniteDemo()` (no path), and
  `nativeReloadFiniteDemo(confirmedDiscard)` explicit same primary.
- New result codes alongside existing 0..10: 11 incompatible,12
  indeterminate,13 insufficient,14 needs reopen. Dirty or stale reload
  requires explicit confirmed discard; only a fully valid clean
  same primary can replace pair. Failed reload old pair retained. On save
  failure preserve in-memory pair, block mutations/craft/save retry until
  explicit validated reload (movement and rendering only); no reset/
  automatic stock grant, no unknown recovery path.

## Actual host verification

Build/run with actual Rust native source + C JNI + real JDK and surfaceless
Mesa EGL, no mock controller/render. Host JNI stand-ins for APK classes
declare only JNI signatures; Android UI separately tested by UI agent.
`FiniteDemoGameTest.java` operates on isolated temporary fixture files,
including a test-only deterministic original floor and reachable support
constructed by changing synthetic valid pair cell bytes+CRCs before
activation. No such raw import API in production.

- 36 existing native Rust unit tests passed.
- Actual old Java/JNI typed inspector, typed viewer EGL, NMOD inspector,
  creative materials and VXS2 slot tests all passed unchanged; original
  VXL1 and VXS2 bytes exact.
- Phase1 actual file creation AOSP-style parent0771, no overwrites, invalid
  codec-valid over-inventory and over-placed-custom stock reject;
  actual selected finite controller ray, two slate placements, player
  overlap rejection, deliberate no-drop removal, slate2→amber1 recipe and
  actual amber pixel check, no-stock nonfatal; dirty switching refused,
  confirmed discard reload exact old primary only; exact complete joint
  save, previous backup, injected exact-byte CAS conflict stale gate,
  corrupt reload refused, explicit valid reload. Active6 same process
  resume vs other real JVM lock busy7; foreign EGL context and stale
  generation cannot mutate or read finite info/act via native frame.
  Existing VXL1/slot2 VXS2 exact unchanged.
- Phase2 independent JVM after first exits: durable ready, no recreate,
  reopen exact committed bytes with zero remaining stock, no refill,
  failed recipe/place and no-op save unchanged.
- Actual original-controller movement 30k per-step bitwise pose/yaw/pitch/
  matrix parity and paired CPU in ../../native-finite-game/movement.csv;
  no phone frame performance claim. Finite frame extra EGL owner check
  and shared reference mesh were not claimed faster.
- ARM64 Android API29 final cross-link + 16KiB ELF alignment, exported
  JNI contract checked. No actual Android filesDir/phone install,
  graphical or physical power-loss verification.

Reproduce: `RUSTC=<verified rustc> NDK=<r27c> JAVAC=<verified javac>
./run-host.sh <new-output-directory>` from this directory; uses existing
typed-inspector-qa/run-host.sh for old regressions first, then two JDK test
phases with a private temp root. Host JDK may require existing javac wrapper
where standalone executable absent. No private user paths/inputs.
