# Independent security / privacy review

Scope: sideload-only, isolated adaptive mechanism benchmark; no live server,
key custodianship, or signed update provision is authorized by this review.

## Release gate
- Network defaults empty/off. User initiates checks/downloads/pushes and sees
  destination; no implicit boot-time network, report, device probe, hidden job,
  broad storage access, metrics beyond manifest or explicit export fields.
- App update can only be a monolithic APK for the installed application package,
  with strictly larger versionCode, bounded bytes and complete SHA-256 match,
  current installed signer(s) exactly equal to verified archive signer(s).
  Android performs its own signing/install check. No file/dex/so execution.
  APK private staging is deleted on failure; use explicit system installer and
  user confirmation; verify success only on the next observed installed version.
- No silent HTTP downgrade, redirect, credential forwarding to a new authority,
  custom trust-all TLS, or persisted plaintext bearer in an export. Reject URL
  userinfo and fragment. Report token sent only to report origin on explicit send.
  Manifest APK URL restricted to chosen update origin; no remote path traversal.
- Hot update is a strictly bounded declarative schema only: unknown version,
  unsupported enum, floating/text-coerced count, overflow, unknown executable
  payload, or workload bound violation must fail closed. Config is a run snapshot;
  malformed check/update must not discard trusted last config; offline built-in
  defaults + explicit reset. Never suggest downloaded bytecode/plugin/reflection
  execution. Persist only validated data; no remote endpoint control.
- Report data is synthetic test diagnostics; even model/API/thermal can identify
  a device in context; user must be warned exact fields and choose destination.
  Send only valid in-foreground finished report; no raw app logs, serial ID, IP
  as report field, account/secret data. Backend sees ordinary transport IP;
  no logs with request payload/header. Don't claim anonymity.
- TLS transport and body caps. Outbox private, bounded, atomically persisted
  and bound to original fully canonical endpoint; separate user action to retry.
  Same payload ID and same bytes on retry, ACK must match ID/version and valid
  status. Error retains item; deletion requires ACK or user action. Backend
  duplicate ID same bytes must be idempotent, conflicting body fail rather than
  overwrite. No background upload or deployment.
- APK signing identity continuity is required for update across cloud resets.
  A freshly generated test key cannot update a previous same-package install
  with a different key. Do not save/sign/export keys without approved custody.
  Own release key/private key and pass must be securely provisioned; do not
  log them. Test packaging is not evidence of durable key retention.
- If offering Play distribution in the future, split sideload/Play builds.
  Play-distributed app cannot self-update through APK download; use Play's
  update mechanism instead. Remote executable hot updates are prohibited.
  Android official sources:
  https://support.google.com/googleplay/android-developer/answer/16559646?rd=2
  https://developer.android.com/privacy-and-security/risks/dynamic-code-loading
  https://developer.android.com/reference/android/content/pm/PackageInstaller.SessionParams
  https://developer.android.com/reference/android/content/pm/SigningInfo

## Early code observations (14:58 snapshot)
The native range checks permit only config mask 1..511 and integer operation
multiplier 1..4, finite quick/full count. All choices remain existing
compiled-in fixtures. Initially JNI called the one-argument legacy run symbol
with three register arguments instead of the new configured symbol; escalating
this to root and UI agent immediately to fix and test actual JNI path.
Payload settings snapshot + result schema verification in UI are correct design;
confirm completedMask and exact parameter binding to selected run in final code.

Potential interactions to recheck:
- Manual export may include invalid report for debugging, but network send
  must reject invalid and interrupted flags (not just Java UI enabled state).
- Automatic report option, if included by user request, must default off;
  explicit consent to named destination and listed fields, reset on endpoint
  change; never silently retry/forward outbox after changing endpoint.
- If manifest URL changes, invalidate old available Plan/staged install UI.
  Its config version should be scoped to origin or offer a reset to recover
  from maliciously large version. Persist accepted config atomically.

## Independent tests and final review notes
1. PolicyOracle.java exercised URL/origin restrictions, digest grammar,
   positive bounded integer grammar, config rollback/equality and exact
   archive version gates. First 61 pure Java host assertions passed.
2. server/test_receiver.py (8 tests) and independent server_edge.py
   (23 additional synthetic loopback assertions) passed. Duplicate
   Authorization/Content-Length/Idempotency-Key headers, encodings, invalid
   UTF-8, nested duplicate JSON, nonwhitelisted fields, booleans/floats/wide
   integer times, and ID/body conflicts rejected; conflicting request kept
   original bytes. No phone report or actual server credentials used.
3. MainActivity.java in this review directory is a separate host JNI
   transport harness. Compile the real Rust lib.rs static library, real C
   JNI source against NDK JNI header, and load into host JVM. Confirmed
   configured quick mask64/mult2 emitted exactly one selected case,
   operation count 24, and Java rejected seven invalid profile/mask/weight
   combinations, including Integer.MAX_VALUE. This is real JNI transport
   testing on x86 host, not Android execution.
4. Source review: App UI initially defaults empty network URLs, auto upload
   false; explicitly lists report fields and ordinary server IP visibility;
   token/password UI disables autofill/state save; endpoint changes remove
   old token and clear auto consent. New auto upload requires checked consent
   at save (and valid noninterrupted foreground report); manual retry never
   forwards another endpoint's queue and explicit clearing requires dialogue.
   Auto upload and manual transmission use only the explicitly set URL.
   No boot/scheduled receiver or persistent device UUID. UUIDv4 identifies
   a queued upload, not a device; ACK + outbox supports idempotent retry, not
   dedup of a new submission after a prior successful deletion.
