# NWP1 dedicated durable-pair store (isolated host prototype)

Publishes one complete NWP1 envelope (validated VXS2 world + NMIN inventory
and one logical generation). No separate independent world/inventory
writes, no actual app integration, no access to user saves or paths. Existing
VXL1/VXS2/Android live stores, checked codecs and APK remain unchanged.
NWP1 is still an *experimental* format; no automatic conversion or finite
inventory enablement in the existing infinite-block preview.

## Dedicated directory, fixed file identity and lock

Caller provides an already trusted **separate private parent dirfd**,
owned by current UID, no group/world permissions (prepare as 0700).
Not the actual Android framework filesDir (normally 0771); do not repurpose,
chmod or silently switch the existing live parent. Native module creates
one fixed `native-inventory-world-pairs-v1` child directory 0700 with
mkdirat, opens only DIRECTORY|NOFOLLOW|NONBLOCK|CLOEXEC, validates child
owner/type/private mode, holds anchored dirfd. Parent fsync before accepting
writes. No external paths, user-provided names or package names. Own
single-link private regular `.pair-lock` fd and nonblocking exclusive flock
held until drop; cross-process contention returns Busy. Cooperating owners
serialized; hostile same-UID writers or parent renamers outside this trust
model are not authenticated. Dirfd remains bound to original directory.

Slots1..3 only, never slot0. Per slot four fixed names:
- `pairN.nwp1` authoritative primary,
- `.pairN.nwp1.previous` one prior good pair,
- `.pairN.nwp1.pending` staged new pair,
- `.pairN.nwp1.backup-pending` staged copy of prior pair.

No hardlinks, even during transitions. All reads/writes/cleanup require
owned private regular **single-link** files. openat uses O_NOFOLLOW,
O_NONBLOCK, O_CLOEXEC; before read check type/mode/owner/link count and
metadata length49,460..49,716, then take(length+1) with checked exact length.
No unbounded read, symlink target traversal, FIFO waiting or dirs.
Every candidate uses complete pair::validate (outer pack/slot/registry/
policy/CRC/framing and inner existing exact VXS2/NMIN validators); lengths
bounded before allocation. No blindly treating unknown IDs as air.

Status via inspect: Empty (all four absent); Ready (valid primary, valid
or missing previous, no staging); RecoveryRequired (missing primary but
candidate exists, valid primary + staging/invalid backup); Unavailable
(primary unsafe ownership/type/link/I/O); Incompatible (pair identity or
inner identity mismatch); Corrupt (invalid length, checksum, malformed
expected codec; not proof of media failure). Unavailable/Incompatible
distinct from invalid codec. No auto fallback or fresh world on any blocked
status. Load only clean authoritative primary, not any backup. Inspect
may let an explicit recovery UI show why no load permitted.

## Atomic publication protocol

Linux renameat2(RENAME_NOREPLACE) provides no-clobber name publication
without hardlink aliases. Raw syscall used because NDK libc renameat2
introduced API30 while target Android probe API29. Numbers verified against
local Linux x86_64 __NR=316 and NDK asm-generic AArch64 __NR=276, flag1.
Unsupported kernel/filesystem/permission errors propagate, no destructive
rename or hardlink fallback. Normal update/backup uses known regular
destination under cooperative lock and renameat.

1. New initial generation1, validate full candidate and Empty status;
   exclusively create pending0600, write all bytes, fsync file, fsync
   directory. Atomic renameat2 no-replace pending→primary. Fsync dir.
   No preexisting primary overwritten even if noncooperative name appears.
2. Existing update validates both expected-old and candidate full envelopes;
   clean Ready status, exact caller old bytes CAS (not generation-only).
   Equal bytes no-op; different candidate must have strictly greater
   generation (can batch several valid in-memory changes). Stage/sync
   new full candidate. If existing previous not byte-identical to old,
   stage independent copy of exact old bytes in backup-pending, fsync file
   and dir, atomically rename to previous, fsync dir. Then atomic rename
   pending→primary, fsync dir. The separate backup copy rather than
   hardlink is intentional to preserve strict single-link invariants even
   at intermediate checkpoints. No additional allocation for backup copy
   beyond existing exact caller buffer.
