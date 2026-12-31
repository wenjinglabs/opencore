# Integrated bounded 3D original streaming payload budget (isolated)

Source-only additive gate around the exact frozen signed 3D MCC1 payload
owner. Implements actual encoded/decode/owner operations, not a synthetic
counter-only planner. No code changes to the committed 3D owner, metadata
planner, registry, codec, mesh or production 2D/Android route. No official
game assets, world writes, imported-state/gameplay claim, network, APK, or
automatic memory policy change.

prepare.py checks exact owner extension and generator hashes, invokes the
existing pinned owner prepare (which checks registry/codec/planner hashes)
in a new scratch directory, then appends only this module. Build uses the
same actual private owner capability; no public mutable owner escape.

## Conservative logical payload reservations

A single controller owns the original frame and exact owner. It manages
a private shared Arc<Mutex<Ledger>>; all leases are non-clonable and
construction/release private to this gate. Read-only budget observer may
outlive owner for diagnostics. Requested logical bytes, allocation slots
and admitted encoded worker job count have independent configured hard
limits: bytes <=16 MiB, slots <=1024, active jobs 1..8. Checked arithmetic
and one lock around reservation decisions. No waiting on memory capacity;
refuse before actual application-owned buffer allocation. Reservation
high-water intentionally conservative (worst size reserved even before
bytes exist). This is not a general allocator budget or OOM guarantee.

- **Resident**: n exact hot sections ×8192 bytes, n slots, held for the
  life of actual owner. Original-only sequential bootstrap reserves all
  final resident backing plus two worst-case MCC1 wire copies (encoded
  input + retained validated parse copy, 8252 each). Trusted original
  local generator fills one fixed stack u16 array, actual
  ColdSection::encode then actual pinned owned_decode and exact slot
  association. No batch of n encoded input buffers. Same exact original
  constructor limits, Window initialization, immutable registry, initial
  metadata stamps and owner fields; this new additive constructor
  avoids the old caller-borrowed full-frame encoded list. Invalid
  generator code/CRC/origin/registry fails closed; no partial owner.
- **Pending**: reserve all entering hot storage before actual begin,
  not just current stages. Existing synchronous owner also retains its
  independently checked count/byte caps. Direct supersession temporarily
  reserves old and full new pending capacity. If either global budget or
  underlying exact owner rejects, old authority and old pending unchanged.
  On successful begin the underlying old staged payloads are dropped
  first, then old internal pending reservation releases. Explicit cancel
  drops actual internal stages, then pending reservation. Dirty/pin
  preflight and full stamp/cell exact edits remain actual owner checks.
- **Encoded job**: reserve full 8252 bytes/one slot before obtaining/
  encoding/copying one result. Exact ticket/key and one job per
  ticket/key tracked in fixed eight-slot array. A trusted worker encodes
  with exact registry+origin or obtains bounded raw bytes (copy into
  exact retained Box; existing input cannot be replaced). Job owns its
  buffer, can move across threads; its own lease remains independently
  charged even if pending canceled, superseded, committed, edit/pin/ack
  invalidated, or controller destroyed. Cancellation is authorization
  invalidation, NOT a memory release. On actual job Drop its input field
  drops first, then lease refunds bytes/slot/job. No early refund,
  externally shared clone or retry that writes over retained input.
  Explicit caller source/backing outside this gate is not accounted.
- **Decode**: only exact current ticket/key, same pool and filled input;
  duplicate/stale/foreign refuses. Pending already reserves hot backing;
  acquire one extra worst-case 8252 codec parse-copy slot before actual
  owner.stage. Real MCC1 parse, CRC/registry/origin/canonical code/layout,
  exact hot decode and staged association required. Failed decode drops
  transient copy/hot and transient reservation, retains prior stage,
  job's existing buffer reservation and resident authority. Successful
  decode holds pending hot, but job stays charged until caller Drop.
  Unreleased old jobs can prevent new reserve/decode under cap, even
  though their old ticket is stale. Drop worker result explicitly before
  retrying, never assume cancel reclaimed it.
- **Commit**: exact owner verifies complete plan/staged state, retained
  stamps and slot association, then moves staged hot and drops outgoing
  resident objects. Only after successful owner commit drops pending
  reservation; fixed resident lease covers new resident. Owner field
  ordered before resident/pending lease fields, so owner Drop physically
  destroys actual payloads first. Rejected commit preserves frame/stages.
