# 0.24 postrelease legacy ingress (source-only local gate)

Definitive signed APK/Core 0.24 have separately passed package/source and
native reproducibility review. Source artifact commit/tree remains pinned
to public release commit 3853c6fab0449f87758a3fe735b765ec831a0903 and tree
808b76277d5652da8545c21bf9bcb6b219698bb0. This source-only patch does not
change any signed artifact or enable uploading, deployment or remote storage.

## Exact scope

`prepare.py NEW_STAGE` generates old and proposed local Worker copies and
`worker.patch` (five text files, exact source before/after pins). Exactly four
`'0.23.0'].includes(` → `'0.23.0','0.24.0'].includes(` literal insertions in
schema.mjs are the only production-receiver logic changes, for existing
snapshot/replay/feedback/crash schema. All other changes are fixture tests.
Old schema SHA4734a5c30cef987cf57a198cfc25f5b41116ee04f70597cfb9780240e7faf1dd;
new6745e999e62511ddfec046bf3f1deb8d35c270b85d19853f2624b9577fd48cb1.
Handler, migration, endpoint template, access policy, bounds, retention and
disabled default unchanged. No credentials, endpoint/config edits, network,
real report, device, owner/pose/world data, or new report kinds. No actual
Worker deployment or claim that an endpoint exists.

`worker-docs.patch` is separate and accompanies adoption of the Worker patch.
Do not apply documentation alone; preserve historical source releases.

## Fresh local tests following environment rebuild

Exact recovered Worker patch SHAfd9bee8e5fc6762bc3ec16d11a94cbf6de84d7ef9b53a6e6c115ab629737b17e
matches the pre-reset verified patch byte-for-byte. Fresh pure-source
`test/run-local.sh` after patch with exact prior schema in
PRE_RELEASE_WORKER_SCHEMA succeeded. Worker Node8/8; Python replay9/9;
snapshot8960 mutations/960 accepted, replay12430/674, 112 actual canonical
Java coded controls (14/version),81 owned EGL rejects,49 invalid replay
mutations, exact duplicate, hostile/cap/retention/concurrency checks.
The exact prior .23 validator rejects actual .24 Java snapshot1/replay8/
coded14 with explicit .23 positive controls. No host replay was included
in this pure-source run.

`make-fixtures.sh REVIEWED_024_STAGE VERIFIED_HOST NEW_OUT` requires exact
reviewed 74 Java sources, existing .23 schema/handler/migration and
explicitly verified host DSO SHA in EXPECTED_HOST_SHA. Uses the exact signed
source encoder, actual declared .23/.24 Java and host replay corpus fixtures,
and existing synthetic phone-process boundary report, with no relabelled
positive samples. `node dual-state.mjs STAGE FIXTURES OWNED_HOST_REPORTS`
runs both handlers locally with entirely ephemeral SQLite, exact
accepted/duplicate/rejected responses, denied zero DB operations, disabled
503. Raw fixtures remain private scratch; source-only aggregate evidence here.
No physical device, presentation, frame rate or client attestation claims.
The explicit `--java-only` mode of both scripts excludes all host fixtures
without silently downgrading a full run. Fresh Java-only dual-state passed with
23 actual canonical events per version: old accepts23+23 duplicates, denies
all23 .24; proposed accepts46+46 duplicates. Both deny future23, malformed/
mismatch87, owned252 and phone28 (all synthetic/host historical, no device).
Zero denied DB operations, disabled503 in both. Results in
`results/dual-java-only.json`.

Fresh full actual host proof passed on rebuilt old100 source DSO
c2c780706779c2455311f4ec340b4574544bc272be2e929818aa94c965c1fb96.
This is the new host-path build, not a claim to recover the pre-reset host
binary hash. Exact host121 JNI symbols include test helpers; previous
signed ARM64 DSO remains unchanged. Host class/library SHA and sizes are
in `results/host-provenance.json`. Actual .23/.24 each95 session checks
and6 terminal reports (three plans, repeated exact per-step pixel traces,
strict independent offline schema/plan/action/count validation). No hash/
raw scene/report or IDs from individual fixtures persisted here.

Full dual-state `results/dual-state.json`: each version29 exact emitted
legacy events (1 snapshot,8 Java replay,6 actual host replay,14 coded).
Old .23 handler accepts29 and29 identical duplicate ACKs, rejects all29
actual .24. Proposed .24 accepts58 and58 identical duplicate ACKs.
Both reject future29, mixed/malformed117, owned252, phone28, total
455 old/426 proposed, zero denied DB operations, disabled503. Direct
report payload denials75/60. No origin/consent attestation, device, network
or deployment claims. This is **fresh** independent local Worker/SQLite
execution using actual authored synthetic Java and Mesa pbuffer JNI.

The optional maintained `test/run-local.sh` full HOST_JNI_DIR path also
passed freshly with the rebuilt host and exact prior schema, using
JAVA_TOOL_OPTIONS='-XX:ActiveProcessorCount=2 -XX:+UseSerialGC' to bound
host fixture JVM workers (not a performance comparison). An initial rerun
stopped before host execution on a transient synthetic Java output JSON
parse failure; no success was counted and the cause was not established.
The complete fresh retry passed eight Worker suites, nine Python replay
tests, all independent verdicts, and actual .22/.23/.24 corpus eighteen
terminal reports with each95 session checks (twice each three exact plans).
The exact old .23 validator refused all actual .24 Java/coded plus6 actual
host replay reports; old .23 positive controls. Aggregate only in
`results/maintained-host.txt`; no raw reports/identities retained.


## Optional offline simulation, separate adoption

`prepare-transport.py NEW_STAGE` generates `transport.patch` and exact pins.
Only one .24 literal addition in offline ManualReportTransport policy plus
three source-test paths. Default disabled stays; reserved .invalid endpoint,
same explicit preview/consent/UUID retry, limits and ACK semantics unchanged.
Never introduces real HTTP, Android sender, URL settings, user consent or
automatic reporting. Old simulation freshly passed41661 assertions/421 fake
exchanges/319 permitted fake POSTs and58 actual local Worker ACKs. Proposed
simulation freshly passed41702/424/322 and66 ACK/error bodies, 16 each
accepted/duplicate/conflict/disabled,2 future/unreviewed kind denials.
The optional simulation is not required for Worker acceptance.
`transport-docs.patch` is a separate companion only when simulation is adopted.

All four patch files passed git apply --check from pre-postrelease source.
This directory does not itself apply any patch. Network, remote D1,
Cloudflare runtime and physical Android have not been tested/deployed.
