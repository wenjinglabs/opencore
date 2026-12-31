# Feedback-loop storage/profile assessment (existing source, then isolated candidate)

Exact inspected source pins:
- actual Android 0.25 local ManualFeedback encoder
  `115e7e68b4737d12a7fab21a09372c848d15281758ec2cb40ba246f6b54b82b3`
- standalone reviewed offline ManualReportTransport
  `cde05dd7d379889b117dd85ed41da510acad4904d3291da28d9783b8685df12c`
- released .24 Worker schema
  `6745e999e62511ddfec046bf3f1deb8d35c270b85d19853f2624b9577fd48cb1`

| Existing source | Current bounded behavior | Gaps addressed / remaining |
| --- | --- | --- |
| FeedbackPanel + FeedbackGate + ManualFeedback | Explicit typed code, recent marker read, one UUID per confirmed draft, exact clipboard retry | Volatile visit/choice; no durable queue/retry/dedupe horizon; no actual send. Candidate stores exact confirmed coded event atomically, not a clipboard/file import. |
| VoxelApplication / ExitPolicy | Existing no-backup AtomicFile exit marker and latest report, ExitPolicy.MAX_RECORD_BYTES=1,024 and 7-day expiry; explicit retained evidence read. Best-effort local diagnosis. | Marker is not an event receipt, no inferred crash/auto enqueue. Candidate accepts only explicitly confirmed nonfatal diagnostics marker, not raw exit report/stack/device information. |
| Existing performance diagnostic, StreamingSnapshot/BenchmarkReport and manual export | Rolling/performance UTF-8 prepare/export ≤16 KiB, sustained document one outstanding write and ≤8,192 B, terminal replay and native snapshot manually copied after existing bounded typed validators. No automatic upload | No durable typed snapshot/replay queue or safe rehydration parser in this study; raw generic JSON refused. Separate typed exact validation, limits and schema review needed before performance opt-in queue. No owned/phone/diagnostic report fields exposed to current outbox. |
| ManualReportTransport offline gate | One selected Event/preview/attempt, current foreground permit, exact ACK UUID/status; volatile in-memory outcome and exact same UUID retry while retained. Reviewed literal .17-.24. | Process death/selection replacement loses in-memory attempt/receipt; restored event object not accepted through raw import. Candidate keeps typed canonical UUID/body across restart, durable pending boundary, one-use separate permit and terminal tombstone. Existing tiny ACK parser reused only for local simulation, no real endpoint. |
| Worker .24 exact released schema | Local pure validation, existing D1/SQLite idempotency and retention tests | No new version/type admitted, no deployment/collection. Actual local Worker test proves accepted lost ACK and exact same UUID/body duplicate leaves one local row. Not evidence of actual network/remote consent or infinite dedupe horizon. |

Candidate wire size: empty primary 24 B; 1 row 48 B; maximum 1,560 B for
64 total rows (32 active), two bounded file states at publish plus tiny
lock. In-memory immutable typed rows and stage/readback also bounded;
not a measured total Java/Android heap or physical disk overhead.
No wall-clock timestamps or per-user/device IDs, only per-event UUIDv4
while queued/receipted. Terminal records retain UUID/outcome/attempt
count, no event payload or raw ACK. Explicit forget removes dedupe horizon;
withdraw purges logical primary and disables local storage. No implicit
TTL/eviction, remote deletion, physical filesystem erasure or promise
about data beyond committed write confirmation.

The initial correctness milestone is durable local opt-in, not
performance or network integration. Eventual approved transport would
require actual current approved version schema, fixed trusted destination,
privacy/consent UI review, edge abuse controls, real transport bounds and
separate user-approved build/permission/deployment change. Until then
all simulated receipts are fixtures only. The current APK is unchanged.
