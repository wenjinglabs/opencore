# Original Rust voxel preview 0.14.0

Same original Rust game, world/storage/renderer behavior and typed mesh
optimization as 0.13. New **explicit sustained foreground measurement**:
choose 30/60/120 seconds, Start or Stop, inspect valid/invalid result,
manually export bounded local JSON. Optional thermal/PSS sample worker
off by default, at most one read in flight and 10 s request period.
No automated quality/callback target changes, no network permission,
endpoint, background upload or server deployment. A selected document
provider may independently sync the manually exported file.

The session reuses every-fourth existing successful foreground callback
sample and measured wall/thread CPU/adjacent start interval, not
presentation FPS. Histogram fixed 7,104 logical bytes and optional
resource buffer 336 bytes, percentile lower/upper brackets, exact
extrema and count; explicit tail gap/completion evidence lateness.
Interrupted/invalid runs have null timing/resource values. Scope includes
storage, renderer, actual surface, request pacing; focus/pause/slot/
context/resize/renderer/pacing changes or native failure invalidate.
Latest immutable terminal only in process, one SAF export writer.
Sparse maximum observed PSS/thermal is not true peak or all-session
thermal history. [Usage and tests](android/SUSTAINED-FEEDBACK.md).

2,632,943 model assertions, 7,022 production lifecycle/gate checks
including 1,000 terminal-vs-interruption races, 27 actual production
GL-route checks with Android/native boundary stubs, valid/invalid
actual Java JSON. Independent 436,162 histogram oracle/101 resource
race + 1,000 gate interleavings; all previous 12 Java groups and 36
Rust + JDK JNI/EGL/save gates passed. Synthetic JDK paired loop
additional median 4.583 ns/callback (24 matched groups; not Android
power/latency); bounded 7,104 B bins, no hot per-frame allocations.
Separate [offline aggregate](triage/README.md), no raw feedback/IDs,
suppression of small groups, exact report bracket order statistics
(not raw frames), 13 test groups and independent 90 synthetic actual
encoder exports passed. No actual device telemetry received.

Private signed APK **750,183 B**, SHA-256
`253e3bee82be3be5c21f79ed614f8cb727579fb6615b133050331561c56a2717`.
Native **623,008 B**, SHA
`efb81c853173fc5b949f8d5f06e0bb2a26befb2af1aee155ca6090245ea501e1`.
Same v3 signer `d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6`,
versionCode14/0.14.0, API29+/target35, 22 JNI exact, 4×16KiB
ELF LOAD and native ZIP alignment, zero permissions and only launcher
exported. Native code functionality unchanged vs 0.13; path
canonicalization changed binary bytes. Exact source
`429cd1d73f1024b7a3f411f1857c604d9623631d`,
tree `9dcc33d7b01151984e2167acda172434adac7d75`.

Private Core ZIP 845,947 B SHA
`83135f44c8c024e80cdfed2f83ed90600f7ddeb66f3ad9e9cae86ae4b4266676`,
150 entries / 142 exact source blobs. **Actual two fresh independent
extracted-source native ARM64 preview rebuilds match the exact shipped
native library SHA efb81c85…501e1**, verified with pinned Rust/NDK and
canonical paths. Separate previous verified typed-control C API library
retained unchanged (not a second game engine).
[Rebuild procedure and scope](release-audit/REPRODUCIBLE-NATIVE.md).
Not a claim of cross-toolchain bit identity or signed APK reproducibility.
Independent signed APK/Core archive reviews passed. No physical phone
installation/FPS, no full Minecraft compatibility or Java mod execution.

Platform semantics references:
[Android GLSurfaceView.Renderer](https://developer.android.com/reference/android/opengl/GLSurfaceView.Renderer),
[Debug](https://developer.android.com/reference/android/os/Debug) and
[PowerManager thermal status](https://developer.android.com/reference/android/os/PowerManager#getCurrentThermalStatus()).
They describe rendering callbacks, process memory and current system
thermal status, not displayed-frame FPS, full GPU memory or continuous
thermal history.
