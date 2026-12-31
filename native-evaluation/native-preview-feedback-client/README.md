# Manual local feedback / prior error event draft

This is a separate source-only client encoder for the existing disabled
Native Preview Worker schema. It does not collect exceptions, log
stacks, persist identifiers, use Android, perform network calls or
send any real report. Verified released 0.17.0/0.18.0/0.19.0/0.20.0
and 0.21.0 retain exact local envelope behavior. The unchanged signed
0.21 client source still marks its build-time prospective local draft;
after separate signed APK/Core and dual-build verification, the exact
unchanged 0.21 envelopes now pass the separately reviewed local Worker
schema. This is not a deployed receiver or permission to send. All other
versions were rejected locally at that historical 0.21 release gate.
At the historical prospective 0.22 local-only stage, draft creation was
allowed and labeled prospective, with Worker ingress rejecting it. After
separate verified signed 0.22 release and exact local Worker allowlist
review, the **unchanged** 0.22 draft encoder's coded envelopes pass local
schema only. Its production prospective label and local copy behavior are
not modified or re-signed here. 0.23.0, partial or prerelease labels are
rejected. Never substitute an older emitting version; no real report
sent, deployed receiver, network client or automatic telemetry.

The caller chooses an existing typed feedback code or a typed previously
observed local error condition. The draft shows only the exact coded
payload and version; confirm creates one UUIDv4, reused for a retry of
that exact event. Cancel prevents further confirmations of this draft;
it cannot retract a previously returned copy. A future UI must obtain
explicit user confirmation and must not infer real crash evidence from
this encoder alone. In particular prior_run_unclean is nonfatal, not a
proven crash or a basis for a crash-rate denominator. No free text,
device ID, path, account, location, world, stack or attachment field.
No endpoint is deployed; this is only the local manual envelope.

`./run.sh` builds fresh JDK classes, 407 typed draft/retry/concurrency
checks, then validates all 84 actual synthetic released Java envelopes
(including 14 unchanged exact 0.22) and rejects 588 hostile mutations
(future0.23, partial/prerelease, extra field, invalid UUID, unknown
feedback/flipped fatal) against the exact offline Worker schema. No
actual emitting event is relabeled or sent. Historical pre-release .22
and post-release0.21 gates remain previous evidence; new post-release
0.22 proof in results/host-post022.txt.
No test UUID or event record retained, no network. Android integration
and server deployment/access/actual sending remain separate. The signed
client encoder/UI stays clipboard only.

Explicit `./run.sh released` (default) uses the adjacent reviewed local
Worker schema; `./run.sh candidate` in a separately archived exact prior
schema tree checks 70 accepted earlier drafts and all14 exact 0.22
denied. Both states 407 Java assertions and 588 hostile mutants rejected,
with exact emitting versions, no production code or runtime enabling.
Mismatched state/schema refuses. No external schema override.