3. Pre-publication errors leave authoritative old primary intact (staging
   or previous may have changed). After successful primary name publication,
   sync or subsequent error => **Indeterminate**; primary may already be
   new; inspect before any retry. No blind retries. Directory fsync errors
   propagate; no claim of durability when an unsupported operation failed.
4. Explicit recover_missing requires missing primary (existing valid,
   corrupt, foreign or inaccessible primary never overwritten), exact
   selected valid candidate and its bytes CAS, sync candidate then
   atomic no-clobber rename candidate→primary, fsync dir. Chosen name
   is consumed as a move, bytes remain as authoritative primary; all
   other candidates retained. Recovery alone may leave other staging so
   still RecoveryRequired. Previous older generation may explicitly
   become authoritative; future monotonic check is relative to selected
   current primary, not global anti-rollback. Other candidate could be
   newer after a deliberate choice. Caller must identify what to restore.
   Explicit discard_staging only known pending/backup-pending single-link
   regular owned file, never primary/previous/symlink/FIFO/dir or external
   hardlink. No automatic deletion/repair of candidates.

Logical sequence and CRC not authenticity or global unique commit
identity. A deliberately rewritten valid pair (including recomputed
CRC and record tags) is outside this corruption model; exact CAS,
private directory/lock and explicit provenance remain the requirements.
No claim against hostile same-UID writers or replay from independently
created pairs. Actual future APK would require deliberate migration,
one paired source of truth and recovery UI; preserve legacy slot0 and
existing independent preview files until approved integration.

## Bounds

Each NWP1 envelope 49,460..49,716 B with existing inner CRCs. Three slots,
healthy primary+previous at most 6 ×49,716 =298,296 B file data; at most
four known candidates/slot gives 596,592 B file data possible after
interruptions (strict single-link, no shared backing). Arbitrary external
files not counted; store never scans unknown paths. Lock/dir metadata,
filesystem blocks, allocation overhead additional.

Inspection reads at most four 49,717 B capacities per slot (198,868 B);
pair validator temporarily may hold 49,152 B typed world + small inline
Inventory304 B. Caller old+new exact buffers up to99,432 B coexist
(conservative named temporary/caller buffer sum 347,756 B). Normal clean
update reads only primary + previous then explicitly drops inspection
before staging; backup copy writes previously validated caller old bytes
without another retained buffer. Active world/inventory, registry,
allocator slack, stacks, filesystem cache excluded from these logical
bounds; not process RSS or hard OOM claim. Synchronous fsync belongs off
render thread; no mobile timing or energy claim.

## Evidence and limitations

Host Rust 1.97 Linux x86_64: 19/19 tests (7 new groups incl child worker,
12 inherited), actual temporary host FS create, CAS/no-op, previous
rotation, original VXL1/VXS2 exact files unchanged, complete NWP1
generation/stock+world conservation. Actual separate test-process exits
(93, no Rust destructors; OS closes fd) at **6 create +12 update** pre/
post-publication checkpoints, followed by reopen in parent with old or
new authoritative entire pair only, no mixed stock/world; explicit staging
cleanup/recovery and single-link file checks. Actual cross-process flock
Busy then release/reopen; injected post-publication error Indeterminate;
missing-only recovery/older backup, foreign pack, symlink/hardlink/FIFO/
oversize sparse16GiB/permission refused without target change. Independent
review actual Linux FS pass create/no-clobber, two update+backup/CAS/
no-op inode, subprocess flock, suspect staging and explicit recovery,
unsafe/unavailable candidate refusal, original VXL/old VXS untouched.
Mandatory distinction: these abrupt process exits/test checkpoints on host
filesystem are NOT real device power failure, SIGKILL at arbitrary machine
instruction, storage controller/write-cache behavior or actual crash-durable
Android evidence. All actual host fsync calls succeeded; need filesystem
and physical-device validation before integration. Android arm64 relocation
object and link-only probe (no actual I/O in probe) crossbuilt. No Android
private filesDir live mode or system syscall policy tested.

Run `RUSTC=<rustc> ARM64=1 ./run-store.sh`; optional
`LINKER=<NDK aarch64-linux-android29-clang>` for retained-symbol link probe.
