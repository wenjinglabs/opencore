# Launcher Preview independent QA

The preview shell is not a playable Minecraft engine. These checks run only on the Dot Linux cloud, using invented feedback/crash and historical renderer benchmark fixtures. No real user, phone, credentials, external endpoint, or network submission is involved. Do not include generated `out/` in source distributions.

## Reproduce the host checks

From the same workspace that contains `launcher-preview` and the OpenCore checkout with the renderer-bench fixtures:

```sh
Q=launcher-preview/qa
D=launcher-preview/android/src/io/opencore/launcher/preview
FIX=launcher-core/native-evaluation/renderer-bench/verification
mkdir -p "$Q/out/classes"
java -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 -d "$Q/out/classes" \
  "$Q"/host-src/org/json/*.java "$Q"/host-src/android/content/Context.java \
  "$Q"/host-src/io/opencore/launcher/preview/*.java \
  "$D/DiagnosticStore.java" "$D/LocalBenchmarkContract.java" "$D/PreviewTransport.java"
java -cp "$Q/out/classes" io.opencore.launcher.preview.StoreQA "$FIX" "$Q/out/interop"
java -cp "$Q/out/classes" io.opencore.launcher.preview.TransportQA
node "$Q/worker_local.mjs" launcher-preview/server "$FIX" "$Q/out/interop"
```

- StoreQA calls the actual file-backed store and exact LocalBenchmarkContract with temporary directories, real file atomic moves/reopen, valid/invalid four-mode results, no outer device metadata, restart-preserved export body, per-event UUID identity, duplicate/conflict, 7-day/32-item/512 KiB retention, clean foreground versus unclean/fatal marker recovery, malformed payloads, and marker/journal replay.
- TransportQA installs a fake JVM URL handler. HTTPS validation and every failure/ACK path are deterministic; no socket can be opened by the mock. Tests do not exercise certificate validation against a real TLS server or Android network permissions. The test-only Context and strict object model provide a narrow host fixture adapter, not Android's real JSON parser or Activity lifecycle.
- Worker QA directly calls the **actual** fetch handler with Node Request/Response and a local SQLite D1 API adapter applying the actual SQL migration. It tests disabled-default, exact POST route/no public read, content-type/UTF-8/JSON limits, full payload validation, privacy rules, correct acceptance/duplicate ACK, conflict non-overwrite, concurrent retries, 512-row cap, 14-day retention. Optional interop input is the actual synthetic Java-generated outbox JSON, not copied expected payloads. This is not a deployed Cloudflare Worker, D1 service, platform concurrency load test, or production endpoint authentication.
- Source review: blank endpoint default, settings save local only, exact record preview, explicit per-send confirmation with destination captured, only one network submit call, no automatic sending/retry, transmission failure retains records and confirmed ACK removes, SAF export. This does not instrument Android screen interaction or actual system file picker.

## Audit the final APK

```sh
python3 launcher-preview/qa/apk_audit.py launcher-preview/build/OpenCoreLauncherPreview-0.1.0-arm64.apk \
  --build-tools renderer-tools/sdk/build-tools --package io.opencore.launcher.preview \
  --min-api 29 --target-api 35 \
  --diagnostic io.opencore.rendererbench.MainActivity \
  --jni Java_io_opencore_rendererbench_MainActivity_nativeRun --internet
```

Check actual signed binary, launch entry + non-exported diagnostics, INTERNET as sole permission, backup/cleartext disabled, DEX, ARM64 ELF and ZIP 16KiB alignment, expected native JNI export and system dependencies, signature, and allowed textual-only license assets. The v2 signature is checked by requesting the SDK24–27 verification algorithm; actual minimum SDK remains 29.

Real phone gates remain manual: install ARM64 API29+, open main and diagnostic screens, quick/full offline fixture runs, interrupted validity, system document save/export, cold reopen and crash/force-stop observations, consent UI and explicitly authorized isolated endpoint testing (only if separately deployed), rotation, and thermal observation. Renderer probes do not establish gameplay FPS, sustained phone memory/power or support for modpacks.
