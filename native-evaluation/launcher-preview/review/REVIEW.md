# Independent launcher preview review

This review concerns a preview shell and isolated renderer CPU probes, not
a playable Minecraft engine or performance guarantee. No real phone report,
game save, device identifier, release key, Cloudflare login or external
endpoint is used or deployed in review.

## Acceptance gates
- UI clearly says not playable; no fake launch button/game play success,
  hidden feature, synthetic claim of real FPS. Previous renderer exact
  synthetic workload and validation retained; package distinct from existing
  standalone benchmark and Adaptive Bench. If bundled Activity exports,
  only launcher entry exported, no unintended deep links/services/providers.
- User-only transmission: endpoint empty initially, HTTPS only, no TLS override,
  no redirects, URL includes no credentials/query/fragment. No hardcoded
  destination/token, no automatic upload, no background retry. Select a specific
  event and confirm named destination/type; display what is sent. Endpoint
  change does not silently forward an already authorized event to a different
  destination. URI normalization used for binding where persistence matters.
- Privacy: only allowlisted diagnostic fields, bounded explicit user text with
  clear consent and warning not to include secrets. No raw stack trace, paths,
  usernames, chat/world info, serial, advertising/account ID, tokens in report
  or logs; UUID identifies event only. OS device model/API/ABI/timing may be
  identifying in context; explain ordinary server network metadata.
- Crash semantics: explicit uncaught exception marker only when observed;
  normal exit/kill/force-stop/background/restart without clean flag classified
  unclean/interrupted, not confirmed crash. Never invent native crash/ANR traces.
  Preserve normal default handler/termination; no network or large file work
  in crash handler. Persist only bounded local private marker/outbox; no
  continuing process after crash, preserve app startup recovery.
- Strict schema and event kind-specific validation on client, server and
  offline triage. No generic arbitrary object forwarded, no accepting unknown
  event shape, duplicates, invalid times/UUID/NaN; bounded report/body/count.
  Dedupe retries via stable event ID and content; conflicting body 409 and
  no overwrite. Correct ACK required to dequeue. Failed/unconfirmed retains
  local result or explicit user deletion. No silent deletion.
- Local noBackup/private storage; explicit queue management, retention stated.
  Receiver secret-bearing writes and read/admin separate; no logs or public
  diagnostic read; bounded storage and retention; local tests use generated
  data only. Backend source/template not deployed. No fabricated URL or
  durable APK signing identity. Use protected release key, no keys in source
  or packaged assets.

## Reviewed implementation and verification
Frozen envelope exactly schema_version/event_id/kind/app_version/payload.
Feedback category plus explicit reviewed text up to 1000; common credential,
path, email/phone/link markers rejected best-effort, not anonymization.
Crash only component/fixed error_code/fatal; prior_run_unclean=false does not
mean a proven safe exit or identify cause. Java uncaught incident marker chains
the preexisting fatal handler; no Throwable text, network or lock on fatal
path. Recovery journals store fixed incident UUID and delete prior marker
before deleting an already saved Java fatal journal, preventing duplicate
unclean inference if interrupted at that boundary. Local event UUIDs are
not persistent device IDs; local file timestamp not sent. App noBackup dir,
atomic per-record file publication, 7-day/32 records/512KiB oldest eviction,
user can inspect/export/delete before sending. Queue retention disclosed.
Performance event only inner validated benchmark, suite/profile and ordinal
thermal endpoints; outer device fields intentionally not transmitted.
No actual game launch, sign-in/resource fetch or Java fallback. Renderer
Activity is private and retains original JNI + validator. Main UI requires
manual local report selection and exact content preview, explicit confirm
with full user-entered endpoint, fresh consent for each send, no default
endpoint, no auth token or automatic retries, no network in crash path.
Transport requires HTTPS/443/exact path and no query/userinfo/fragment,
default TLS validation, no redirects, 64KiB body, 4KiB reply, positive exact
matching two-field ACK before delete. Read and connect timeouts plus response
wall budget; DNS/TLS/write cannot be promised strict total deadline with
platform HttpsURLConnection. Same event ID is reused if confirmation fails.

Worker source template intentionally DISABLED until explicit operator
enablement and edge rate/abuse controls; no account or deployment used.
Unauthenticated ingestion if enabled; not safe as unrestricted production
endpoint. Dedicated D1 row cap 512, body 64KiB, daily scheduled 14-day
expiry. No public read/admin or outbound route, no log of headers/IP/body
by Worker, though Cloudflare infrastructure sees normal network metadata.
D1 stores submitted payload in plaintext with data-access privilege.
Conditional SQL insert and primary key dedupe; canonical payload SHA
matches duplicate, conflict 409 original preserved. Caps do not bound
request charges/abuse; no production claims.

Independent Worker/SQLite test: 57 assertions pass, 7 complete synthetic
valid event fixtures (including all four native renderer profile bodies from
host references adjusted solely to Android schema markers), 28 malformed,
lexical number/duplicate keys and obvious private marker rejection; disabled
default rejected, 8 concurrent retransmissions one accepted/seven duplicate,
record conflict preserves bytes, no GET/HTTP/query, request cap, encoding,
retention. No physical device data or external network. Independent local
triage applied to same 35 synthetic events: 7 accepted/28 rejected, all
unknown-thermal performance groups excluded, no feedback excerpts or IDs,
crash_rate null. Triage cannot establish same handset or real foreground
attestation after outer details omitted; no actual game/FPS/energy claim.

Final APK SHA256 98e1110ada1eb2dc341f84dd5ac0e0f30ef3e895efb5e50d0557c1399347df18.
Signature v3 verified, independent test signer, io.opencore.launcher.preview
version1/0.1.0 API29+, target35. Only INTERNET; cleartext/backup disabled;
exported launcher, private renderer Activity. DEX/native and six license
notices only; signed archive no keys, source input, fixtures, game/runtime.
16KiB zipalign and four ELF64 AArch64 PT_LOAD align 0x4000; stack RW not X;
only libdl/log/m/c system libs and original JNI exported. Extracted native
library byte-identical to previously audited standalone Renderer Bench,
SHA256 437b3b4bc50acfa4bc311e018112354c331a8b03c3c8d5fd2ad4c68af4fd6859.
Final app source timestamps before signed APK. No blocker for delivering
as a preview APK with acknowledged limitations; phone installation,
Android crash/foreground persistence and real HTTPS service remain device
verification gates. Cloud resets can lose test signing keys.
