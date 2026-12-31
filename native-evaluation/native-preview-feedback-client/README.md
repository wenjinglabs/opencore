# Manual local feedback / prior error event draft

This is a separate source-only client encoder for the existing disabled
Native Preview Worker schema. It does not collect exceptions, log
stacks, persist identifiers, use Android, perform network calls or
send any real report. No production APK change. Existing verified
released versions 0.17.0/0.18.0/0.19.0 retain their exact behavior. Root explicitly
authorized prospective **local-only** 0.20.0 emitting drafts for the next
candidate; this is not release verification or ingress authorization.
Worker continues to reject 0.20.0 until signed release proof and separate
review. All other versions (including 0.21.0, partial or prerelease labels)
are rejected locally. Never substitute an older version.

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

`./run.sh` builds fresh JDK classes, 281 typed draft/retry/concurrency
checks, then pipes 42 released synthetic generated envelopes to the exact
offline Worker schema, plus 168 hostile mutations (wrong version, extra field,
invalid UUID, unknown feedback/flipped fatal). It also tests 14 exact
prospective 0.20.0 envelopes: real draft version0.20.0 rejected by unchanged
pre-release Worker, shape checked using separate synthetic released-version
fixture projection for the existing payload contract, not by rewriting the
draft or altering the app or ingress. No test UUID or event record retained.
Android UI integration remains separately reviewed; server deployment/access
controls and explicit actual sending remain separate.

Post-release 0.20: verified signed artifact and Core, separately extended
the local Worker schema's exact version allowlist. Current offline test
now checks all 14 actual local 0.20 drafts accepted by that local schema
and future 0.21 denied; the recorded pre-release test remains historical.
The released encoder/UI still has local-only framing and never sends,
and no deployed receiver has been configured.
