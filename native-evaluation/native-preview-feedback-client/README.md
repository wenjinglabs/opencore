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
For this prospective 0.22 local-only stage, exact 0.22.0 draft creation is now
allowed and labeled prospective, but unchanged Worker schema rejects it.
0.23.0, partial or prerelease labels are rejected locally. Never substitute
an older emitting version; no real report sent.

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
checks, then validates all 70 actual synthetic released Java envelopes
(including 14 unchanged exact0.21), rejects 14 actual prospective 0.22
drafts and 588 hostile mutations (future0.23, candidate0.22, prerelease,
extra field, invalid UUID, unknown feedback/flipped fatal) against the
exact offline Worker schema. Separate synthetic shape projection only; no
actual emitting event is relabeled or sent. The
pre-release .21 denial evidence in results/host.txt and earlier .20
evidence are historical. Post-release0.21 proof in results/host-post021.txt.
No test UUID or event record retained, no network. Android integration
and server deployment/access/actual sending remain separate. The signed
client encoder/UI stays clipboard only.
