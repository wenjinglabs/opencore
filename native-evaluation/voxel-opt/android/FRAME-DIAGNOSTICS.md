# Local frame diagnostics and manual performance/feedback report

The live HUD shows callback-work wall time, sampled GL-thread CPU time and adjacent GL callback start interval, each as nearest-rank P50/P95/P99 milliseconds. This is not GPU time, display/presentation FPS, frame-pacing certification, power, PSS, or measured improvement over a different engine.

## Measurement and overhead

- The real GLSurfaceView callback uses the existing monotonic frame-start clock. Every fourth contiguous eligible successful callback is sampled; CPU clock reads and callback-work end wall clock reads only run on those callbacks. The interval is the actual time since the preceding callback start, including unsampled calls. It is not the duration of four callbacks and is never derived from the clamped physics dt.
- Work wall/CPU capture covers the input/nativeFrame work section with observer overhead, ending before diagnostic snapshots or stats/UI publication. Callback start interval may include prior diagnostics, EGL swap outside the callback, scheduling and pacing. It cannot identify GPU completion/presentation.
- One GL-thread-owned ring per current window holds 128 triples of primitive long values (+128 scratch longs, nominal 4096 bytes of array elements total; not object/heap/PSS accounting). No new per-callback heap allocation introduced. Quantile sort and immutable UI snapshots are limited to at most one per second across renderer recreation. Unsupported/anomalous CPU timer values don't fabricate a zero reading; the CPU count can differ from wall/interval. At fewer than eight measurements for a metric, quantiles remain null; low sample tails are unstable even above this threshold.
- Foreground focus/pause boundaries, EGL context/resize, storage read/write and renderer-path switches invalidate the window. No sample after a failed native frame. Thus intervals do not mix inactive periods or different paths. A slow frame inside a valid window is not clipped. Users should collect separate controlled reports at identical world, camera route, render settings, resolution and thermal state; different windows are not an A/B causal proof.

## Manual report

Tap **性能报告** while the current scene is active to capture the latest immutable current-window snapshot (or explicitly no timing data). The button opens a local preview with optional feedback (max 1000 UTF-16 characters; no secret/account/contact details). Device manufacturer/model/API and categorical thermal status at export can be omitted by unchecking their option. They are not measured battery/temperature readings or unique identifiers. An independent opt-out checkbox controls a one-time diagnostic-worker read of process PSS (KiB), approximate Java heap in-use bytes, and native allocator allocated bytes at manual export. Those are different overlapping measures: do not sum them or treat as peak, GPU memory, or logical mesh storage. Unsupported results are null. There is no per-frame memory query. The report distinguishes original baseline vs experimental packed path the actual EGL surface dimensions, and the manually selected callback request target/mode of the sampled window.

Choose **保存 JSON** and an Android document provider. The app does not add network permission, transmission or persistent feedback storage; the document provider selected by the user may itself sync the exported file. Free text is a separate optional feedback object. Export is bounded to 16 KiB; a missing snapshot is JSON null, and quantiles below the sample threshold are JSON null. Existing world and exit diagnostics are unchanged; no signer change.

## Verification

- FrameTiming.java: bounded in-memory sampling/quantile helper. Actual host test: tests/frame_timing_contract.py (690 checks, including consecutive actual interval vs strided interval, ring eviction, quantiles, partial CPU timer availability, reset, invalid data, display labels).
- MainActivity.java: actual GL timing calls, epoch-gated publication, local report UI.
- VoxelApplication.java: user-triggered bounded document export only.
- Existing input_contract.py, stats_contract.py and exit_contract.py pass. SDK35 Java compile and host tests do not establish true-device timing overhead, presentation behavior or Android lifecycle/document-provider execution; those require physical testing.

The schema-version-1 timing_window gained additive callback_request_target_hz (0=continuous) and callback_pacing_mode fields in 0.5; existing metric keys/meanings are unchanged. Consumers should accept these optional fields or explicitly version their strict field sets.
