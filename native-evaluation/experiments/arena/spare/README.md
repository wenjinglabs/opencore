# Explicit spare-pressure control (isolated API candidate)

This patch targets only the [historical renderer arena module](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/gfx/arena.rs). It does not change allocation placement, page sizing, host fallback, the live-page byte metric, GPU completion handling, or any game call site. There is **no automatic memory-pressure detection, rollout, or game integration**.

- `spare_bytes()` counts only the optional spare geometry buffer's logical size. It does not include live pages, geometry/sidecar buffers in use elsewhere, the retirement queue or driver-held resources.
- `set_spare_pressure(true)` prevents **both** prewarming and retaining emptied pages, and returns the existing spare once, if present. The caller must route that buffer to its normal retirement path. Do not free early, wait for the device, or confuse a transfer with an immediate physical memory saving. Live geometry and sidecars are not touched.
- `set_spare_pressure(false)` permits normal reuse for eligible arenas; this call does not prewarm or allocate. It does not make host-visible, differently sized, or non-spare pages eligible. Without a call, default behavior is unchanged. The only additional state is a Boolean per arena; no new queues or heap allocation are introduced by the policy itself.

## Evidence

The fixed source and candidate are each compiled as the **entire arena module** with an original mock driver, on x86-64 and as Android AArch64 relocatable objects. The host executable exercises the real allocator, prewarm, take/keep, trim, clear and four-frame `Graveyard` methods. Assertions check resource contents, ownership, byte totals, normal reuse, retention eligibility, repeated toggles, no allocation on recovery, and no changes to live geometry or sidecar markers. Source GPU tests and the complete engine are not run.

One deliberately adverse replay clears and reallocates a 4 MiB initial page on every frame for 32 frames. Pending geometry handles stay in the actual four-frame retirement queue. There are no other driver references in this fixture.

| Synthetic replay | Baseline | Candidate, pressure off | Candidate, pressure on |
| --- | ---: | ---: | ---: |
| Fresh geometry allocation volume | 4 MiB | 4 MiB | 128 MiB |
| Spare bytes after draining retirement | 4 MiB | 4 MiB | 0 |
| Maximum sampled sum: live geometry + spare + retained retirement handles | 4 MiB | 4 MiB | 16 MiB |

The queue is counted by outstanding handle bytes, not cumulative traffic. Even in this simplified replay the lower idle footprint **does not mean lower overall peak memory**. This rules out unconditional spare suppression as a default. Test an eventual policy against matched mobile idle/return and burst workloads with actual frame latency, stalls, retirements, OS pressure and device metrics before integrating. Do not infer driver residency, PSS, frame rate, power, or fleet performance from the counters above.

## Offline reproduction

Inputs from Starling historical commit `97dd36553a67cbd7af3038603464f7725b9efaa0`: original and candidate module, LICENSE, THIRD_PARTY_NOTICES.md. Use the parent package's prepare script or copy the original to fresh `spare.rs` then run `patch --batch --forward --fuzz=0 /path/to/spare.rs < spare.patch`. Verify before compilation: patch SHA-256 `023244b716e44a0a6134d1105d1c40eb5aae3db472ec034d8577d3688fa00f45`, original `347cb49837831c0ff1b62d3fc4d76aa3069144ac3ec945c906598aca6c284d47`, candidate `391c8805e4f42a1148a3f208c217d144fac64e0dd562023a83c225f9b9502897`.

    python3 probe.py /path/to/arena.rs /path/to/spare.rs --license /path/to/LICENSE --notices /path/to/THIRD_PARTY_NOTICES.md --android-object > results.txt
    diff -u expected.txt results.txt

`--rustc` selects an installed compiler. Verified with Rust 1.97.0. Without the matching Android target library, omit `--android-object` and its two success lines from the comparison. The probe verifies both module and provenance document hashes before compiling.

The pinned [MIT license](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/LICENSE) and [third-party notices, Android performance work](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/THIRD_PARTY_NOTICES.md#horizon-android-performance-work) identify the Android spare/prewarm adaptation from Vasysik/horizon-android, copyright 2026 Ludovic Marie and the Horizon contributors. Keep upstream notices for this source; this check does not cover all engine paths or assets. No upstream replacement module, APK, Java dependencies, or game content is included.
