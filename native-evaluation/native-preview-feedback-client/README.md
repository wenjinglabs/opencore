# Manual local feedback / prior error event draft

This is a separate source-only client encoder for the existing disabled
Native Preview Worker schema. It does not collect exceptions, log
stacks, persist identifiers, use Android, perform network calls or
send any real report. No production APK change. Only existing verified
released versions 0.17.0/0.18.0 accepted; any new version needs separate
exact review.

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

`./run.sh` builds fresh JDK classes, 154 typed draft/retry/concurrency
checks, then pipes 28 synthetic generated envelopes to the exact offline
Worker schema, plus 112 hostile mutations (wrong version, extra field,
invalid UUID, unknown feedback/flipped fatal). No test UUID or event
record retained in the repository. Later integrate a local preview/copy
UI only after lifecycle and privacy review; server deployment/access
controls and explicit actual sending remain separate.
