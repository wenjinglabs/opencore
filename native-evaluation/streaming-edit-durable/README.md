# Actual durable original editable streaming world (isolated host proof)

**No production change/APK, no actual user saves or Minecraft data.**
0.17 read-only remains unchanged. This joins pinned editable signed-world
bridge, root SWD1 flat delta, separate guarded durable store and anchored
filesDir adapter using the same exact Delta types and original shared
Game/Owner. generate.py verifies frozen bridge f069272, store 4978cad,
filesDir aace0fc source hashes, then attaches a child trusted durable
module to frozen SectionWorld adapter (one path adjustment for inherited
tests). No public clean-ack bypass or synthetic save receipt in the
durable API. Exact root store/filesDir sources path-included, not forked;
test-only self-alias resolves their original crate references to shared
types. The sole root-name test compatibility shim preserves the inherited
filesDir standalone subprocess test when included under a module.
No production fault injection: existing QA store checkpoints are
cfg(test) only.

## One leased authoritative world

Trusted anchored framework-like filesDir ordinary directory FD, exact
same euid/egid and mode0700 or0771 as checked by existing QA adapter.
Fixed opencore-swd-private-v1 0700 child and nested
streaming-world-delta-v1 guarded store. No path supplied by untrusted
content, no chmod of framework directory, no old VXL/VXS/NWP paths or
implicit recovery. Existing store cooperative exclusive flock lease held
for the entire live DurableSession; creation/updates use checked no-clobber,
fixed paths, fsync and exact readback. Same-UID uncooperative external
mutation remains outside store's security trust boundary. Test fixtures
only create their own temporary0771 parent.

- Explicit create validates exact original generator/registry, nonzero
  local world instance ID, seed, requested Frame and actual valid Game
  pose before opening namespace. Only explicit empty revision1 SWD1
  create on truly Empty; no overwrite of existing/incompatible/residue.
  Load freshly committed Ready primary exactly then private bridge ack.
  Failed/indeterminate creation does not return a live success; caller
  must explicitly inspect/open validated authoritative primary, never
  automatically try create again or promote another file.
- Explicit open only Ready authoritative primary through existing store;
  exact identity/revision/all canonical delta entries and generator base,
  actual materialized owner from candidate bytes, explicit pose with no
  fallback. Retain full exact authoritative prior bytes and digest while
  lease held (not just digest).
- Movement/look/jump and exact current revision ray edit delegate to the
  verified bridge; prepared delta + actual stamped owner mutation atomic.
  Read-only movement within current window remains available when blocked;
  edit, save, window shift and close refuse unresolved state. Global
  saved revision / owner dirty still gate movement of loaded window.
- Explicit save requires live revision and last verified old SHA-256
  digest from caller; digest is only stale-command guard, actual store
  CAS compares every byte of trusted retained old SWD1. Prepare sealed
  candidate exact wire, verify every hot resident cell. Store update
  syncs and independently verifies publication; adapter also calls
  actual Ready load and checks full identity/revision/entry count/bytes
  plus candidate digest, then invokes private bridge acknowledgement.
  Only after exact ack advances saved revision replace retained prior
  bytes and publish receipt. No-op still checks exact old and readback.
  A store error or readback/ack failure blocks further edit/shift/save/
  close; retain pending candidate and prior bytes. Never blindly retry.
- Explicit reconciliation of blocked state rereads authoritative Ready
  primary: exact pending candidate -> private exact ack/commit receipt;
  exact prior -> retain unsaved dirty live revision, allow separately
  requested save retry; any other bytes or non-Ready status remains
  blocked. No staging deletion, previous-file promotion, rewrite or
  automatic fallback. Operation serial increments on explicit
  disk attempts to invalidate old confirmation tokens.
- Explicit confirmed discard/reopen validates current live revision and
  operation serial, reads exact Ready old or pending candidate only,
  stages new actual Game/Owner and validates requested pose before
  replacing old. No save write or hidden spawn. Failed pose/rebuild
  retains old live state and lease; temporary old+new owner memories may
  coexist during validated replacement (only one published active Game).
- Ordinary close returns ownership on refusal, preserving same lease:
  requires no blocked state, clean global and section revisions, exact
  still-Ready previously verified primary readback under held lease.
  Abrupt process termination/RAII drop releases flock but cannot save
  unsaved volatile edits; no guarantee against forced kill/power loss.

## Separate explicit abandon for unresolved recovery

Strict close remains unchanged. Source-only host Runtime binds exact
CPU lease and actual renderer generation, no mutable CPU escape.
A distinct confirmation token can be prepared only while blocked and
currently unresolved disk state; Ready exact old/candidate refuses token
and requires explicit reconcile. Token binds full exact world identity,
process lease, current operation/live/saved revision, last verified and
pending digest/revision, and latest renderer generation. At consumption,
require explicit confirmation, exact same token state, actual owning
renderer retirement for same generation and fresh still-unresolved
read-only status. No disk mutation, retry, staging deletion, fallback,
clean ack or implicit reopen. Success drops volatile Session and
cooperative lease; receipt flags unacknowledged edits discarded, does
not assert which disk write persisted. Next explicit open still requires
validated Ready primary. Residue remains for separate explicit checked
recovery operation. Wrong world/lease/stale operation/gen/active renderer/
unconfirmed all preserve state and lease.

