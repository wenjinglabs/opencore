# Isolated durable original finite pack / multi-Y world experiment

This is the next reviewed-source-only integration after
`multi-y-finite-pack`: the actual single original Rust SWD2 Game, stamped
owner, NMOD1 Pack and NMIN Inventory are coupled as **one complete NWP2**
persistent image. No APK, Activity/JNI, Minecraft import, Java/mod code,
official assets or phone run. No changes to old SWD1, SWD2, VXL, NWP1,
D224, or the frozen finite source. Only synthetic private test directories
are used. Original sample amber mapping, finite craft and one-stock-per-
successful-ray placement, deliberate no-drop removal and exact signed
collision/unknown barriers remain unchanged.

## One pair: exact authority and safe disk operations

- Explicit create takes trusted anchored ordinary app-like directory FD,
  explicit nonzero world ID/seed/pack/original registry and actual initial
  inventory (not migration/import), bounded signed center/feet and owner/
  delta limits. Validate actual scene/body/stock before file creation.
  New private namespace only:
  `opencore-nwp-private-v2-3d/native-inventory-world-pair-v2-3d/world.nwp2`.
  Old format paths are never read or modified. No-clobber create only
  initial pair generation1, delta revision1 and empty delta.
- Same earlier reviewed SWD2 guarded store algorithm, mechanically adapted
  to the exact NWP2 inner/outer validator. Outer framework parent exact
  0700 or0771 and same effective UID/GID; fixed outer private child
  0700/same IDs/device, no symlinks/chmod/repair. Inner private store
  directory exact0700, regular owned 0600 single-link files only, metadata
  checks before/after reads and fsyncs, fixed names, one held cooperative
  exclusive flock (guard exact still-named inode). Same-UID noncooperative
  modifications and hostile mount/shared-group namespaces remain outside
  trust boundary. No arbitrary user paths or separate NMIN/SWD2 file.
- Every primary/previous/pending/backup-pending is loaded with bounded
  complete bytes, exact pack/registry/policy/world/seed/generator identity,
  and both inner codecs plus outer checksum validated. Ready primary only;
  residues/invalid prior/not monotone/foreign/corrupt/permission/type/
  missing refuse. Prior valid generation < current, monotone SWD2
  revision, delta advance ≤ pair advance and same stock-slot count
  (or exact same-generation identical bytes).
- Update from exact retained authoritative **full old bytes** (not
  generation/size/digest only) plus new complete checked NWP2, strictly
  advancing paired generation and nondecreasing delta revision with
  delta increment ≤ pair increment, fixed inventory slot count. Equal
  complete old/new bytes checked no-op (no content write). Prior complete
  authoritative pair independently staged/fsynced as previous. New
  complete NWP2 staged, fsynced, exact readback, directory fsync, then
  exact guarded atomic rename of sole **primary**. Post-publication
  directory fsync and primary exact readback. No separate stock/world
  publication, hardlinks, overwrite-invalid fallback, promotion, stage
  deletion, or automatic retry. Kernel no-clobber support unavailable
  means fail closed.
- No filesystem APIs exposed to game or inventory mutation. The owning
  Durable wrapper privately exposes same frozen controller and inventory
  through immutable views. User-declared craft/place/remove uses exact
  owner/epoch/scene/delta/pair horizon preflight and actual atomic stock
  plan, then existing stamped ray. Save has horizon+operation+prior digest
  CAS (digest is a request token; actual old check is bytes). At save
  start freeze state/retain exact candidate; any disk/readback/ack failure
  blocks **all** local control, craft, edit, shift, close/save; read-only
  status and bounded diagnostic snapshot allowed.
- Only after actual Ready authoritative full bytes, file & directory
  resync and exact subsequent readback, verify candidate/metadata/scope
  against **fresh live complete pair bytes** and all actual resident SWD2
  cells. Call privately added sealed acknowledgment: actual previously
  reviewed wrapped SWD2 per-stamp MCC1 readback ACK. If any stamp ACK
  fails, saved pair generation and saved delta horizon remain old and
  blocked, even if some now-durable metadata flags cleared. Infallible
  expected bytes/saved horizon update only after all stamps ack.
