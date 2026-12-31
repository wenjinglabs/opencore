# Synthetic-only subprocess integration QA

```sh
cd mc-headless/qa
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest -v test_fake_runner
```

Tests create a temporary executable that imitates only the needed server
console markers and a tiny text file called a fake JAR. The executable never
calls Java, opens a network socket, loads Minecraft, downloads anything,
or touches official assets. Calls that exercise the explicit acknowledgement
flag use a temporary **synthetic** work directory solely to check the runner's
gating behavior. No official Minecraft EULA is accepted. Imported test-pin
results are explicitly labelled `synthetic_protocol_fixture`; the normal
production CLI rejects this fake artifact before writing files.

The positive test verifies an exact first edit/save/sprint/stop and a second
boot's read-only persistence assertion, synthetic tick parse, scoped
loopback/online settings, absence of ambient JVM flags, and zero exit.
Twenty adverse behaviors cover startup timeout/nonzero, wrong version
marker, missing/echoed edit and other stage messages, zero/NaN/negative/missing
sprint metrics, missing/echoed save, restart persistence failure, missing/echoed
or hung stop, nonzero shutdown and false-ready markers. Additional preflight
checks reject omitted consent, mismatched SHA-1, Java17, nonempty directory,
and fake pin in the production CLI. The fixture's own process must be gone
after failures.

`final2.log` is the successful final run (5 unittest groups and all subcases,
21.369 seconds). Earlier development runs used stale fixture injection
assumptions while the actual runner added the env allowlist and version
gate; do not treat their interim failures as results from the final source.

This tests protocol/control flow only. It does not establish the exact log
messages or compatibility of the real pinned 1.21.8 server, actual game
ticks/TPS/MSPT, frame rendering, phone performance, or an official license
acceptance. Real execution requires the operator's explicit EULA authorization
and verification of the authorized artifact.