- **Snapshot**: exact stamped owner snapshot is independently charged
  one worst-case wire until snapshot actual Drop. Acknowledge requires
  same pool/full stamp and exact stored bytes, reserves a second codec
  output for actual owner comparison; result only caller-declared exact
  readback, NOT physical durability. A real save/store integration still
  needs explicit durable CAS/readback. Changed actual edits/pin/save ack
  cancel pending; external job leases persist. No-op or refusal does not
  cancel pending.

Gate bounds requested owned hot and encoded payload allocation sizes,
including reserved future pending hot and one copy per synchronous codec
operation, not fixed metadata arrays, registry, inline structs, stack
generator/codec scratch, pool/lock, caller-owned source buffers or
copies, renderer scratch/vertex buffers, CPU/GPU driver memory, allocator
bookkeeping, VM/RSS/PSS/thermal/power. The unchanged pinned codec may
terminate on real allocator failure. The controller has a single mutable
owner; worker jobs may own encoded bytes concurrently, not mutate owner.
No async IO/executor implemented. Uncooperative callers allocating their
own buffers or deliberately forgetting leases are not a general allocator
sandbox; forgotten leases remain charged and prevent further use.

## Worst-case observed logical and heap evidence

Synthetic max shape r=3,h=8: 392 resident sections, each 4096 u16, and
300 authored registry states force actual width-16 MCC1 wire **8252 B**
for each tested stage. With full opposite teleport, resident plus all
incoming hot = 784 x8192, one live encoded and one validated codec copy =
2 x8252. Inclusive gate **6,439,032 requested payload bytes / 786 slots**
passes, one-byte-less cap refuses decode before change (while original
plan and actual encoded job stay valid/charged). Two canceled-live workers
at full cap block new work until actual drops, not merely canceled ticket.
Rapid opposite teleport/cancel/retry leaves resident exact and validates
all new cells before commit. Changing a pinned/dirty outgoing section still
fails; stale/foreign/origin/registry/CRC/duplicate stages refuse, no
missing-as-air, no staged payload exposure, no loss of original cells.

Host global allocator accounting probe measures requested live heap sizes
relative to already-created synthetic registry baseline. No physical heap
measurement/allocator internal transient realloc overlap claim; one
logical run on Linux x86_64 Rust1.97. Output results/host-requested.json:

| observation | requested bytes |
|---|---:|
| bootstrap peak and post-bootstrap live | 3,243,104 |
| live after cancel with retained max-wire job | 3,251,356 |
| logical reserved after same cancel | 3,219,516 |
| actual requested transition peak | 6,488,120 |
| payload reservation peak | 6,439,032 |
| underlying owner metadata peak | 48,608 |
| residual pool backing in this probe | 480 |
| post-commit live | 3,243,104 |
| after owner, job and observer drop delta | 0 |

Actual requested transition peak equals logical payload bound + separately
observed fixed owner metadata peak + pool backing in this specific probe.
Do not extrapolate to physical device memory or add these figures to
renderer/GPU counters as process RSS. Requested heap observation excludes
already-created registry baseline and all stack scratch; gate may encounter
allocation failures below physical RAM constraints.

## Verification

From source directory, ask prepare.py for a new scratch path:

    python3 prepare.py /tmp/new-original-budget
    rustc --edition=2021 -O --test /tmp/new-original-budget/owner.rs -o /tmp/new-original-budget/tests
    /tmp/new-original-budget/tests --test-threads=1
    rustc --edition=2021 -O /tmp/new-original-budget/budget_probe.rs -o /tmp/new-original-budget/probe
    /tmp/new-original-budget/probe

21/21 optimized Rust tests pass (8 new gate, 13 pinned owner/planner/
registry/codec). Gate tests cover actual max 392 sections / max width16
wire with one-byte-under refusal, all 32 supported shape shifts and
exact contents, signed extremes bootstrap, full opposite teleports under
live canceled leases, explicit stale job refusal and actual drop across
threads after controller destruction, duplicate ticket/key, foreign pool
job/snapshot, exact CRC/origin/registry malformed stage and retained
previous stage, incomplete commit, incorrect edit/current stamp/no-op,
dirty/pin and exact snapshot acknowledgment, supersession, and successful
replacement. Repeat all eight new tests also pass. No actual game/phone.

ARM64 Android API29 NDK r27c Rust aarch64-linux-android full allocation
probe linked with max-page-size=16384, libc/libdl, four PT_LOAD all
0x4000 alignment. Cross-link only, no physical ARM execution or Android
memory/power/FPS measurement. Existing independent 3D mesh experiment
remains separate, this gate deliberately does not claim joint owner/VBO
or whole-world budget.