- Explicit reconcile, exact live horizon and current operation, reads
  only Ready primary: exact known candidate (resync then finish pending
  ACK) or exact known old (resync, keep dirty) only. After any ACK started,
  **even exact old Ready** is refused; only exact candidate may finish.
  Third/unrelated full bytes, foreign identity, recovery stages or failed
  read remain blocked. No content rewrite, retry, fallback or previous
  promotion. Explicit create may return failure **after it published the
  complete primary**. Failed create is not proof of absence; next
  explicit independent open/status is required, only Ready exact primary
  with file+directory fsync/readback may reopen. No automatic create retry.
- Explicit strict close requires clean paired and SWD2 stamped state,
  no blocked or staged operation, exact current authoritative bytes. The
  source-only prototype refuses clean close if primary/namespace becomes
  obstructed; it has no automatic escape or clean-recovery UI. A future
  UI needs a separate actual clean-close-rejection consent path (like
  D224), not reuse dirty discard. Dirty/blocked voluntary **volatile-only**
  abandon has one-use prepare/confirm token scoped to lease/owner epoch/
  scene/delta/pair horizon/operation/prior digest/block and monotonically
  increasing consent serial. New consent supersedes prior, wrong/stale/
  canceled/foreign token refuses and returns owner. True exact token
  releases volatile state and cooperative lease only, never writes,
  deletes, repairs, saves or falls back. Rust ownership is not a GUI
  confirmation security boundary. A real Activity must separately
  implement trusted lifecycle and explicit user consent before release.

## Bounded resources and honest evidence

- Same original owner pool caps, 18 hot sections and actual frozen stock
  clone/actual original SWD2 delta limits. NWP2 exact 384..262784 B;
  prior readback `try_reserve_exact(size+1)` is bounded to MAX+1 =262785 B
  (valid exact maximum accepted). One retained authoritative buffer,
  at most one candidate buffer and one authoritative readback in finish.
  At proof, fresh actual pair re-encode reserves at most 525336 B named
  inner+outer capacities. Thus named combined finish transient proof
  upper ≤ 3×262785 +525336 =1,313,691 B (actual measured capacities in
  receipt; excludes live delta backing 327680 B max, actual owner pool,
  per-stamp SWD2 snapshot/ack temporary, immutable pack/registry,
  allocator, caller snapshot copies and stack). Store inspection may
  retain up to four bounded entry buffers while validating one decoded
  sparse delta + inline NMIN; exact bounded stack 8192 B stage readback.
  Store/resync internal transient stages separate from reported named
  finish metrics; these bounds are not total RSS or physical VRAM.
- Actual Linux host filesystem tests exercise fsync/atomic rename and
  abrupt process exit at precise checkpoint boundaries. They are not
  simulated status booleans, but do not claim physical power-cut behavior,
  kernel/flash durability on real Android, tamper authentication, or
  success on all Android filesystem/SELinux combinations. Android ARM64
  API29 link-only probe retains actual store syscalls; no ARM execution.
- Explicit same-world reopen verifies exact full bytes and reconstructs
  actual cells/stock. Paired generation is authoritative local monotonic
  history; pose and process-local revisions are not persisted; no
  server-side stock or multiplayer/economy guarantee.

## Reproduce

`prepare.py` pins entire reviewed finite source manifest, its generated
leaves and exact approved SWD2 store/filesdir hashes. It creates fresh
scratch generated tree, only adapts store validator/schema/versioned
namespace, same-slot monotonic delta guard, strengthens file and inner
directory mode, removes stage deletion/promotion APIs, and adds private
pair ACK extension to generated copy (frozen source untouched).
Run `RUSTC=/path/to/verified/rustc ./run.sh /scratch/output` on the Dot
cloud host (Mesa EGL/GLES for inherited finite core tests). For
`./run-arm.sh`, set `NDK_LLVM` to verified Android r27c toolchain.
All proof files use synthetic sample data; never use actual user saves.
