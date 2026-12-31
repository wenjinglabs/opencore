# Guarded one-world SWD1 durable delta store (isolated evaluation)

Separate source-only storage prototype using the exact
[bounded SWD1 codec](../streaming-world-delta). No production streaming,
APK, actual user save, Minecraft data, asset or gameplay changes. Never
opens/migrates/rewrites VXL, VXS, NWP or another existing store. All
executed file I/O is authored synthetic private temporary directories.

## Exact API, identity and filesystem trust boundary

Caller provides an already-authorized **dedicated private parent
directory File/dirfd** owned by effective UID with no group/other mode bits
(0700-equivalent). Do NOT chmod or adopt actual Android framework
filesDir (which may use different mode) or a live save directory. The
store creates/opens one fixed private child streaming-world-delta-v1,
owned private0700, with fixed names only:

- world.swd1 (authoritative primary)
- .world.swd1.previous (independent last authoritative backup)
- .world.swd1.pending (staged candidate)
- .world.swd1.backup-pending (staged backup)
- .world-lock (zero-length cooperative exclusive lock)

Unrelated names are not read or altered. Linux dirfd-relative operations,
O_NOFOLLOW, O_NONBLOCK, O_CLOEXEC, checked owned regular files/no
group-other bits/no hardlinks (nlink exactly1); nonblocking exclusive
flock for the entire store lifetime. Before each public inspection or
operation, recheck private directory, held lock metadata/length and
current lock-name dev/inode identity. Read only guarded bounded files,
metadata before/after to catch changes. Static symlink/FIFO/dir/
hardlink/foreign-mode/oversize objects fail closed; no follow/unlink of
them. Cooperative single-owner boundary: an adversarial noncooperating
same-UID process racing names/contents is outside scope; metadata checks
do not make rename a malicious-race-safe cryptographic transaction.

DeltaStore<G>::open_parent(File, Identity, Limits, generate) retains the
same trusted pure generator closure (Fn(Identity,Key)->u8) with exact
bound seed, generator fingerprint, registry fingerprint and 16-byte
world identity. All candidates decoded by actual SWD1 codec, every
stored base revalidated against generator, sorted bounded entries and
CRC. Caller must ensure the trusted generator implementation corresponds
to the declared generator identity; fingerprint/CRC are compatibility
and corruption checks, not authentication or executable sandbox.

inspect() and status() return Result (directory/lock guard failures
explicit). Inspection contains independent primary/previous/stage entries.
Valid Loaded contains exact bytes and Info {identity,revision,entries};
invalid regular bounded read may also expose exact raw bytes for explicit
stage discard only. Debug output omits content. Status:
- Empty: all four data parts missing.
- Ready: exact valid primary, both staging names missing, previous
  missing or valid older revision (or **same exact bytes**, e.g.
  interrupted backup publication then explicit stage abandonment).
- RecoveryRequired: primary missing with any candidate; or valid
  primary plus stage(s), invalid previous or newer/same-revision-different
  previous. Never automatically clear stage or overwrite invalid backup.
- Unavailable: wrong type/owner/link/changed/read/allocation failure for
  primary. Incompatible: SWD identity/base/configured-budget validation
  failure. Corrupt: invalid length or other codec format/CRC/state/order
  failure (format may include configured entry bound).
- load() succeeds ONLY Ready, returning authoritative primary exact bytes
  and Info. Never automatically use previous/pending/etc.

## Durable transaction and explicit recovery

1. Explicit create: valid **revision1 empty generated-world delta**, status
   Empty only. Initial primary publication uses renameat2 RENAME_NOREPLACE.
   No replace/copy/hardlink fallback if kernel/filesystem lacks support.
2. Update: fully validate expected old and candidate with actual codec,
   require Ready and compare current primary complete bytes to expected,
   not revision or digest only. Exact old==candidate checked no-op
   (changed=false). Otherwise candidate revision strictly greater than old
   (may comprise several in-memory edit revisions; no old+1 requirement).
   Never overwrite invalid/foreign primary, ambiguous/invalid previous,
   or leftover stages. Preserve old authoritative primary as independent
   synced previous-file copy; replace older valid previous intentionally
   within this explicit CAS update, not an implicit recovery.
3. Stage only O_EXCL: write-all, file fsync, exact complete same-fd
   readback in 8 KiB fixed scratch plus stable regular-file metadata,
   directory fsync. Stage previous copy similarly when necessary, then
   atomic backup rename (no-clobber if previous missing) and directory
   fsync. Recheck exact old primary/expected previous and exact staged
   bytes before publication. Then atomic primary rename, directory fsync,
   exact authoritative codec-validated primary readback. Success Commit
   {revision,changed} means these steps completed. All fixed names,
   no arbitrary external path or user content handling.
