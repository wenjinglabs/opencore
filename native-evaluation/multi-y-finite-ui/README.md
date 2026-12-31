# Fixed finite F256 native sample, strict typed Java session (isolated)

Source-only experimental controller for the already reviewed original Rust
multi-Y finite route, **not a production Android Activity, APK, manifest,
JNI ABI change, renderer, new game engine, Java Minecraft compatibility,
general modpack installer, or telemetry change.** The only content is the
authored NMOD1 sample with one named recipe, native_demo:make_amber_tile.
No external game assets or user save. Existing frozen F256 native and
common module source unchanged. Dot cloud host only.

## Strict report and fresh transition

FiniteScene3DInfo is an immutable length-256 schema3 decoder. It preserves
the frozen D224 common CPU/owner/renderer/actual EGL metadata checks from
exact SHA 71282587… (no old D224 packet accepted), with finite extension
semantics:

* Fixed authored pack fingerprint
  09d92d4377e8432e875427b10da6f8d7948c867cddf69422a4fc772b137a5c27 and pack
  registry fingerprint
  a63d3734c68f4c134175b3fc3809c35680bdf01b559a274183f15a76d99fedfd,
  fixed material7, selection1, recipe1, eight slots. Exact signed LE64
  fields, cloned immutable packet/digests; no arbitrary content ID
  coercion. Held stock satisfies amber0..4, slate0..8 and 2*amber+slate<=8.
  That is a metadata check, not proof of full history or a count of amber
  in world cells. The native fixed-demo open separately checks actual
  complete pair and non-base amber entries.
* Pair live/saved generations, operation and SWD2 delta revisions remain
  distinct. Pair may advance without world edit on craft. Current pair and
  delta horizons ordered, saved/dirty consistency, process-local inventory
  revision, exact previous/candidate digest and bounds. Fixed8 NWP2 wire
  is 416+16*entry_count, up to 262560 B; the generic native format admits
  other slot counts but this sample does not. Snapshot proof capacity
  checks use fixed8 wire minimum (four wire buffers, minimum old pair
  and inner records as derived) and frozen named upper 1313691 B, not
  allocator/RSS or drive capacity. The report cannot establish disk
  integrity by itself.
* Historical attempt: action1 no-drop removal, action2 paid amber stock
  placement, action3 single named craft. Craft −2 slate/+1 amber, inventory
  revision+1, pair+1, same scene/owner epoch/delta, no ray record or
  fabricated changed image. Placement consumes exactly one amber,
  increments inventory/delta/pair and actual scene epoch, exact stamped
  ray 0→7. Removal nonzero→0 with no refund/drop/inventory change. Actual
  failure/miss preserves stock/pair/delta/scene/epoch while consuming
  one attempt; craft cannot report ray miss. Historical stock, delta and
  pair match current state because the fixed native route has no mutation
  except those attempts; subsequent movement, save or reconciliation
  cannot alter those live values. Native may clear history on uncertainty;
  absence is never fresh success.
* FiniteScene3DActionProof additionally compares **exact before and after**
  frame/route/swap/owner/generation/visit-related command horizon,
  attempts, pair/delta, stock, inventory, disk and counters for accepted
  actions and paired save/reconcile operations. These are a necessary
  semantic predicate, NOT a mintable dispatch/consent token. The generated
  Route must additionally bind exact current command object, authorized
  worker, Visit/focus and consumed completion to actual native calls.
  In particular, native full old-byte CAS and readback are authority;
  digest-only Java comparisons are not a substitute.

## Process-owned contract and later UI wiring

prepare.py verifies the complete finite native source manifest, exact
D224 owner-glue/route/manual predecessors and reviewed shared gate. It
adapts the same proven worker/dispatch/retirement Java scaffolding in
scratch with the distinct F256 Info/ActionProof and exact 26 finite JNI
declarations (identical to reviewed native-generated source). It adds
only FINITE3D after the otherwise exact EDITABLE3D gate, preserving all
old modes. No actual shared launcher file changed. Source-only gate can
also derive the same bytes from the exact previous gate.

