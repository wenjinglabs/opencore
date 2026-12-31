# Phone engine probes (ARM64, isolated/offline)

This is not a Minecraft engine or game APK. It runs the actual historical range
allocator and nearest-first helpers in-process on a native worker, with fixed,
synthetic, asset-free data. No updater, network, authentication, GPU, mod pack,
JVM game loop or JIT is required. A and B are baseline and candidate; neither
is dynamically enabled in a game based on the score.

## Build

Dependencies: Rust >=1.88 with host std and aarch64-linux-android std, Linux
LP64 for host tests and NDK for the final Android JNI link. No crates or Gradle
dependencies for the Rust part. Both variants live in one release build with
identical flags.

    native/build-native.sh host /tmp/phonebench-host
    /tmp/phonebench-host/phone-bench-host 0 # JSON, "quick"
    /tmp/phonebench-host/phone-bench-host 1 # JSON, "full"
    native/build-native.sh android /tmp/phonebench-android

Link libphonebench.a into the Android JNI shared object with the NDK linker and
16 KiB maximum page alignment. opencore_bench_run(0|1) returns owned ASCII JSON;
opencore_bench_free must release it once. Invalid numeric profiles report an
error without executing a benchmark. A null result signals no string. Source
and exact base/candidate provenance are in PROVENANCE.md and refresh-slices.py.

## Input, timing and interpretation

The worker checks A and B using an independent bitmap first-fit oracle and an
ordinary full-sort-then-truncate oracle. It tests coalescence, zero/oversized
limits and ties/duplicates. Warm-up A then B is not recorded. Each case then
runs six (quick) or twelve (full) pairs with strictly alternating AB/BA order
and identical input. Full doubles the number of operations within each timing.
CLOCK_THREAD_CPUTIME_ID measures CPU time charged to the calling thread, **not**
wall time or end-to-end frame latency. Individual sample durations are in ns.
The deterministic output digest is not a speed score. There are no thresholds
that suppress poor results.

| Case | Work per quick sample |
|---|---|
| freelist_fragmented_miss | 512 one-slot holes separated by occupied slots. 4,096 oversized requests cycling from 2 to 5; checks all miss. |
| freelist_first_hit | One empty 1,024-slot arena. 8,192 allocations of 2–5 slots followed immediately by free; first fit must return 0. |
| topk_shuffled | 8,192 precomputed unique column tuples in deterministic shuffled order; choose 64 in exact total order, repeat 12 times. |
| topk_descending | Same columns, reverse comparator order (hard for the candidate); choose same 64, repeat 12 times. |

Arena construction/fragmentation, input generation, independent sort and
validation are outside timing. A top-k sample starts with a new scratch Vec;
its allocation on the first of the sample's repetitions is inside timing; the
remaining repetitions clear/reuse it. Reported scratch bytes are this Vec's
retained capacity times its element size after warm-up; they exclude input data
and allocator/whole-process overhead, so they are not RSS, PSS, or peak RAM.

Positive or negative results in these four cases should not be extrapolated to
whole-game speed, rendering, frame P99, device energy or battery drain. This app
does not measure any of those; wall scheduling, temperature, core migration and
frequency scaling can affect repeatability. Keep raw paired values and settings
when reporting a phone measurement. No ARM64 device is required for *building*
the APK, but building/host testing is not testing its speed on Android.
