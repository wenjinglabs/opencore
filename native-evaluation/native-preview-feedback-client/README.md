# Manual local feedback / prior error event draft

This is a separate source-only client encoder for the existing disabled
Native Preview Worker schema. It does not collect exceptions, log
stacks, persist identifiers, use Android, perform network calls or
send any real report. No production APK or Worker ingress change in this
candidate preparation. Verified released 0.17.0/0.18.0/0.19.0/0.20.0
retain exact local envelope behavior. The next **prospective local-only**
0.21.0 draft encoding is separately approved for an isolated candidate, not
server acceptance or permission to send. Actual 0.21.0 drafts are rejected
by the unchanged released-version Worker pending signed release proof and
separate review. All other versions (including 0.22.0, partial or prerelease
labels) are rejected locally. Never substitute an older version.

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

`./run.sh` builds fresh JDK classes, 344 typed draft/retry/concurrency
checks, then pipes 56 released synthetic Java envelopes to the exact offline
Worker schema, plus 280 hostile mutations (0.21/0.22 version, extra field,
invalid UUID, unknown feedback/flipped fatal). It also tests 14 prospective
0.21.0 drafts: real exact 0.21.0 version rejected by unchanged pre-release
Worker; shape checked with separate synthetic 0.20 fixture projection,
never rewriting the actual emitted draft or Worker ingress. Future 0.22
rejected. No test UUID or event record retained, no network. Android
integration and server deployment/access/actual sending remain separate.

Post-release 0.20: verified signed artifact and Core, separately extended
the local Worker schema's exact version allowlist. Current offline test
now checks all 14 actual local 0.20 drafts accepted by that local schema
and future 0.21 denied at that time; the recorded 0.20 tests are historical. The prospective 0.21 local draft now follows the separately tested path above.
The released encoder/UI still has local-only framing and never sends,
and no deployed receiver has been configured.
