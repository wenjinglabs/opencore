# Future manual report submit gate (offline source only)

This independent pure Java contract does not integrate the Android application
or implement an HTTP connection. No manifest permission, URL settings, actual
endpoint, credential, deployment, access-policy modification, background
collector, auto-upload, persistence or remote configuration/code update.
Default Policy is disabled. The only configured factory is explicitly
`offlineFixture`, requiring synthetic approval and exact reviewed
`https://native-preview.invalid/v1/native-preview/events` reserved test
literal; it rejects every real address and all per-request/user URL input.
There is no production enabling factory, UI or transport. Future deployment
needs actual owner authorization, fixed trusted address and access/rate/quota/
retention/edge restrictions, separately reviewed Android adapter and manifest,
and release verification. Never expose an unauthenticated public report
endpoint. This source cannot authorize real sending.

After verified signed 0.24 release and its separate exact local Worker
schema review, the offline simulated policy explicitly knows 0.17.0, 0.18.0,
0.19.0, 0.20.0, 0.21.0, 0.22.0, 0.23.0, 0.24.0, not 0.25 or unknown labels; separate from future local-draft
allowlists. The caller provides actual installed version and exact existing
typed ManualFeedback.Event from a user-confirmed draft. No arbitrary string,
clipboard import, custom free text or attachments. Gate accepts only eight
actual reviewed app UI coded feedback choices and optional nonfatal
diagnostics/prior_run_unclean marker; Java uncaught/fault attribution is not
accepted by this route. Canonical encoder is compiled directly, not forked.
The gate checks exact emitted body/version/UUID shape but cannot prove
user consent or authenticity of original diagnostic evidence by itself:
future UI must preserve the existing FeedbackGate's actual local evidence,
preview and confirmation prerequisites.

## Explicit separate submission

1. Select exact confirmed immutable existing Event (no automatically generated
   report), with matching trusted configured version.
2. Explicit preview shows complete exact JSON body **including event UUID**
   and fixed HTTPS destination, no data sent or queued.
3. Separate explicit submit consumes exact current foreground Preview identity
   once, reserves at most one worker. No scheduled or background retries.
4. Worker dispatch verifies exact current attempt and time budget; trusted
   synchronous adapter must use one-use same-worker Permit.beginPost
   immediately before any connection/write. Only then can it obtain immutable
   fixed POST request bytes. No second permit, per-request target mutation,
   follow redirects, cookies or automatic retries. Cancellation before this
   linearization grants no send; afterwards actual remote receipt cannot be
   retracted. Adapter must cooperatively cancel when practical.
5. Actual callback is settled only if exact same visit/attempt/selection;
   return opaque Completion token, UI must call takeCompletion in exact
   originating live scope immediately before publishing result. Focus loss/
   destroy/cancel/selection replacement cannot show stale success. An expired
   or stale attempt must not trigger a new request.
6. Uncertain/transport failure/timeout/retryable response can be retried only
   by explicit new preview/submit of the **same Event UUID and exact body**.
   No automatic regeneration. Exact accepted/duplicate ACK is terminal for
   that selected draft; known conflict or terminal rejection does not rotate
   UUID. Cancel drops current draft; there is no persisted outbox or
   process-restart retry. Explicitly selecting an old Event after replacement
   can submit it again with same UUID; receiving Worker is idempotent within
   its retention window, not forever. Focus loss invalidates consent, retains
   in-memory event for explicit re-preview; if an ACK had not yet been shown,
   later active scope may retry same event instead of publishing stale ACK.
   While actual synchronous worker remains outstanding, no second dispatch
   or takeover; if a future broken adapter hangs, gate won't invent completion.

## Transport boundary (requirements, not implemented networking)

- Request limit 2,048 bytes for small coded-event route (strict emitted
  ASCII/UTF-8 bytes), exact HTTPS POST path, JSON UTF-8, no content encoding/
  credentials/cookies/extra parameters. No target redirects/fallback.
- Total monotonic 10 s including queue, checked before permit and after
  adapter returns, invalid/backward clock fail closed, short nanoTime wrap
  handled. Future adapter must enforce hard elapsed budget during DNS/
  connection/write/read using cooperative cancellation and bounded streaming;
  suggested actual socket operation caps 3,000 ms connect/read, never exceed
  remaining total. This gate suppresses late success only; it cannot force
  timed out transport to terminate or enforce a physical network deadline.
- Future adapter must use normal trusted TLS and hostname verification, no
  redirects, bound response headers ≤4,096 bytes and response stream ≤256
  bytes **before allocation**, no decompression, cookies, credentials,
  retries, logging of body/IDs/URL or arbitrary status error details.
  Adapter is trusted code, not data; source supplies no concrete adapter.
- Exact final endpoint metadata and no redirect, exact JSON response media
  type, no response content encoding, bounded body. Only HTTP200 with two
  exact keys (status accepted/duplicate, exact lowercase expected UUID)
  is receipt success; strict ASCII JSON subset rejects duplicate/extra
  fields, strings with escapes, wrong UUID, trailing junk/oversize. 409
  conflict terminal; 408/425/429/5xx explicit retryable; remaining 4xx reject;
  all invalid/mismatched/unknown transport responses uncertain. Receipt is
  not verified gameplay, performance, crash rate, origin identity or evidence.
- Real Worker storage/network/platform controls are independent. Nothing
  transmitted by this source. No secrets collected or needed for local tests.

## Reproducible offline verification

Run `./run.sh` (JDK21, Node24 with node:sqlite). 41,702 pure Java assertions,
424 fake transport exchanges and 322 permitted fake POST representations;
directed malformed/extra/duplicate/escaped/wrong UUID ACKs, byte mutation
sweep, 20,000 fuzz ACK byte arrays, canceled/lifecycle-stale queue/authorized
worker, deadline, clock-backwards/wrap, cross-thread permit and duplicate
start, retry body identity and late-ACK tests. All data synthetic.
Separate actual existing Worker function invoked locally against ephemeral
SQLite D1 stub, direct function call not network `fetch`: sixteen exact
canonical Java coded envelopes for eight release versions. 66 actual local
Worker response bodies checked by Java ACK/classification: 16 accepted, 16
duplicate, 16 same-UUID changed-body conflicts, 16 disabled/retryable, 2
unreviewed refusals (0.25 and separate owned EGL report kind). Earlier
0.20/0.21 simulated gates remain historical. Exact .24 requires explicit
fixture approval and actual installed version, same reserved invalid host,
explicit preview and consent; default disabled. Cross-version, fatal and
wrong-component marker inputs fail, exact same UUID explicit retry proof.
This is no real endpoint, sender, production integration or runtime enabling. Temporary random IDs/report bodies discarded after
test, none retained in repository. No real endpoint, deployment/remote
storage, Android install or user report involved.

Post-release 0.23 optional simulation proof: source policy differs by exactly
one explicit version literal. Exact previous simulation also rerun against the
old Worker. See `../release-023-postrelease-ingress/` for both local outcomes.
No signed Android source modification, real transport, credential or endpoint.

Post-release 0.24 optional simulation proof: source policy differs by exactly
one explicit version literal. Exact previous simulation also rerun against the
old Worker. See `../release-024-postrelease-ingress/` for both local outcomes.
No signed Android source modification, real transport, credential or endpoint.
