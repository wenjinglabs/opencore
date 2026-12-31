# Independent original editable lifecycle stress (host-only)

Exercises the exact frozen production-shaped 0.19 editable JNI candidate
combined host DSO; no edits to frozen native or Android UI. This is
independent Java orchestration, not an Android Activity test or proof
that a phone's GLSurfaceView followed the contract. Uses the authored
host Context fixture and actual unshared Mesa GLES3 EGL pbuffer per
worker; no user save path, network, assets or real Minecraft data.

- 48 distinct actual EGL GL worker lifetimes over one dirty CPU lease.
  Every recreate compares exact rendered RGBA pixel digest, logical
  revisions, generation, window, position, selection, durable horizon,
  and operation. Exact old primary bytes prove no hidden save/reload.
  24 successful normal owning releases, 20 actual destroyed contexts
  before trusted loss signal, 4 actual invalid GLES cleanup failures
  latched until verified actual context destroy. Four blocked queue
  timeouts retain active native ownership and disallow parallel takeover,
  close or g=0 disk save; drain then actual owner release. Never treat
  timeout as proof of context destruction.
- 20,000 concurrent authoritative native info reads; stale generation
  edits/select/move/release/retire and wrong-owner disk actions refused.
- Explicit g=0 save only after all renderers retired; stale expected
  horizon refuses. Actual child JVM opens exact saved world, makes real
  unsaved ray edit, intentionally Runtime.halt without save/release.
  Authoritative disk bytes unaffected; next explicit open restores
  original saved pixels and revision. This is process termination on
  host, not electrical power-cut or Android system-kill testing.
- Authored test-only pending file models interrupted publication.
  Actual store blocks save; recovery token refuses active renderer,
  old generation/old operation after reattach/reconcile, or no
  confirmation. Fresh exact confirmed token after actual teardown
  discards volatile session and lease; primary + pending byte-identical,
  future explicit open still refuses. No retry, cleanup or fallback.

Observed: PASS 292,179 assertions, 48 renderer cycles, 20,000 coherent
polls, exact dirty RGBA digest1188172040196057883, whole prior store
unchanged until deliberate save. Actual JDK -Xcheck:jni and Mesa host.
No real Android install, frame rate, battery, PSS or user UI assertion.

Reproduce by first building and testing the reviewed exact combined
host JNI from ../streaming-editable-android/build-host.sh /tmp/host;
the host native library, JNI stub classes and test EGL helper must be
available in that output. Then:
    JAVAC=/path/to/javac ./run.sh /tmp/host
No production/app modifications. All fixtures are isolated mktemp dirs.
