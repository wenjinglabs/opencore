# Checked persistent slot protocol (host prototype)

This opt-in module stores the existing VXL1/VXS2 **exact bytes** from
`slots.rs`; no archive wrapper, changed codec, new gameplay or APK behavior.
No actual existing installed save was accessed. New worlds are explicitly
created in separate names; migration is a COPY. A legacy slot0 is never
converted into a typed slot, nor automatically rewritten.

## Interface and deployment boundary

Caller obtains a **trusted, dedicated app-owned directory descriptor**, mode
0700 (no group/world accessibility), opens `Store::open(File)` once, and
keeps it while operating. Prefer an internal app directory, not external
storage/SAF or an arbitrary shared path. Store validates directory owner and
permissions, checks regular private files before reading, and holds an
exclusive nonblocking flock on the fixed regular private single-link
`.store-lock` until drop; another cooperative Store using a separately opened
fd to that same directory can't acquire its lock. This is serialization
among cooperating owners, not a defense against hostile same-UID writers
that can replace files, change permissions, unlink the lock, or ignore it.
The dirfd remains anchored to the actual directory, not a path that can be
re-resolved. Fixed file names are derived only from checked slots 0..3,
never from package names or input strings. O_NOFOLLOW, O_NONBLOCK, O_CLOEXEC
on openat; regular type/owner/mode validation precedes reads. No follow or
unlink of symlinks, FIFOs, directories, or unsafe staging candidates.
Platform flag values checked via Android NDK API29 headers (AArch64
O_NOFOLLOW=0100000 differs from x86_64=0400000). No unsafe raw memory API.

Names for each slot:
- primary: `slot0.vxl1`, `slot1.vxs2`, etc.
- `.slotN.ext.previous`: one valid older snapshot when available.
- `.slotN.ext.pending`: staged new bytes, not authoritative.
- `.slotN.ext.backup-pending`: staging link to prior valid primary.

Use `inspect(slot,catalog)` for all four candidates as Missing, Valid(exact
bytes), or Invalid(reason). `load(slot,catalog)` reads only a valid primary.
The exact codec, slot, identity, full cells and CRC are verified before use;
no unbounded file size, user-controlled path or fallback from bad data.
`validate_snapshot` simply calls the existing checked codec, then drops its
temporary validated world. Every read first checks exact file length via
metadata, and reads at most fixed length+1 even if it races with growth.
Missing is distinguished from corrupt/inaccessible. No automatic recovery
or new-world fallback on bad primary.

## Publication and recovery

1. **Create** requires all four names absent. Validate complete bytes. Open
   pending with O_CREAT|O_EXCL (0600), write complete data, fsync file, fsync
   directory. Link to primary with no clobber, fsync directory. Remove the
   staging link, fsync directory. New name cannot overwrite an existing
   primary even if an external race creates one.
2. **Update** requires valid primary and caller's exact old bytes (CAS),
   valid new bytes, valid/missing previous and no leftover staging. Equal
   old/new is a no-op. Stage/sync new bytes as above. Link valid primary to
   backup-pending, fsync dir, atomically rename backup-pending to previous,
   fsync dir. If previous is already byte-identical to primary, skip this
   rotation (also prevents same-inode rename ambiguity). Atomically rename
   pending to primary, fsync dir. Old primary survives as checked previous.
   No history beyond one backup and bounded staging names.
3. Errors before primary publication explicitly preserve the old primary
   (but staging or previous may have changed); after successful link/rename
   publication, any sync/cleanup failure returns **Indeterminate**, since
   the visible primary may already be new. On any error re-inspect, don't
   retry blind. Unsupported directory fsync/filesystem operations are
   propagated as errors rather than claiming durability.
4. If primary is missing, explicit `recover_missing(slot,source,exact_bytes,
   catalog)` allows a caller-selected, checked Previous/Pending/
   BackupPending candidate after exact compare, fsync candidate then
   no-clobber link and fsync directory. Candidate is retained. Existing
   valid or corrupt primary is NEVER automatically replaced; an operator
   can preserve/export a corrupt file separately and decide recovery.
   `discard_staging` is explicit, only pending/backup-pending, only an
   owned private regular file. Caller chooses deliberately, especially
   when the pending candidate is the only possible data. No primary or
   previous deletion API. Interrupted create/update blocks new publication
   until inspection/explicit staging cleanup; load may still return valid
   authoritative primary.

The world layer must call these only for explicitly selected slots, and
retain its last loaded exact bytes for CAS. Existing slot0 save/load should
keep the existing behavior until deliberate integration; when importing into
this separate store, persist original VXL1 bytes verbatim as slot0 and create
a new typed slot with its own distinct name. Future app integration must
select one slot, invalidate game/mesh caches on switching, report uncertain
commit as such, and ask what to do with corrupted/leftover data. No second
gameplay engine.

## Bounds and evidence

Per file 12,304/49,268 B exact, at most four named candidates per slot.
Healthy primary+previous maximum 320,216 B logical file lengths across four
slots; worst four names per slot logical lengths 640,432 B (hardlinks do not
duplicate backing inode contents). Fixed known names not a quota over
unrelated externally-created files. A typed inspection holds up to four
49,268 B buffers (+ at most one extra read byte apiece). The validator can
temporarily allocate a checked 49,152 B world; caller's old/new buffers,
metadata, registry, allocator slack are additional, not process RSS.
Writes, file/dir sync are synchronous and should be off the render thread;
no phone latency/FPS/power result claimed.

Rust 1.97 x86_64 Linux: 16/16 tests (4 new, 12 inherited), actual host
filesystem create/update/CAS, lock contention, reopening, backup recovery,
original VXL1 unchanged, 7 create + 10 update checkpoint injected failures
with observed old-or-new authoritative bytes and explicit cleanup, symlink
target untouched, directory/temp unsafe/malformed rejected, 16 GiB sparse
file rejected by metadata without reading it. Test fault hooks are compiled
out of production. ARM64 Android object compiled; the source uses actual
AArch64 NDK flag values, not x86 assumptions. These are logical I/O error
injection and reopened host process objects, NOT tests of device power
failure, flash controllers, actual process kill, non-cooperative same-UID
writers, or Android-specific filesystem/durability behavior.
Do not make real power-loss guarantee before kill/restart and physical
test-device/fs verification. Actual Linux filesystem fsync calls succeeded.

Run: `RUSTC=<rustc> ARM64=1 ./run-store.sh`.
