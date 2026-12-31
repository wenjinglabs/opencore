# OpenCore Renderer Bench Android UI

Independent test APK: package `io.opencore.rendererbench`, version code 1, v0.1.0, API 29+, target 35; coexists with earlier Adaptive Bench package. Offline, no permissions or bundled game assets, no automatic reporting. Native benchmarks are CPU-only mesh mechanisms; app label "Renderer Bench" does not imply a running GPU renderer.

1. Choose Padding (boundary filling A/B) or Sides (visible side callbacks A/B/C), then Quick or Full.
2. Keep the app foreground; any pause marks the run interrupted. Native bounded work completes independently; no unsafe cancellation and no guessed progress percentage.
3. Read the result only if native schema, pinned inputs/oracle/digests, timings/counts/order, and foreground gates pass. Thermal status is Android's categorical status, not temperature or power. Other phone load, clocks, governor and thermal differences may affect results.
4. Save full JSON using Android's document chooser. For short results the app can also copy or share text; this is triggered only by an explicit tap. Invalid diagnostics remain exportable and never display a performance result. No application network communication occurs.
5. Change suite and run again separately; the latest report replaces the in-memory display, so export each report before the next test.

JNI signature: `Java_io_opencore_rendererbench_MainActivity_nativeRun(JNIEnv*, jclass, jint suite, jint profile)` (suite 0=padding, 1=sides; profile 0=quick, 1=full); dynamic library `librendererbench.so`.

Quick Padding: 12 scenes × 6 pairs × 192 fills; Full 12 pairs × 1024 fills. Quick Sides: 7 scenes × 6 triplets × 32,000 queries per arm (16 cycles, same historical legacy fixture; not the 32-cycle quick ZIP profile). Full Sides: 24 triplets × 512,000 queries per arm. Actual timing values are returned by native CPU timers; the UI reports normalized medians only after exact-output gate.

Outer report schema v1:
`app_version`, `report_valid`, `interrupted_foreground`, `suite`, `profile`, `device` (manufacturer/model/ABI/Android release/API), `thermal_status_start`, `thermal_status_end`, `benchmark` (original structured native suite report), plus `elapsed_wall_ms` only for valid reports. No user identity, serial number or persistent device identifiers.
