# Anchored filesDir adapter (isolated candidate)

This source-only experiment connects a future trusted Android app-files
directory descriptor to the existing guarded SWD1 delta store. It does not
alter the codec, store, streaming session, UI, APK or any VXL/VXS/NWP storage.
No real app directory or user save was opened in this experiment.

## Exact gate

The caller owns the responsibility to acquire an ordinary, trusted, anchored
directory File (e.g. from its own framework-provided files directory).
This interface deliberately accepts a File, not a pathname, and does not
attempt to acquire/validate the Android framework path itself. An O_PATH
descriptor is insufficient because directory fsync is required.

- Require a directory with its UID and GID equal to the process effective UID
  and GID, and permission/special bits **exactly 0700 or 0771**.
  The 0771 case represents an app-owned framework directory, not a general
  shared-group path. Other modes, owners and special bits fail closed.
- Create only fixed child **opencore-swd-private-v1** via mkdirat(0700) using
  the anchored parent descriptor. Reopen only that name with O_DIRECTORY,
  O_NOFOLLOW, O_NONBLOCK, O_CLOEXEC and read-only access.
- Require child directory same effective UID/GID, exact 0700 and same
  filesystem device as parent. No chmod, chown, umask alteration, path
  resolution, unlink, replacement or fallback. Existing unexpected
  permissions, symlink, FIFO, regular file (including hardlink), dangling
  symlink, other type or wrong ownership are refused.
- Sync child and parent directories; revalidate parent and child metadata,
  re-open the fixed child name and verify device/inode, mode and ownership
  equal to the held descriptor. This does not change the framework directory
  mode. New child creation can change parent directory metadata normally.
- Pass only that private child descriptor to existing
  streaming-world-delta-store::store::DeltaStore::open_parent. It owns its
  existing nested streaming-world-delta-v1 directory, fixed lock and guarded
  SWD1 files. Its existing lifetime nonblocking lock, exact byte CAS,
  explicit create, recovery/indeterminate contracts and durability checks
  remain authoritative. No implicit primary creation, fallback or repair.
  Invalid initial identity/budget is checked before namespace modification.

This is a cooperative app boundary, not a filesystem sandbox against
noncooperative same-UID/GID processes, hostile group-write directories or
untrusted mount namespaces. The already-open parent cannot establish whether
the caller traversed a link during FD acquisition. A concurrent adversary
can mutate names after validation; the existing store intentionally retains
its own anchored directory descriptor and cooperative lock. Directory
hardlinks cannot be created by ordinary Linux filesystem APIs; regular
hardlinks are rejected by O_DIRECTORY. The same-device check does not detect
every bind mount. A restrictive process umask or storage failure may leave a
new child that fails the exact mode checks; this code never chmods or deletes
it. Caller should surface failure and not retry by broadening permissions.
Opening a valid wrapper may create the nested store lock; no SWD1 primary is
created until explicit Store.create.

## Interface

Use the same Identity/Key/Limits/Delta types from the store dependency; do
not independently compile a second delta type when passing these values.

    use streaming_world_delta_filesdir::open_app_files_dir;
    use streaming_world_delta_store::{delta::{Identity,Key,Limits}, store::DeltaStore};

    // parent: owned, trusted, ordinary anchored framework directory File
    // identity, limits and trusted exact generator closure as before
    // let store = open_app_files_dir(parent, identity, limits, generate)?;

The returned store continues to require exact old bytes for update, exact
candidate bytes and authoritative readback; mode validation is not a commit
or save receipt. Store failures retain their typed error within AdapterError,
including Store(Busy), and postpublication indeterminate must follow existing
explicit reconciliation. The adapter opens no actual Minecraft world and has
no new networking, telemetry or permissions.

## Reproducible verification

From this source directory with Rust 1.97:

    cargo test --offline --release
    cargo run --offline --release --bin swd-filesdir-link-probe

Tests use synthetic exclusive temporary fixtures only. Optimized release
9/9 tests passed; rerun three more times 9/9 each. Includes synthetic parent
0700/0771 actual create/update/load/reopen and previous exact bytes, unchanged
framework modes and three unrelated VXL/VXS/NWP stand-in bytes/inodes/mtime,
absent primary until explicit create, mode & type refusal, malformed
identity before creation, pure owner/group mismatch predicates (no chown
of actual files), symlink/dangling/regular-hardlink/FIFO refusal, anchor
survives parent pathname replacement, nested store symlink rejection, and
cross-process Store(Busy) while original owner holds exact store lock.
Host synthetic link probe also passed.

ARM64 Android API29 cross-link (NDK r27c, Rust aarch64-linux-android, 16 KiB
max-page-size) passed with actual mkdirat/openat/geteuid/getegid/flock/fsync
imports, libc/libdl and four PT_LOAD segments all aligned to 0x4000.
This is cross-link only: no physical ARM/Android filesystem runtime,
framework JNI descriptor acquisition, power-loss simulation, mutation of
actual user data, or integrated gameplay claim. Existing SWD1 store crash
cuts are a separate previously tested layer, not re-presented as Android
durability evidence.
