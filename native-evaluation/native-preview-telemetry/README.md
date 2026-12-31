# Native preview manual report ingress (disabled, source-only)

This separate Worker/D1 candidate accepts explicitly reviewed original
streaming preview reports. It neither sends reports nor changes any Android
app, benchmark plan runner, engine, former launcher-preview Worker or
database. Nothing has been provisioned or deployed; no account, token,
credential or actual user report has been accessed. No network calls are
made by the tests. No automatic feedback, collection, execution, update,
tuning or remote configuration endpoint is provided.

## Strict pinned contract

Only HTTPS POST /v1/native-preview/events, no query string, JSON UTF-8
body, no Content-Encoding. Envelope fields exactly:

    {schema_version:1, event_id:<random lowercase UUIDv4 per submission>,
     kind:<kind>, app_version:<pinned version>, payload:<exact payload>}

A single fresh UUID is used per manually reviewed event, not per device or
installation. Retrying the same event uses the same UUID and canonical
payload. ACK on insertion or exact duplicate contains only status and
event_id. Same UUID with any different canonical body is 409, full DB with
new UUID 429, disabled 503. Unknown route/method rejected, no public read
route, no request details in rejected responses. Controller must never
interpret ACK as verified gameplay, performance, crash rate or user consent.

- **streaming_preview_snapshot**: released versions 0.17.0, 0.18.0, 0.19.0, 0.20.0, 0.21.0, 0.22.0, 0.23.0 and 0.24.0 only,
  exact same reviewed schema-1 StreamingSnapshot.java and offline streaming_snapshot.py
  shape (0.18 through 0.24 production source byte-identical to reviewed 0.17 encoder and native Info contract), positive signed i64 revision and completed-native-draw counters
  (not identity or frame rate), fixed 9 resident sections, last draw
  counters/cache consistency, bounded logical byte fields. Unknown or
  unreleased versions rejected by ingress even if offline tooling can
  describe them. This is a point-in-time snapshot, not FPS, time, scene
  matching, thermal, RSS or physical GPU bytes.
- **streaming_plan_replay**: reviewed released versions 0.18.0, 0.19.0, 0.20.0, 0.21.0, 0.22.0, 0.23.0 and 0.24.0 only,
  exact schema-1 BenchmarkReport.java shape under
  original_generated_read_only_fixed_tick. SHA-256 refers to selected exact
  manifest bytes, not account/device/session; the server does not receive
  or execute the manifest. Nonempty 1..128 steps, each 1..500 20ms fixed
  ticks, <=6000 total ticks, <=32 window operations, exact action and
  expected moved/refused status (0/-5), exact frame/move counts and
  per-step native draw/memory consistency. Valid report requires
  monotonic_wall_ns, all steps and ticks verified, positive durations
  and exact sums, total <=120 seconds. Dispatch measurements are named
  wall-clock intervals, not FPS, CPU, GPU presentation, power or RSS.
  Invalid report accepts only known failure enum and plausible progress
  counts, plus callback target only if scope started. No partial steps,
  timing, clock or draw/memory measurements. Unstarted reports have zero
  progress and one of clock/start_proof/interrupted/deadline/native_status
  (the staged Android adapter may abort before runner.start). Ingress cannot attest that
  submitted counts, timings, hash, scope or version came from a particular
  app or device. The 0.19–0.24 read-only replay retains the exact reviewed encoder and report schema; future versions require explicit revalidation.
- **feedback**: 0.17.0, 0.18.0, 0.19.0, 0.20.0, 0.21.0, 0.22.0, 0.23.0 or 0.24.0, exact category and code, no free text.
  bug: render_incorrect, controls_issue, window_move_failed;
  performance: slow_render, stutter, memory_pressure, startup_slow;
  other: other. No attachments or free-text contact.
- **crash**: 0.17.0, 0.18.0, 0.19.0, 0.20.0, 0.21.0, 0.22.0, 0.23.0 or 0.24.0, exact component/error_code/fatal;
  component launcher, diagnostics, streaming_preview; error_code
  java_uncaught (fatal true) or prior_run_unclean (fatal false).
  No stack trace, exception message, user content or device/installation
  identifier. An unclean previous run is not a demonstrated crash;
  reports do not give a denominator.

Unknown fields fail closed at every level. Strict parser rejects duplicate
keys including equivalent escaped spellings, invalid UTF-8/BOM,
fraction/exponent/negative-zero forms, integers outside signed i64,
trailing garbage, excess depth/array/node/field/string bounds. Large
positive snapshot longs remain exact BigInt until canonical decimal
serialization, never rounded through JS Number. Input bytes are bounded
before parse: 160 KiB total (the actual synthetic max Java replay report
is 94,153 bytes before its envelope), including chunked bodies, 8s read
deadline. No decompression.

## Storage/consent boundary

