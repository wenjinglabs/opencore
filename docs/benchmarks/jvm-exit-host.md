# JVM exit-worker ownership host regression

This is a deterministic Linux x86_64/glibc regression test of the actual
`native/jvm_launcher.c` source. It does not launch a game, instantiate HotSpot,
use Android, or measure performance. The fake VM models the documented JNI
non-daemon attachment / `DestroyJavaVM` wait contract. The harness explicitly
arranges fake owner publication and final owner return; it does not claim those
arrangements reproduce an actual JNI_CreateJavaVM/Android process. Actual
native launch admission/refusal, pending setup cleanup, exit-worker scheduling,
worker generation checks, retirement, and force-exit functions are the literal
production C. No new production JNI API, library, or default build flag is used.

Use an installed official Android NDK r27 (27.0.12077973), Python 3.11+,
Linux x86_64 host development headers and GNU ld. No game/runtime/asset
fetch or account is required. The test uses only the installed NDK JNI header,
not a desktop JNI header or an Android sysroot mixed into the host compiler.
Run from the repository root with a **new** output directory:

```sh
python3 -B scripts/check_jvm_exit_host.py --ndk "$ANDROID_NDK_HOME" --output /tmp/opencore-jvm-exit-check-1
```

Seven separate child processes exercise actual setup-reset/duplicate admission/
generation exhaustion; a scheduled worker after owner retirement; an older
worker while a new generation has scheduled a worker for the same fake VM
pointer; attaching and retiring across a spurious wake; attach failure; force
while attaching; and force while attached, including duplicate requests in all
three worker phases. Deterministic condition-variable acknowledgments, child
alarm/deadline, exact authored event sequences and expected process exit statuses
are required. Positive fake attach models the non-daemon VM wait; a guaranteed
terminal exit ends that child. Stale paths must return alive without calling
AttachCurrentThread. A wrong child status, wrong event order, extra diagnostic,
or timeout fails the gate. No baseline with a real dangling JVM pointer is run.

Output retains command records, source hashes and raw fixture stdout/stderr
locally. A failure is not retried or normalized automatically; use a new output
directory for a new reviewed attempt. Success means only the authored fake-host
regression passed. Actual JDK/Android launch lifetime and device compatibility
require separate real-JVM and ARM/device tests. Do not publish raw local paths,
compiled outputs or private artifacts as part of this source-only fixture.
