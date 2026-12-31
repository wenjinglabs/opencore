# Narrow typed-slot adapter for the one original engine

**Host prototype, not Android installation or device crash evidence.**
Existing legacy `World`/VXL1 and checked Store format remain unchanged.
The production engine can use a single generic controller with typed storage
variant; no new simulation or Java fallback is added here.

## Safe directory and exact persistent state

`AndroidStore::from_trusted_files_dir(&Path)` accepts only the engine's
framework-provided internal Context.filesDir (absolute, <=4096 bytes, no
parent traversal, no final symlink); never accept paths from user/mod input.
Alternative `from_parent_fd(File)` consumes an already trusted parent.
Parent must be an actual owned app-UID directory, never world writable;
group write accepted only for its same effective GID. Android AOSP
[ContextImpl Android16-qpr2](https://android.googlesource.com/platform/frameworks/base/+/android16-qpr2-release/core/java/android/app/ContextImpl.java#843)
uses mode 0771 for framework private filesDir. This parent exception is
required for normal Android use; child still strictly private 0700.
Otherwise fail closed, not chmod or silently switch directory. Child is
always the constant `native-world-slots-v1`, mkdirat0700 then anchored
openat O_DIRECTORY|O_NOFOLLOW|O_CLOEXEC|O_NONBLOCK. Existing symlink,
non-dir, foreign/not-private child fails. Parent fsync before returning
successful Store. Android-specific parent ownership/mode and actual
filesystem support require real-device verification. Existing app save file
outside child untouched; no slot0 operation available through this adapter.
Store lock retained by adapter; same-UID noncooperative race threat model
unchanged. Directory identity is device+inode, not a re-resolved path.

Only slots1..3. Status:
- Empty: no primary or previous/staging files.
- Ready: valid checked primary; previous absent or valid; no staging.
- RecoveryRequired: missing primary but candidates exist, valid primary but
  unresolved staging/invalid backup. Stop, surface status; do not load stale
  data/overwrite/cleanup automatically.
- Corrupt: malformed primary bytes/length. Stop, preserve file.
- Unavailable: primary type, ownership or I/O failure; not a corruption claim.
- Incompatible: exact pack, registry or material-policy identity differs; not
  corrupt bytes. Both latter statuses block loading/creation, preserve file.

`load(slot,catalog)` consumes Ready inspection's primary bytes into a
private CAS Ticket. `create(slot,Vec,catalog)` accepts Empty only and calls
checked Store's no-clobber publication. Both return ticket encapsulating
exact saved bytes, slot and actual directory identity; bytes borrowed via
`ticket.bytes()`; no mutable access or ability to alter its slot/identity.
Ticket storage is boxed slice, so caller's oversized Vec capacity is not
retained. `save(&mut ticket,next Vec,catalog)` exact previously read bytes
CAS; only updates ticket on success. Uncertain publication/conflict marks
ticket stale; require fresh checked load. Other failures propagated with
underlying Store errors, no silent fallback. Explicit recovery tools remain
in reviewed standalone Store only, not this adapter. No delete/overwrite
API beyond intentional exact-CAS update of loaded slot.

## One typed resident world

`TypedSlots` owns one Catalog and at most ONE active typed World, never a
second persistent legacy World. Its `new_snapshot` and
`migration_snapshot` prepare complete bytes WITHOUT clearing current active;
old state and revisions preserved regardless of preparation failure.
`replace(slot,bytes)` validates candidate fully before replacement; wrong
slot, corrupt/foreign data leaves existing active world unchanged. Its
`create/migrate_vxl1/import` are vacancy-only for memory, NOT evidence of
persistent vacancy. `clear` explicitly releases volatile typed world only;
save first. Caller's persistent status must always come from AndroidStore.

`TypedSlots::into_playable` moves existing cell allocation/catalog into
`PlayableTypedWorld` (host test exact same allocation address). Or
`PlayableTypedWorld::from_snapshot(slot,bytes,catalog)` validates then owns
one nonoptional typed World. Direct inline `solid/get_raw/cells/air_raw`
use checked dense u16 cells and cached air without slot/enum dispatch in
the hot route; `edit` accepts only bound material, no raw mutation escape.
`save()` exact VXS2 bytes. No broad mutable World or cell slice exposed.
Old/new engine paths may use static generic dispatch rather than runtime
per-cell lookup. Slot switches must invalidate mesh/renderer and reset or
validate player spawn in existing controller.

Safe switch sequence: caller saves active old slot using exact ticket;
prepares newly seeded or migrated snapshot independently without mutating
active; persistent status decides create or load; only after durable
success prepare checked new active; replace/switch existing controller
and ticket; old world released. On IO/codec failure retain current playable
state; do NOT auto-create over bad save or clear active prematurely. Legacy
slot remains an independent original save on its existing path, migration
only copies validated VXL1 bytes. If a durable create succeeds but in-memory
allocation fails, report existing new slot on next startup; not duplicate or
overwrite it.

## Memory and verification

Logical typed world backing 49,152 B, one exact ticket byte payload 49,268 B.
Direct swap of TypedSlots into PlayableTypedWorld does not duplicate cells;
replace temporarily holds old + new 98,304 B world cells. Preparing a
fresh world can temporarily hold original generator 24,576 B, candidate
49,152 B, encoded output 49,268 B, existing typed 49,152 B (172,148 B
aggregate these named buffers). Legacy migrate obtains one temporary
12,304 B original VXL1 seed save during conversion (separate from final
serialized candidate output; conservative add if estimating peak).
Independent current game legacy storage, Catalog/registry objects and
metadata/allocator slack are additional. No hard RSS or OOM guarantee.

A typed Store inspection may hold at most four 49,269 B read buffers
(192.46 KiB including one extra byte per file), and during codec
validation one 49,152 B temporary world. Ticket plus next codec Vec
(98,536 B logical) may coexist. Conservatively these named temporary/save
buffers + one active world max 393,916 B excluding allocator rounding,
caller Vec excess before consuming, Catalog, stack, and current legacy
world, not per-frame memory. Usually healthy save sees at most two valid
candidates; no file I/O or string lookup in collision. Synchronous fsync
must run outside render thread or be clearly accounted for.

Rust 1.97 x86_64 host 16/16 tests (4 new adapter/active-world groups,
12 inherited); checked original legacy untouched, exact same allocation
move, create/replace malformed rollback, ticket CAS/foreign/conflict/
indeterminate, explicit corrupt/recovery/unavailable/incompatible status and no fallback, actual
0771 same-GID parent + fixed private child, 0777/symlink/type/mode refusal, lock contention, dirfd
anchoring after rename and foreign inode ticket denial. Android API29
ARM64 cdylib link probe references actual implementation so libc mkdirat,
openat, flock, linkat, renameat, unlinkat remain linked; four PT_LOAD
segments 0x4000 alignment. Probe performs no I/O, is not an APK ABI and
is not imported by production. No ARM physical execution, power-loss or
app filesDir live-mode validation. No FPS/battery claim.

Run `RUSTC=<rustc> ./run-android-store.sh`; set `LINKER=<NDK aarch64-linux-android29-clang>` for link probe.