Dedicated **NATIVE_PREVIEW_DB** binding and migration only; do not point it
at the renderer, performance or launcher-preview databases. Single SQL
conditional INSERT enforces the 256-row ceiling and primary-key
uniqueness atomically. Row cap also applies to concurrent writes. Duplicates
at cap remain idempotent, exact canonical body plus SHA-256 equality checked
(not digest only). One server receipt time in seconds is used for expiry.
Maximum stored canonical body 160 KiB x 256 = 40 MiB body bytes (not
including SQLite/D1 indexes/page/history/internal overhead).

Daily cron deletes rows whose receipt is >=14 days old. Deletion target
depends on cron success/actual interval (up to roughly 15 days between
successful daily sweeps), not a guaranteed physical backup/history erasure
deadline. New UUIDs may be submitted when old rows expire; duplicate
recognition exists only while original row remains retained. No implicit
overwrite, body change, or age refresh on retries.

No request IP, authorization header, cookie, device model, account,
installation/session identifier, pose, coordinate, file path or raw
manifest is inserted. UUID and plan hash still correlate their exact
event/manifest; malicious clients can lie or encode identifiers in values.
This is a strict allowlist, not anonymization or client authenticity.
The client must show exact report/category, clear destination and retention
notice and obtain explicit user manual submission approval before any send.
No client or uploader is included. Do not send original 0.17 host fixture,
synthetic or test timing as phone evidence. Do not use invalid reports or
point snapshots for comparative performance, or treat reception as consent.

## Deployment deliberately not performed

wrangler.example.toml has workers_dev=false, preview_urls=false,
INGEST_ENABLED=false, observability off, placeholder dedicated DB binding,
no credentials and no route. Owner must explicitly configure separate DB,
migration and restricted HTTPS ingress, authentication/access authorization
(for intended testers), request/body/rate and abuse limits, billing and
retention/backup policies, then verify disabled-by-default behavior and
deliberately enable. This source does **not** supply edge identity or
rate-limiting enforcement; a row/body cap is not a rate, CPU, egress, quota
or DDoS defense. Do not expose a public unauthenticated endpoint. Platform
logs/analytics/history have independent retention and may collect metadata;
config must be reviewed by owner. Dashboard, deployment, cloud credentials,
D1 remote tests and public source route all remain untouched.

## Reproducible local proof

Run from source directory with Java 21+ and Node 24 (node:sqlite):

    ./test/run-local.sh

Uses actual existing Java encoder sources to create synthetic point snapshot,
valid and invalid reports, pre-scope failure, maximally bounded 128-step/
6000-tick/32-move report in private temporary directory. Python independent
offline snapshot parser supplies directed/random synthetic mutation verdicts
for both actual Java 0.17 and 0.18 encoder outputs (2,228 cases, 228
accepted, including exact signed i64), identical to strict JS validator
plus deliberate released version pin. 0.18 actual encoder version argument, no JSON rewriting. Synthetic plan encoder still
declares 0.17; tests prove raw 0.17 replay refused, explicitly change only
version in test objects to exercise prospective 0.18 schema. Additional
fixtures now use the exact staged Android BenchmarkRunner/BenchmarkSession
with actual declared target 0.18.0, synthetic native API: valid, partial,
max, all five prescope reasons (8 reports). This is original staged Java
encoder contract evidence, not an installed 0.18 device run or attestation.

Optional exact verified combined 0.23 host JNI/EGL proof:

    HOST_JNI_DIR=/path/to/verified-0.23-host ./test/run-local.sh

Runs existing actual host replay fixture with isolated test-only report
capture insertion (no production source edit), real Java -Xcheck:jni and
Mesa software GLES3 pbuffer then exercises identical version-transform
test contract. Also runs the exact production 0.22, 0.23 and 0.24 read-only corpora twice each with actual combined JNI/EGL, with eighteen terminal reports validated and inserted into local in-memory SQL only. Requires plans-022, plans-023 and plans-024 corpus source. No raw report persists; private temp is removed. Host
protocol acceptance is not device performance evidence.

Local Node Request/Response Worker with in-memory SQLite adapting the actual
D1 prepared SQL migration: seven suites passed, including exact JSON/long
counter idempotency, same UUID changed body (even mock digest coincidence)
reject, 49 invalid replay mutations, hostile duplicate/escaped keys,
UTF-8/BOM/UUID/version/metadata/depth/count/size and chunked-body checks,
all reports coded/no arbitrary text, exact 160 KiB cap, atomic SQL ceiling,
duplicate at cap and expiration. Optional actual host replay local test
passed too. Independent Python replay validator matched 2,479 generated
replay mutation verdicts (209 accept) and three grouping/privacy tests.
See ../voxel-opt/triage/STREAMING-PLAN-REPLAY.md. SQLite adapter tests SQL semantics; not Cloudflare runtime,
network, D1 remote isolation/concurrency, production telemetry or device
performance verification.

0.19 version allowlist extends only the exact old read-only snapshot, replay and coded feedback/crash shapes after the signed APK and Core have been independently verified. It does not accept editable-world state, lease, paths, identifiers, raw crash stacks or new report fields. Synthetic actual Java 0.19 encoder output and offline Python parity are rechecked; no Worker deployment, report upload or automatic telemetry is enabled.

