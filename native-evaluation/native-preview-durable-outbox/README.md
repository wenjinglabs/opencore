# Isolated local-only durable coded-feedback outbox study

No Android production change, network/HTTP adapter, URL/config endpoint,
permission, collector, automatic queue/retry/upload, remote update, real
server call or actual delivery. No new report type or .26 Worker admission.
This source-only experiment is NOT a released APK feature. Fresh JDK21/source8
compile, actual local host/crash-cut/lock and ephemeral SQLite Worker tests
passed; Android/power-loss/real network remain untested. See PROFILE.md and
aggregate results. Historical WIP-SHA256SUMS records the earlier source
checkpoint, not the final files; SHA256SUMS pins the final study.

## Current path review / scope

- Production `FeedbackPanel` + `FeedbackGate` allow only reviewed typed local
  feedback codes and explicitly read retained nonfatal prior-run marker.
  Confirmation generates a UUID once per draft and retries clipboard with
  exact same JSON. Draft is volatile, focus loss cancels and app death loses
  uncommitted draft. Clipboard export is not an ACK/delivery.
- Existing `VoxelApplication` stores bounded local exit marker/latest
  evidence via Android AtomicFile in no-backup directory. It is not an
  event queue; explicitly read prior marker is **not proof of a crash**.
  Existing performance/snapshot/replay reports use local validated/size-
  bounded manual copy/export; no durable event inbox/receipt queue.
- Existing standalone `ManualReportTransport` is memory-only per-visit
  selection/preview/explicit submit/one-use permit/receipt. Exact retry
  within live selection retains UUID/body; process death or forgotten
  selection loses state. Reuse its strict ACK parser for OFFLINE simulated
  outcomes only. No actual transport adapter. No raw arbitrary JSON
  rehydration, free text, performance/owned/phone reports, fatal crash
  inference, device/user/installation IDs, coordinates, model, paths,
  credentials, timings or sensitive logs are admitted by this queue.
  General performance report persistence needs separate exact typed schema
  review before extending this narrow slice.
- Exact **production .25** ManualFeedback encoder is used, unchanged; only
  eight typed feedback codes and nonfatal diagnostics/prior_run_unclean
  marker are accepted. Installed version and canonical event body must
  match. Literal .17–.24 reviewed offline version labels can be simulated;
  .25 may be stored locally but never dispatches in this study. Future .26
  and unknown/alias/mismatched labels refused. Current exact .24 Worker
  schema is unchanged (the .25/.26 reports are not newly admitted).

## Proposed state and crash boundary

Explicit user opt-in in a pre-existing dedicated trusted 0700 local
directory. No automatic creation on open or missing/invalid primary. One
cooperative nonblocking process lock and exact closed primary. Actual host QA
found that closing a refused second same-process lock FD can release the
first process POSIX lock. Process-local exact directory fileKey reservation
now occurs before opening any competing descriptor, held until actual close;
unverified close retains the reservation (fail closed until process retirement).
Same-process duplicate/normalized alias and external process refusals proved.
Binary OQ01 wire: fixed header20 + up to64 records x24 + CRC32, maximum
1,560 bytes. At most32 active drafts; no silent eviction or overflow.
Each active record is exact event UUIDv4 + closed state/version/code/
attempt count, not arbitrary text/body. Reconstruct exact canonical
envelope from immutable literals. Terminal (accepted/duplicate/rejected/
conflict/discarded) tombstone retains UUID/outcome/attempt count only,
without coded version/payload, raw response or timestamps. A terminal UUID
cannot be enqueued again while its tombstone is retained; no hash-only
equality shortcut. Active exact UUID and same typed content is recognized
without another row, different content with same UUID is rejected. No
time-based or silent pruning: explicit forget of terminal receipt removes
its dedupe horizon; withdraw clears all rows and opt-in. If unpublished
residue blocks mutation, first explicitly confirm discard of that exact
unpublished (never authoritative) stage with primary intact; no implicit
consent or cleanup. Count/file caps
remain hard.