* Future launcher passes its **one shared process StreamingEntryGate**
  (the same instance as ROAM/BENCHMARK/EDITABLE/SCENE3D/EDITABLE3D) to
  FiniteScene3DEntryHandoff. Explicit offer(false) then exact claim permits
  one process binding. Constructor
  FiniteScene3DManualSession(handoff,entry,cpuWorker,nativeCalls,loop,main,cpu,parkedCheck)
  binds its own Route, Execution and CpuPort exactly once to that entry;
  another session cannot bind it. There is only the existing strict
  EglOwnerLoop, no alternate context/route or second game engine.
  NativeCalls is fixed trusted FiniteScene3DJniCalls from app Context,
  not user code/paths/URI/FD. No native call before exact explicit open.
* Claim exact Visit on the main thread, foreground true, then explicitly
  open/create (fixed initial grant 8 slate) or reopen (no refill/hidden
  grant or fallback). Explicit exact SurfaceLease attach and acquire.
  Deliberate typed controls/moves and fresh private DRAW→PRESENT. Only
  current delivered accepted EGL frame authorizes one manual Action.craft()
  (recipe1), Action.edit(2) stock placement or Action.edit(1) no-drop removal.
  An accepted failure consumes the same attempt; no automatic repeat,
  grants, select material, arbitrary recipe, save, placement or removal.
  This is manual source-only UI, not the separate interactive study.
* Keep one exact process binding when dirty/pending/unknown or retired but
  still holding CPU. Foreground false revokes view/receipt; existing
  strict SurfaceHolder barrier must perform real owner revoke/drain and
  deliver exact retirement proof. Timeout is never proof. Unknown or
  incomplete cleanup retains exclusion. Then call session.detach(visit)
  and handoff.detach(entry,session) after verified detach. A dirty parked
  session resumes only by offer(true)/claim of the same object and same
  existing bound session, not a fresh constructor or Intent extra.
* Only the **bound session's own actual cleanNoLease** can release the
  gate after exact detach/parked release; caller cannot pass a Boolean
  clean claim. Exact never-bound offer may be abandoned separately before
  any session/native binding. When actual CPU/GL are clean, dispose the
  trusted worker with exact loop cleanup and release the process context.
  Test gate mutual exclusion does not mean native classes are a security
  sandbox against untrusted package code: UI must always use one shared
  gate rather than bypassing it or constructing a separate one.
* SAVE, RECONCILE and CLOSE require actual retirement, explicit current
  typed command. Native gets pair generation (never delta), exact prior
  digest and actual full pair CAS. While dirty/blocked do not auto-shift,
  change stock, retry, split pair files or silently repair. Known result
  readback only updates authoritative state, never manufactures fresh
  success. Separate newly delivered inline Modal for volatile discard or
  clean close obstruction recovery, independent deliberate yes/no, exact
  Visit/focus one-use and current native token. Focus loss invalidates;
  new prompt required. -25 repair retains CPU and requires separate
  normal close, no file delete. Async dispatch uses exact approved manual
  gate: initial acknowledgement plus at most one same-result wakeup,
  no native repeat, uncertain callback retains the process.

## Reproduction

`./run.sh` checks all pinned generated outputs, runs pure Java synthetic
F256 structure/transaction and gate/bound-session/malformed-result tests.
Optional ANDROID_JAR type-checks Java8 source without a production Activity.
For actual native tests use the pinned previous Dot cloud proof artifacts:
```sh
ANDROID_JAR=/path/to/android.jar \
F256_HOST=/path/to/semantic-host \
F256_SHARED_HOST=/path/to/shared-final ./run.sh
```
The script verifies each exact DSO/helper class hash (old frozen F256
standalone and common D224/F256 host). It instruments ONLY the original
host and reviewer-profile test's exact Info helper to validate every
observed F256 packet and directly adjacent accepted attempt or paired
disk transition, without changing native calls or fixture/assertions.
It additionally drives the new generated finite manual session on actual
JNI/Mesa. Actual fixtures use disposable private dirs and explicit
pbuffer contexts, no physical phone, UI, user save, or network. Neither
shared code-size proof nor this source test enables simultaneous
gameplay modes; the new gate proof is explicit exclusion. Results only
counts/pass lines, no raw packet or saved-world bytes. Named bytes are
not physical memory; no FPS/power/Android latency claims.