0.20 exact allowlist added only after independently verified actual signed APK and two native Core reproducibility builds. Same prior read-only and coded shapes; local manual feedback UI never sends. At that release gate, future 0.21 was rejected; no Worker deployed.

## Verified 0.21 post-release local gates

After independently verified signed 0.21 APK/Core, direct source/remote
tree audit and dual native reproducibility, extend only four exact version
allowlists for the unchanged original read-only snapshot/replay and coded
feedback/crash schema. Prior four supported app versions are unchanged
(replay never admitted 0.17). At that historical release gate, version 0.22, partial/prerelease labels,
unknown fields, and the new separate owned_egl_operation_window report
kind remain rejected. No edited world/scene, lease, device/path, arbitrary
message or raw crash trace accepted. The APK retains the original local
draft/copy source (including its build-time candidate notice), no send.

Eight offline SQLite-adapted Worker suites pass. Five actual Java snapshot
versions with independent Python parity: 5,585 cases, 585 accepted. Four
exact versioned replay fixture sets (8 each, including pre-scope/partial/
max) plus 7,129 Python parity cases (416 accepted). The actual verified
combined 0.21 host produces six genuine production-format corpus terminal
reports, each accepted locally; this is not physical phone evidence.
All 70 canonical typed Java coded envelopes (14 per exact version, including
0.21) produce exact local accepted/duplicate ACK, hostile 0.22/partial/
prerelease labels refused, 54 owned-EGL envelopes made from retained
synthetic actual host reports refused. Raw synthetic IDs/timings are
discarded. Cloudflare runtime/network/remote DB are not tested/deployed.

## Verified 0.22 post-release local gates

The verified signed Android 0.22 APK/Core and two independent native builds
are the release prerequisite. Only **four exact version literal insertions**
to schema.mjs: original streaming preview snapshot, original streaming
fixed-tick plan replay, coded feedback and coded crash. All other schema,
Worker logic, SQL migration, row/byte limits, retention and disabled-default
ingress settings unchanged; no accepted arbitrary new field, identifier,
world/owner/lease data, paths, free text, binary update, or owned-GL report.
At that historical 0.22 gate, future 0.23, partial/prerelease and wrong envelope/payload version rejected.
Signed production Android encoder and local draft/copy UI are byte-unchanged,
including the historical build-time 0.22 prospective label; this local
receiver review **does not enable sending or deploy a Worker**.

Exact unchanged original Java snapshot encoder: six versions, 6,708
independent Python parity cases (708 accepted). Exact Java replay encoder:
five versions × eight fixtures, 8,792 independent Python parity cases
(496 accepted), seven local replay tests. Actual verified combined 0.22
host JDK/JNI/Mesa, 89 corpus checks and six terminal reports accepted in the
in-memory SQLite D1 stub; prior 0.21 step digests match. 84 actual canonical
Java coded envelopes (14 each including exact 0.22), accepted/duplicate
ACK, 63 owned-EGL report envelope refusals; eight Worker suites pass.
Historical pre-release exact schema can be supplied as
PRE_RELEASE_WORKER_SCHEMA to the same local test (source must differ only by
four literals, prior 0.21 positive controls). The pre-0.22 Worker rejects
six actual 0.22 host replay payloads/envelopes and authentic 0.22 Java
synthetic snapshot/replay/coded shapes. No real network or deployment,
Cloudflare runtime/remote D1, physical device, performance, crash rate or
consent attestation. Temporary synthetic report IDs/timings are removed.

## Verified 0.23 post-release local gates

Exact four release-version literal additions only for the four existing kinds.
The definitive signed 0.23 source/UI/native release was separately approved;
unchanged APK, handler, migration, route, permissions, storage, access controls
and disabled config. No uploaded reports, endpoint, deployment, current
owned EGL or process-boundary report type. At that historical gate future0.24 was still denied.
See `../release-023-postrelease-ingress/` for actual signed source encoder/host
corpus dual state (29 exact legacy reports each0.22/0.23; candidate old denies
all29 .23; released accepts58 plus58 exact duplicate ACKs; future/owned/mismatch
refusals with zero DB operations), maintained prior parity and optional
separate offline simulation. All data authored synthetic/actual host pbuffer,
not phone telemetry or performance evidence.

## Verified 0.24 post-release local gates

Once the definitive signed 0.24 APK and Core were independently verified,
only four literal version additions to the unchanged four legacy report
kinds were reviewed. No changes to the signed app, schema shape, handler,
migration, route, storage, access restrictions, deployment or disabled
config. Future0.25 and new owned EGL/phone process-boundary reports remain
denied. No real sending or collection capability is introduced.
See `../release-024-postrelease-ingress/` for exact source pins and offline
tests, including prior-schema refusal of actual 0.24 encoder output and
positive 0.23 controls. Local Java/host report fixtures are not phone
performance evidence or origin/consent attestation.
