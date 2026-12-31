# Original Rust voxel launcher preview 0.7.0

Same launcher, manual backup and feedback as 0.6.0. The actual production
original Rust physics hot path now uses the independently reviewed
[contact-only bisection memo](../physics-hotpath/README.md). Initial
collision test, floating point arithmetic, eight bisection steps, world
wall checks, free movement, jumping, input, raycast, save format and visual
output are preserved. Memoization applies only within one collided-axis solve
using exact integer occupancy intervals; no cross-frame cache or state.

Two final paired host runs show contact-heavy wall+jump CPU −37.71/−37.64%,
mixed movement −33.77/−38.59%, no robust regression on no-contact controls.
100-step CPU-window P95 improves in those contact routes; these are not
frame-time results. Absolute gain is about 0.4 microseconds per controller
step in this tiny original world. No claim about whole-game FPS, actual
mobile performance or MC gameplay/mod compatibility.

Verified private APK `OpenCoreVoxelPreview-0.7.0-arm64.apk`, 434,791 B,
SHA-256 `e1589750a08ddea8df8450ee7c88b21d54b788b850d26d40925f4734b02b0d82`.
Native library SHA-256
`e8c7c62e0b1907142c0dafc9f59f33c6751bfd9104c236abc66b367f180d9931`.
Same package and v3 signer
`d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6`,
versionCode7, API29+/target35, only launcher exported, no permissions,
16 KiB ZIP/ELF four aligned PT_LOAD segments, ARM64 seven JNI exports.
Both independent reviewer and root audit passed.

Root reproduced 700,000 directed independent collision probes, 350,000
simulation steps bit-exact and 19,462 saved-state comparisons; 14 integrated
native unit tests, all prior input/stats/exit/timing/pacing/backup Java
contracts, actual Android cross-link and signer checks. Physical Android
launch, sustained FPS, and real device power not yet tested.