5. Report storage: no-backup app-private queue bounded 16 and 128 KiB per
   envelope; encrypted bearer stored using Android Keystore AES-GCM with
   endpoint as associated data, plaintext not printed or serialized in the
   report. Server has no access log, no GET report API, constant-time bearer
   comparison, private 0700 directory and 0600 files, bounded 1000 reports,
   capped active worker slots, bounded body read. The local loopback sample
   is not a securely deployed real HTTPS service; operator must do separate
   TLS/proxy, retention, access logging and credential provisioning.
6. Cold update uses app-private digest-addressed cache, <=32 MiB APK,
   SHA-256, checked package archive current signer set equal to installed
   signer set, strictly higher actual and advertised version, and second
   pre-install validation. UpdateFileProvider is non-exported, accepts only
   exact verified digest URI and read mode; no broad storage permission.
   Added system-only ACTION_INSTALL_PACKAGE resolution and explicit
   component: no third-party intent handler receives a grant. Installation
   still depends on Android's real verifier, OEM policy, install permission,
   and user's system confirmation. APK is never dynamically loaded.
7. Hot config reset (explicit user local action only) resolves global high
   config-version lockout; existing new mask/mult limits never cause arbitrary
   executable path. Update policy rejects query/userinfo/fragments, redirects,
   cross-origin APKs. Client checks bounded UTF-8 strict object, numeric types
   and duplicate keys. Existing settings survive failed updates. APK cache
   removes corrupt candidate before trying clean download and reclaims old
   verified artifact following publication. Canonical staging-directory
   containment and digest filename rather than lexical canonical path equality
   avoids a false rejection on Android /data/user/0 symlinked layouts.
8. Device verification still needed: APK signature extraction/installer
   resolution on target ARM64 phone and API 26, real Android Keystore save/reload,
   actual authenticated staging/upload over independently configured HTTPS,
   outbox after process death, cache pressure/foreground loss. Network
   per-read/connect and elapsed/body budgets are not a guaranteed deadline for
   OS DNS/TLS headers or blocked request-body writing. Backend validates
   shape and binding, not authenticity of real device timing. Do not claim
   server deployment, cold update in the wild, permanent signing identity,
   a production-grade telemetry system, or whole-game optimization.

## Frozen APK and Cloudflare Worker addendum
Final update-capable APK audited independently, SHA-256
3fc0e7867133537b4a5395501ec2e6fa36fdca5d90348f0eaf2c44b176f0d824.
APK signatures v2/v3 verified by SDK build tools with one test signer.
Only INTERNET and REQUEST_INSTALL_PACKAGES permissions. Manifest has
allowBackup=false, cleartext=false, non-exported file provider, launcher
activity, no background component. 16 KiB zipalign verification succeeded.
Packaged binary contains only arm64-v8a ELF64 shared library; four PT_LOAD
segments aligned 0x4000, nonexec GNU_STACK, libdl/log/m/c dependencies.
Only public JNI global function; DEX invokes nativeRun(III), packaged JNI
disassembly passes profile/mask/weight in w0/w1/w2, and configured static
archive carries the new ABI symbol. Relevant source and configured archive
timestamps predate signed artifact. APK archive contains no signing key,
fixtures/reports, or third-party downloadable executable. Query restriction
included in final Java oracle rerun (62 checks).

Cloudflare backend (server/cloudflare) is a deployment template only; no
Cloudflare account, resource, external HTTPS endpoint, R2 object, or real data
were accessed. The worker's public manifest returns schema 1, version 1,
mask511, multiplier1, latest APK versionCode2 by default, no download. D1
migration uses a report ID primary key and singleton config row. Prepared
SQL conditionally inserts if total rows <500, uses insert metadata to decide
201, and checks exact canonical SHA digest for 200 duplicate vs409 conflict.
Separate REPORT/ADMIN bearer values must both be valid and different; fixed
32-byte SHA digests compared without early matching-character exits. No code
logs incoming headers, report, token or network IP. Every report read/admin
config mutation is admin-only; report token cannot read/change configuration.
Server does not prove measurements are from a handset. Input exact schemas,
128 KiB report/2 KiB config, 8-second body read budget, strict UTF-8, depth and
token cap, no compressed body, duplicate property rejection including escape
equivalent keys; after review it rejects decimals, exponent syntax and unsafe
integer lexemes before JS numeric coercion. All accepted report integers
must be safe JS integers, which is a stricter ceiling than Java Long.
Config updates are atomic version-increasing and only 9-bit case mask and
1..4 multiplier; never permit changing destination, authority, or code.
Optional R2 is disabled absent explicit env enablement and private binding:
construct the one allowed APK key/path from numeric version and lowercase
digest only; exact same-origin public APK URL when intentionally enabled.
No bucket listing/write route, no release key/persistence. It does not make
that enabled APK confidential. Client independently verifies complete digest,
archive signer-set and package/version and asks the Android system installer.
Reports clear after roughly 30 days via daily UTC cron; cap500 applies to
live records only, not cloud invocation cost or D1 backups. Shared report
token can be abused to exhaust cap and request quotas; README requires edge
rate limiting/usage checks and rotation, no multi-tenant production service.

Independently reran Node24 Worker tests against actual SQLite migration
(using available Node24): all 5 suites passed. Additional Worker-edge
harness 25 assertions against Node/SQLite passed, including parallel 10
synthetic submissions -> exactly one 201/nine 200 and one DB row, stored data
contains neither bearer, role separation, canonical conflict preserving bytes,
strict fraction/exponent/unsafe/escaped duplicate rejection, absent admin
credential fail-closed, default manifest exact, HTTPS-only, invalid config
bounds, enabled same-origin APK path and oversized/wrong-hash path rejection.
No external service tested. Reviewed official Wrangler D1 migration and Cron
UTC docs; local emulator must be HTTPS because Worker rejects HTTP
(official --local-protocol https flag; do not weaken Android TLS).