User must be foreground, preview exact local typed event, independently
confirm enqueue. Reopening restores only committed local records. A
separate explicit retry preview for an eligible exact reviewed edition
and consent reserves an attempt durably before a **one-use local fixture
body permit**. No adapter, network or endpoint is present. A callback
requires exact active attempt, foreground visit and one-use body permit.
Same UUID/identical reconstructed envelope on retry. If process/focus is
lost before completion, durable pending is *displayed* uncertain; no
automatic writing, retry, sending or inference of receipt. Explicit
abandon before body permit = not-sent locally; after permit uncertain.
The strict existing ACK parser checks exact tiny accepted/duplicate UUID
and bounded error shape/status for synthetic results; receipts are local
simulation outcomes, never actual delivery evidence. A stale/foreign
callback cannot settle an event.

Atomic commit: exact old primary CAS, fixed new stage created O_EXCL-style
CREATE_NEW with 0600, file force, exact staged readback, atomic same-dir
rename (no non-atomic fallback), directory force, exact authoritative
readback. Report success only after these steps. Failure is indeterminate
and poisons handle; close/reopen exact primary. Never adopt pending or
other backup. If old primary remains and safe bounded unpublished residue
exists, explicit preview + confirm deletes only that exact residue with
intact primary, no automatic promotion. Missing/corrupt primary refuses
even if stage exists. Process death after acknowledged commit should
retain coherent state; unacknowledged precommit user intent cannot be
guaranteed durable. Actual power loss/storage-driver/Android FS semantics
need further testing; no claims of zero physical loss beyond validated
commit protocol.

Withdraw consent requires explicit current token, atomically stores
disabled+empty, invalidates pending local work and stale tokens. Previously
returned immutable fixture bytes cannot be retracted; do not claim remote
deletion, clipboard erasure or physical filesystem/history erasure.
Separate explicit opt-in needed afterward; no implicit resumption.

Host proof scope: trusted dedicated private POSIX directory, static
symlink/hardlink/oversize/owner/mode refused, exact regular lock/primary/
stage with no-follow file open and cooperative locking. No malicious
non-cooperative same-UID namespace race guarantee. Android integration
would require framework trusted dedicated no-backup 0700 child and actual
device/restart verification; this study does not access user app files.
No raw report/UUIDs/fixture file bytes published; aggregate test results only.

## Actual fresh host proof

`./run.sh` compiles exact pinned production emitter and existing offline ACK
parser plus study classes, runs isolated fixtures, deletes fixture temp
directories, then invokes existing .24 Worker function locally against
ephemeral SQLite (reserved .invalid local Request only, never global fetch).
803 assertions passed;15 real subprocess crash cuts over attempt, ACK and
withdraw publication at five boundaries;2 actual external-process lock
refusals before/after same-process duplicate open, normalized alias refusal;
size/caps, malformed/CRC/reserved/order, exact dedupe/ACK, tombstone privacy,
wrong version, foreground/visit withdrawal, static symlink/hardlink/mode
and constructor/indeterminate I/O cleanup. The initially found same-process
FD lock-release bug is documented in results/lock-regression.txt; fixed
before final tests. No raw test UUIDs published.

Actual local Worker restart fixture: first process explicitly reserves
and exposes exact typed event, Worker in-memory DB returns accepted but
ACK is intentionally not delivered before that process ends. Second
process opens same durable pending row, explicitly retries same UUID/
byte-exact body, actual local Worker returns duplicate, local row count1;
third process reopens terminal receipt without body. No automatic retry,
server contact, real transmission, device or remote-delivery claim. This
demonstrates acknowledged committed state/process recovery and idempotency
on the test host, not power-loss or Android guarantees.

See results/host-pass.txt for exact aggregate result. Mutation of any pinned
emitter/transport/Worker version requires isolated reproduction from the
reviewed source or explicit new review, not silently adopting later code.
