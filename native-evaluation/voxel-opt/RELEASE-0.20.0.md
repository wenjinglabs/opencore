# 0.20.0 local manual coded feedback

Source: [e4fcab2a](https://github.com/wenjinglabs/opencore/commit/e4fcab2a7a69c51903c583e5c64a713599611975), tree 5ea891fe788721c2f65b0ca200aa0a11cea42cb6. Candidate branch only.

| Artifact | Bytes | SHA-256 |
|---|---:|---|
| OpenCoreVoxelPreview-0.20.0-arm64.apk | 1200743 | b941da81abbf2a923bc4cfc5ca1b6ac66a19d691d393272032eb706c0befd8b7 |
| OpenCoreNativeCore-0.20.0-arm64.zip | 1208202 | 1623c513da85d51e8b0465f7789a701df777a61df8a8fe710660c3f5049e754e |
| Shipped single JNI preview .so | 976784 | fdf8e4ea24e53686f26aa1eccbb7289096c1f0f36a3e1e0806c58ba60c98d81a |

Version code20, name0.20.0, ARM64 API29+, target35, same test signer,
16 KiB LOAD and ZIP alignment, zero permissions. Six activities, only
LauncherActivity exported. Same exact 52 JNI library exports and native
bytes as 0.19. Core ZIP includes 198 exact native source files (206 regular
entries) and unchanged reusable typed C ABI; independent package/Core
audit and two separated extracted native builds byte-exact to signed APK.
APK +16,384 B vs 0.19 due to local UI/packaging, not process memory.

## New explicit local feedback UI

Inline launcher panel only, no new Activity or manifest permission.
Choose a fixed categorized code, review displayed emitting app version
and coded contents, then explicitly confirm copying one JSON envelope
to the Android clipboard. A retry of the selected event retains the exact
per-event UUID; stale/canceled lifecycle/consent does not create new
output. The user can choose to share outside this app; clipboard handling
by the OS is out of app control. No free text, stack trace, device,
account, contact, location, world position, path or persistent
installation ID; no network request, automatic collection, background
upload, remote code loading or deployed endpoint. The optional previous
unclean-run marker requires an explicit user read of the existing local
diagnostic record; expired/malformed records may be cleared by existing
policy. It emits the current app version and a nonfatal diagnostics
evidence category, never inferring which Activity caused it or a Java
crash from a generic previous run. It is not a crash denominator.

Existing 0.19 explicit editable original generated world, exact durable
save/readback/dirty gate, prior finite/typed/readonly scenes and local
read-only deterministic benchmark remain unchanged. The 0.20 manual UI
does not upload reports; any future server deployment, explicit submit
and access control are separate. Old read-only offline triage supports
the exact new version separately. No APK executable hot update;
versioned data-only local JSON benchmark plans are separate.

## Verification

- Full prior 36 +31 Rust host checks and old actual JNI/EGL including
  read-only 14,696 and editable 1,830 +281 second JVM +88 independent,
  same-JVM old world isolation and finite/typed/save/reopen regression.
- All prior production Java gates, editable 14+66 plus actual route
  transport135/report parser74, benchmark79+37, read-only143+103,
  slots/typed/finite sustained diagnostics. 
- Production feedback gate652, 48 prior released synthetic reports,
  192 hostile mutations, 9 candidate local0.20 shapes verified to be
  refused by the pre-release Worker (actual local encoder never sends).
  Canonical encoder281 and independent randomized lifecycle model
  120,000 traces/1,906,267 assertions; separately checked prior unclean
  evidence only nonfatal. Local offline parser34 groups.
- Same exact ARM64 native bytes and previous typed ABI; no actual
  Android device install, battery, FPS or presentation result.

Original Rust voxel-engine test preview only. Not Minecraft Java, arbitrary
modpack compatibility, survival or complete 3D streaming production.