Runtime GL resources are !Send and actual owner-context checked.
No same-pointer generation inference across EGL recycle: caller must
release while original EGL generation current, before context destruction.
Actual wrong-context release returns before GL work and can be retried
after exact owner restoration. A real cleanup error latches failure;
a second empty local deletion cannot certify retirement. Source-only
host Runtime proves successful owning cleanup, not trusted Android
context-loss callback. **Future production Android generation-specific
known context loss retirement must be integrated and reviewed before
enabling this action**, including cleanup failure; do not trap user
in a shipped route or silently declare old names retired. Test teardown
after actual context destruction is not explicit abandonment success.

## Bounds and exact memory accounting

Same bridge saveable limits formula and 16,384 maximum delta entries;
hard exact max wire196,716B. Existing store reads file length+1 to verify
EOF, so accept actual read capacity at most196,717B, never reject valid
full-cap wire due that one extra byte. Check wire length and capacity
separately at every open/reconcile/save/close/recovery/discard boundary.
One retained authoritative prior Vec and at most one sealed pending
candidate; no duplicate full-world mesh. Bridge SaveAckMemory bounds
owner payload/metadata, delta backing, candidate plan capacity, readback
logical length, both section snapshot buffers. Durable receipt further
charges actual prior Vec capacity and loaded capacity minus its already
counted logical length (including extra EOF byte). Store's earlier
inspect/stage/sync/codec buffers are separately bounded by store; raw
allocator/stack/driver memory and process PSS not inferred. Digest guard
uses original SHA-256 implementation, not cryptographic authentication
or alternative to exact byte comparison.

## Reproduce and observed proof

Verified Rust1.97, Linux x86_64 Mesa llvmpipe EGL pbuffer160×120.
```sh
export RUSTC=/path/to/rustc
./run.sh /tmp/durable-stream-proof
export NDK_LLVM=/path/to/ndk/r27c/toolchains/llvm/prebuilt/linux-x86_64/bin
./run-arm.sh /tmp/durable-arm
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings \
  -Clink-arg=-l:libEGL.so.1 -Clink-arg=-l:libGLESv2.so.2 independent.rs -o /tmp/durable-independent
/tmp/durable-independent
```
Only authored temporary app-like0771 directories with private0700 child
and original synthetic generated worlds. Actual durable store fsync,
CAS, exact readback and exclusive lease on host; no user save locations.
Host processes and independent actual EGL contexts (not Android/JVM
runtime). Process crash cuts use actual QA store test-only checkpoint
exit, not electrical power-loss or real device filesystem test.

- 81/81 final actual combined Rust tests PASS including inherited QA store/filesDir,
  frozen bridge/owner/controller/delta, actual durable and recovery tests.
  Original signed seam ray puts amber7, actual exact save rev2, another
  independent host process under fresh owner/EGL loads exact amber bytes
  and same RGBA8+quantized D24 pixels, removes/reverts and saves rev3,
  fresh reopen renders exact base. Authored scene digest base
  0b01efbbdd1ecf89, placed f289cbb8b551b028 (host pixels only). Independent flat geometry oracle in
  each pixel comparison; dirty close retains lease, child lock Busy,
  exact stale revision/digest refusal, confirmed discard valid/invalid
  pose, foreign identity, no implicit create, no-op save unchanged.
- Actual process exits at pending-fsynced (prepublication residue,
  primary old/missing, future explicit open refuses), update-published
  and update-readback (after publication exact candidate Ready and fresh
  Game loads it), create-published (explicit Ready rev1 reload).
  In-process actual Indeterminate after publication reconciles exact
  candidate; prepublication pending residue refuses load/save/shift/
  close, test separately performs explicit exact stage discard then
  reconcile prior, retains dirty until separately requested save.
- Full authored16,384 entries max wire actual store CAS/open/no-op,
  actual ray remove to16,383 save, place back to full and postpublication
  Indeterminate; exact candidate reconciliation at capacity196,717,
  strict close and confirmed discard/reopen. No silently lower entry cap.
- Explicit recovery-abandon tests genuine wrong current EGL context/
  generation, active GL/stale op/foreign lease/unconfirmed refuse.
  Successful exact owner-context release then confirmed fresh token
  releases lease and discards unacknowledged memory, leaves primary
  and pending bytes exact unchanged, next explicit open refuses
  RecoveryRequired. Ready exact candidate blocks abandon; reconcile
  instead. Actual GL error cleanup latch prevents false retirement.
  Separate test-only exact stage cleanup, then new Ready open restores
  prior authoritative original; not part of abandonment action.
- Independent review actual durable source replay also verifies original
  generator + sparse state via independent CRC and all resident cells/
  exact store bytes through repeated saves/moves/reopens and full-cap
  strict close: independent rerun 47 edits/1553 misses/215 dirty refusals,
  128 actual fsynced CAS saves +128 signed/far moves, 9,732,096 exact
  resident cells and8 leases. Exact16,384 entries max read capacity also
  passes actual reopen/no-op/strict close. Source-only proof retained.
- ARM64 API29 DSO compile/link probe includes real store openat/flock/
  fsync/renameat and original Game/Owner/SWD1/GLES rendering/ack and
  recovery source path; four 16KiB PT_LOAD alignments, only one probe
  export. Never invoked on Android or actual user directory. No APK,
  phone installation, FPS/power/sustained latency, PSS, game/modpack or
  physical power-loss claim.
