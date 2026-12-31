# 0.23 postrelease legacy local ingress proof (patch only; no deployment)

This is a **source-only review package**, after the definitive signed0.23 APK
and Core were independently approved. Their artifact SHA, source commit/tree,
Android classes/manifest, libraries and release files stay untouched. No
configured endpoint, DNS, Cloudflare deployment, credentials, R2, network
request, public upload, automatic collection, user/device data or new report
kind. The disabled template remains disabled; no assumption that any real
Worker has been activated or updated. Actual SDK/ARM device measurements are
not implied by local synthetic/host encoder proof.

## Exact proposed admission change

- `worker.patch` is five text paths: **only four exact literal additions**
  `'0.22.0'].includes(` → `'0.22.0','0.23.0'].includes(` in `src/schema.mjs`,
  for the existing `streaming_preview_snapshot`, `streaming_plan_replay`,
  coded `feedback` and coded `crash` allowlists. Existing schema version,
  field validation, clocks, bounds, lexical i64 handling, route, retention,
  idempotency, body/row caps, and other logic byte-identical. Four associated
  source-test/fixture runner/parity files updated for explicit postrelease
  states. `worker-docs.patch` updates the corresponding current README only;
  historical candidate proofs unchanged. `worker-pins.json` records each
  exact source before/after SHA.
- Prior exact schema SHA
  `7ca24eec8032aeaf59233c95130785e2acb39c9491f0be1c442f1e5880911597`.
  Proposed local release schema SHA
  `4734a5c30cef987cf57a198cfc25f5b41116ee04f70597cfb9780240e7faf1dd`.
  Worker handler unchanged
  `c19f2c2fda18906c4a5d9ff08676f34f0a34f5c94eb90f67b3ace9af563d84dc`;
  D1 migration unchanged
  `91980b1815290c4ac585e70fdecacd3d398b72f4fb1b3709bb6210cb9cad26f3`.
  Exact bytes and four-literal diff verified independently in generated copies.
- The older version0.22 remains admitted; default disabled 503 unchanged.
  Future0.24, version aliases/partial/prerelease/whitespace, mismatched inner
  versus outer version, owned EGL operation windows and unrelated new report
  kinds remain denied. No app endpoint/permission or new upload authority.

## Actual signed-source fixtures and local dual Worker proof

`make-fixtures.sh VERIFIED_023_HOST_OUT NEW_OUT` validates the entire exact
reviewed signed73 Java source hashes (+ selected fixture/corpus files based on
release commit `6cf9ad3f26fde5bed134ab840fdb143cdd66a192`, tree
`138f92a72fa4a4091a1fd039cd8a8a9d9ec3fe4d`). Java encoders unchanged compared
to signed app. Verified actual 0.23 combined host JNI DSO hash
`37baefdc6894d7fb9d6fb714c8d3276c815805d10fd9acc7bdd629ba27ac2a2a`.
Fresh actual Java fixtures each version0.22/0.23: 1 snapshot,8 replay
(valid/partial/max and five prescope failure types),14 canonical coded
feedback/crash. No manual version-relabeling for these actual encoders.
Actual host Mesa pbuffer replay corpus: two runs each of the three exact
plans (steady walk, signed window, teleport stress),6 actual terminal
reports/version. Exact per-step pixel trace repeats,92 host assertions/version,
strict offline validated authored plan digest, action/tick/move/count parity and
0.24 rejection. Raw synthetic bodies/reports remain in temporary scratch, no
record/device/user identity or real report published. Host is not a phone.

`prepare.py NEW_STAGE` checks exact prior schema/handler/migration and generates
candidate and released copies, the exact source patch and per-file hashes.
`node dual-state.mjs STAGE FIXTURES PATH_TO_PRIOR_OWNED_HOST_REPORT_JSONL`
invokes the two actual Worker handlers **locally**, ephemeral in-memory SQLite
D1 adapter, same exact 29 emitted legacy events/version in both states:

- Candidate/prior schema: 29 actual .22 accepted +29 exact duplicate ACKs;
  all29 actual .23 denied (including all15 snapshot/replay payload validators
  and envelopes plus14 coded envelopes). 238 total rejects.
- Released proposed schema: 58 actual .22/.23 accepted +58 exact duplicate
  ACKs. 209 total rejects. No mutation of original signed source/report shape.
- Both states: 29 future0.24 rejects,63 owned EGL actual valid/invalid report
  envelopes/relabel rejects,117 malformed/mismatched versions refused. Every
  denied request status400 and stable `rejected`, **zero DB prepare operations**
  and unchanged row count. Disabled binding503 and zero DB operations. No
  real endpoint call; `Request` uses a reserved `.invalid` URL and direct
  Worker function invocation. Reproduced dual result byte-for-byte on exact
  frozen schema/handler/migration.

## Maintained ordinary regression after proposed patch

Independent disposable source tree with only `worker.patch` applied. Both
ordinary pure-source and optional actual `HOST_JNI_DIR` path passed. Exact
prior schema supplied as `PRE_RELEASE_WORKER_SCHEMA` verifies four-literal
change and rejects all actual .23 snapshot/replay/coded payloads +6 actual
.23 host corpus envelopes, without rejecting positive prior .22 controls.
Full Worker Node8/8: Python snapshot parity 7833/833 accepted, replay parity
10559/582 accepted, exact max replay body94,153B, 98 actual canonical Java
coded controls across seven versions, exact duplicate ACK, 72 owned EGL
rejects,49 invalid replay mutants, hostile caps/retention/concurrency/privacy.
Separate local replay8/8 and actual .22/.23 host corpus12 terminal reports
accepted locally, again verified independent pixel traces and offline schema.

## Optional separate offline transport-model patch

`transport.patch` changes only a single exact .23 release-version literal in
standalone `ManualReportTransport.java`, plus three local test/fixture paths.
No real sender, consent scope, destination, API, Android production source,
request/response parsing, timeout, queue, worker, retry or physical networking
changed. Exact fixed `.invalid` host and disabled default remain; future.24
and wrong installed-version/approval report denied. `transport-docs.patch`
is separate. One may choose not to adopt simulation patch; it is not a
requirement for the Worker schema. `prepare-transport.py NEW_STAGE` regenerates
this patch and pin record from exact baseline.

- Old candidate simulation independently reran against unchanged old Worker:
  41,619 offline assertions,418 synthetic exchanges,316 permitted fake POSTs;
  actual Worker50 ACK/error bodies (12 accepted,12 duplicate,12 conflict,
  12 disabled/retryable,2 unreviewed rejects).
- New proposed simulation against proposed released Worker:41,660 offline
  assertions,421 synthetic exchanges,319 permitted fake POSTs; 58 actual
  Local Worker ACK/error bodies (14 each accepted/duplicate/conflict/disabled,
  2 unreviewed rejects). Same explicit preview/consent and same UUID retries,
  cross-version and inappropriate coded events denied. No real network.

All four patch files `git apply --check` pass from pre-postrelease source.
This directory does not apply them. Review and apply `worker.patch` and
`worker-docs.patch` separately from optional `transport.patch` and
`transport-docs.patch`; **never apply docs for unadopted optional simulation**.
Keep reviewed signed0.23 artifact source commit/tree pinned. Reproduction uses
an isolated copy of the pre-postrelease source with exact old Worker schema,
not a subsequently enabled server or changed signed source. Results are
sanitized aggregate/test evidence only under `results/`, no raw reports or IDs.