4. Failure before authoritative rename may leave pending/backup stage
   or updated previous backup while primary remains old; caller must
   inspect, not blindly retry. Authoritative rename syscall error
   conservatively treated Indeterminate; all errors/checkpoint failures
   after primary publication also Indeterminate. No automatic rollback,
   retry, deletion, or claim of successful save. UI should keep native
   exact old/candidate bytes and reconcile authoritative Ready load
   (identity/revision/full exact bytes) and same live edit revision/owner
   state before marking clean. Indeterminate blocks further mutation
   until explicit resolution. No digest-only CAS or save acknowledgement.
5. Explicit recover_missing(source,expected exact bytes) only if primary
   truly missing, chosen candidate valid with same identity. Sync and
   no-clobber rename selected source, directory fsync/exact primary
   readback. No overwrite of any existing primary (even corrupt).
   Other candidates untouched; status may still RecoveryRequired.
   Explicit discard_staging(Part,expected exact raw bytes) only pending
   or backup-pending, guarded regular bounded single-link file, exact
   raw CAS including partial invalid codec bytes. Never primary/previous
   deletion or hostile object unlink. Directory fsync after unlink,
   Indeterminate after deletion failure. No implicit recovery/default
   backup load or silent previous rollback.

Linux x86_64 and Android ARM64 architecture-specific O_NOFOLLOW/DIRECTORY
and Linux syscall numbers for renameat2 (NDK wrapper API30; API29 syscall
link proof). Existing guarded pair-store approach reused as needed, no
change to previous stores. Directory fsync after child/lock creation.
No promised cross-filesystem, network-filesystem or physical-power-loss
behavior beyond local filesystem contract; unsupported sync/rename fails.

## Limits and memory

SWD1 exact header104 plus at most16384×12-byte entries and CRC4, file
min108/max196,716 B. Actual configured Delta codec entries/backing
budget still enforced. Each guarded read allocates bounded raw capacity
up to196,717 B (including one-byte growth detection) and checks observed
capacity. Inspection may retain up to four raw buffers (bounded
786,868 B requested/observed) while validating one decoded section
at a time; codec's peak_backing is **not** total Store/Inspection memory
limit. One live codec decode, caller-owned old/candidate/returned bytes,
temporary fixed stack readback8 KiB, allocator metadata and other process
memory additional. No RSS, CPU/latency or phone power result.

## Reproduction and verification

```sh
cargo test --offline --release -- --nocapture
cargo build --offline --release
target/release/swd-store-link-probe
```

All tests and full link probe create exclusive private synthetic temp
directories, remove only their own ephemeral test directory, never user
saves. Host link probe verifies create→update→exact readback→no-op,
synthetic partial staging exact discard, synthetic explicitly missing
primary recovery, no input path accepted.

Full optimized crate20/20 tests passed (11 store groups including child
entrypoint, 9 inherited codec/CRC/prepared/grouped). Directed store groups
repeated three times after serializing parent harness, all11 pass. Independent
reviewer separately verified512 exact revisions, 1,654 mutation-free
refusals, 32 explicit selected recoveries and independent maximum-size
16,384-entry wire/CRC, plus hostile static objects and cooperating lock.
Directed store tests cover exact initial rev1 empty, old byte CAS including
same-revision-different bytes, monotonic multi-edit jump, checked no-op,
previous exact backup and single links, identity seed/world/generator/
registry and wrong generator base, invalid/newer/same-revision-different
backup refusal, explicit recovery only missing, multi-candidate preservation,
exact raw stage discard, output guard/readback, independent synthetic
unrelated VXL/VXS/NWP names unchanged, max196,716 B SWD and over-cap
rejection, static hostile fd/object/name types/mode/links, live lock
replacement/directory permission change and cooperative Busy lock.

28 cross-process process-exit crash cuts: 8 create, 15 update (including
each pending and previous stage phase), 3 explicit recovery and 2 discard.
Every pre-primary publication cut retains exact old authoritative bytes
(or missing initial), load refuses stage/recovery; explicit bounded stage
discard then exact valid retry. Every post-publication cut shows exact new
primary and last valid backup as applicable. Additional cooperating
cross-process lock refusal, injected returned failures before/after
publication prove Io vs Indeterminate. These are process exit checkpoints
and simulated return failures, **not** physical power-loss or kernel/
hardware fsync failure injection. Parent test subprocess-launching cases
serialized: one exploratory parallel run had transient Busy on immediate
reopen (plausibly unrelated test fork inherited CLOEXEC flock fd until
exec); nonblocking semantics unchanged, repeated serialized tests pass.

ARM64 Android API29 real link proof with NDK r27c / Rust1.97, four ELF
PT_LOAD segments aligned0x4000, dynamic openat/mkdirat/renameat/syscall/
unlinkat/flock/fsync/geteuid imports. No physical ARM execution, APK,
production save or gameplay integration. Tested SWD codec source SHA256
8b262a8c04313db30cb64659c6e2274cfc869a240cde0c186f35bba7193a6088
(header104, exact base/world/seed/generator/registry validation).
