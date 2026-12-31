# Restored optional cold-owner Android diagnostic — source-only candidate

Reconstructed after Dot cloud reset from committed 0.24 and
original-cold-owner-phone-ab. This is NOT production or an APK. The
previous uncommitted UI source was lost; only tests of this reconstruction
apply. The optional dedicated JNI remains frozen A/F source, never part
of ordinary game/owner paths. Library packaging/signing, Android
lifecycle/thermal and physical performance remain separate approval gates.

## Explicit local test

- Fresh process must never have attempted the original, typed/finite
  game or separate typed viewer. Older Rust CPU state persists when an
  Activity returns: never guess it was released, reset or force-stop
  an app. Sticky entrance marker set before old native/renderer
  initialization (even denied or failed entrance). Existing shared
  streaming/plan/editable modes must have actually released; active
  OR parked entry denies this diagnostic.
- New non-exported ColdOwnerBenchmarkActivity uses exact COLD_OWNER
  pending/active mode, existing WorldSlotGate launch reservation,
  exact claim and rollback. No user world/renderer/save/document.
  Quick (5 paths/20 pairs) or Full (13 paths/156 pairs) is an explicit
  action only. Dedicated lazy single worker, two pinned wrappers,
  fixed profile, no arbitrary input. Native ABI unchanged.
- Already claimed synchronous native work may continue during Pause,
  Cancel or return; a report is invalid then. Exact unclaimed job
  cancels via CAS. A worker that already claimed authority before loss
  may still enter JNI even if cancellation occurs just before its call;
  its result is invalid. Claimed shared exclusion stays across detach until
  actual worker return, not callback absence, timeout or Activity
  destruction. A fatal Error may terminate Android or leave a claimed
  owner conservatively blocked: no automatic recovery or replacement.
  No timer, service, mid-native interruption, auto-run or retry.
- Only complete current foreground report passing local strict
  envelope/reference matrix is announced. Explicit preview and
  separately explicit copy only. System clipboard may sync. No
  network, upload, telemetry relabel, file path, device identifiers,
  arbitrary code or provider export. Raw envelope <=66 KiB.
  Exact target aarch64/android for actual panel; host checker test
  only. Reference semantic hashes, per-route order/count/paired work,
  metadata bounds, positive timings, serial wall bound and thermal
  observation are checked. Independent Python reference verifier
  remains the analysis tool, not device attestation.

## Process exclusion (restored review correction)

A Launcher Activity boolean is not proof that process work returned.
ColdOwnerIsolation serializes cold offer/claim against an exact bounded
process work permit map. Application worker reserves permit before
enqueue, claims exactly once before task, releases only on actual task
return. Executor rejection cancels only still-unclaimed permit; stale
queued callback cannot execute. Unexpected task throw remains blocked
rather than fabricating native/file completion. Works across Activity
recreation or lost UI delivery. Cold pending/active gate prevents
application work reservation. Actual VoxelApplication busy flags and
independent viewer/plan worker are checked before offer, claim,
explicit start, worker invocation and accepting result.

All VoxelApplication native user workers guarded: inspectTypedSectionDocument,
inspectNativeModDocument, exportNativeModSample, readSlotList, createTypedWorld.
Manual world/diagnostic/provider tasks (readCommittedWorld,
inspectWorldDocument, exportWorldDocument, requestLatest, clearLatest,
preparePerformance, sustained provider export and generic exit/performance
export) share the same exact queue permit. BenchmarkPlanDocuments.read
also guarded. Delayed file-picker branches explicitly refuse while cold
entry held; underlying actual queue permit independently refuses.
Old slot open/mutation and typed viewer still verify shared gate.

Mandatory existing lifecycle exit-marker recovery/begin/end I/O unchanged
(no game native work), and game-only sparse sustained-resource worker
requires actual old Activity whose sticky marker precludes cold testing.
No claim of idle whole process, OS, CPU affinity, clocks, absence of
automatic marker I/O or controlled other system workload. Existing
marker I/O can perturb observed wall time through storage/scheduling;
report is not proof of controlled device-wide load. CPU and wall
measure original warm-process cold owner strategy, not app cold launch,
Minecraft, FPS, GPU, PSS, physical presentation, temperature or power.
Thermal changes/unavailability remain limitations.

## Reproduction

prepare.py pins the reviewed source manifest and all 74 exact .24 Java
files and manifest, rejects unreviewed extra source or nested output,
generates diffs and scratch Android
only. Seven Java adds, seven replacements, one internal manifest Activity,
version24 unchanged. verify_wiring.py checks all other source unchanged,
manifest, old-owner hooks, real worker admission, late results, exact
reference hashes. Runner tests synthetic Java process admission races,
SDK/DEX source compile, freshly rebuilt committed host JNI explicit
runs and independent existing local reference verifier. No actual phone
or ADB; no claim of physical ARM performance.
