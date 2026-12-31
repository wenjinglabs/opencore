# Launcher preview telemetry, source-only

This is **not a deployed endpoint**, a release/update system, or a production
game launcher. It is an opt-in ingestion component for the launcher preview's
user-reviewed feedback, renderer benchmark diagnostics, and crash markers.
The preview's outbox sends a single event only after user confirmation to its
user-supplied HTTPS endpoint. There is no authentication secret or destination
bundled here, no external data export, and no integration with the existing
phone-bench-v2 database or release bucket.

## HTTP contract

`POST https://<operator-host>/v1/launcher-preview/events` without query parameters.
Content-Type: application/json, UTF-8, no compression, max 65,536 bytes.
One event per request; retries must keep the same canonical UUIDv4 and same
event values. The exact envelope is:

```json
{"schema_version":1,"event_id":"00000000-0000-4000-8000-000000000001","kind":"feedback","app_version":"0.1.0","payload":{"category":"bug","message":"加载后返回按钮没有响应"}}
```

| kind | exact payload |
|---|---|
| feedback | category: bug / performance / other; message: nonblank, ≤1000 Unicode codepoints. Obvious sensitive markers rejected. |
| crash | component: launcher / diagnostics; error_code: java_uncaught / prior_run_unclean; fatal: true exactly for java_uncaught. |
| performance | suite: padding / sides; profile: quick / full; thermal_start and thermal_end: null or integer 0..6; benchmark: exact existing renderer-bench native report. |

Performance accepts only pinned renderer benchmark fingerprints, target_os
android, target_arch aarch64, thread CPU time, exact oracle counts, sample
orders/counts, known digests, and valid fixture identifiers. No outer report,
device metadata, or phone model. Thermal values are reported, not inferred.
Ingest shape validation does **not** authenticate a physical device or prove
clock measurements; a malicious client could manufacture plausible data.
These raw microbenchmarks are not gameplay FPS, GPU utilization, or power
measurements. Slots in an app version cannot silently change benchmark hashes.

* 200 `{"status":"accepted","event_id":"<id>"}`: stored.
* 200 `{"status":"duplicate","event_id":"<id>"}`: same UUID and equivalent JSON,
  already stored. JSON property order does not matter. Retry is safe.
* 409 `{"status":"rejected"}`: UUID already stored with different event content.
  Do not silently generate a new ID to evade conflict.
* Other failure responses have only `{"status":"rejected"}`. 400/404/405/413/415
  are permanent request problems; 408/429/503 are retryable with bounded backoff
  and user control. No automatic send is required.
* No GET, list, admin, download, or configuration-management routes.
  There is no public CORS or browser API integration.

## Privacy, limits, and retention

D1 stores only canonical event JSON, UUID, kind, SHA-256, and server receipt
time. The worker does not persist request headers, IP addresses, user,
installation/device IDs, file paths, full exception messages, or stacks.
Feedback is deliberately free text, which may contain personal information:
review exact text before sending. Obvious emails, URLs, paths, long
token-like strings and control characters are denied server-side as
defense-in-depth; this cannot guarantee anonymity or scrub every secret.
The host/network provider may retain connection metadata independently;
operators must review platform logging, backups/Time Travel, and privacy
commitments before enabling real collection.

One conditional INSERT atomically caps the table at 512 rows (≤32 MiB of
canonical body bytes, not D1 total storage), and the primary key prevents
duplicate UUIDs within retention. Daily scheduled cleanup deletes records
at or older than 14 days; rows may remain until the next successful run
(roughly one extra day, longer if the scheduler fails). Same UUID can be
accepted anew after the row expires. D1 backups and external exports have
separate retention and must be governed by the operator. A full database
returns 429; duplicate retries remain idempotent at the cap.

## Local verification only

Run `node --test test/worker.test.mjs` from this directory, Node 24+ with
built-in SQLite. Tests use the actual SQL migration in a disposable in-memory
SQLite database and a D1-shaped adapter. The historical Linux host fixture
JSON files are read only to verify parser shape by creating synthetic values
with Android labels in memory; **never publish those as device measurements**.
The worker is not run in a real Cloudflare isolate in this test.
No dependency install, credentials, external send, or real DB creation occurs.

## Operator gate (not performed)

`wrangler.example.toml` is intentionally inert: workers.dev and preview URLs
disabled, no route, fake DB UUID, ingest disabled. Provision a **dedicated**
preview D1 database; never use the existing benchmark DB. Before a future
deployment, obtain user/owner approval, configure host access controls and
request-rate limiting/abuse protection at the edge, document whether external
clients may send, and validate logging/retention. This unauthenticated route
permits fake events and cost/availability attacks if exposed to the public.
The row/body caps limit stored payload, **not request count or compute bill**;
the flag is not a substitute for authentication or rate limiting. Deploying
requires separate configuration, quota checks, and an explicit decision.
Keep private credentials/config out of Git.

Analysis is offline and evidence-gated. Aggregate only suitable report
suites/revisions/profiles and record the valid/invalid/thermal filtering.
Use crashes as coded markers (an unclean prior exit is not proof of a
crash), not as automatic root-cause conclusions. Proposed fixes require
independent regression tests, review, measured comparison on phones and
owner-approved release; received feedback cannot execute code or update apps.
