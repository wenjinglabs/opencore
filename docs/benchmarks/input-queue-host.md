# Shared native input FIFO: bounded bulk drain

The clean-room GLFW, legacy GLFW callback bridge and SDL input consumers
all drain the same native queue. GLFW normally requests up to 64 events.
The queue retains its 2,048-entry capacity, producer mutex, overflow
behavior and adjacent-motion coalescing threshold. Empty drains return
immediately after the existing lock, and a single event is copied directly.
Larger drains copy the FIFO's one or two contiguous spans under that mutex
and advance the head/count once. The result is still in FIFO order,
including wraparound and partial drains. Callbacks run after the drain
returns, not while the queue mutex is held. No extra queue, allocation or
lock-free state is introduced.

## Host A/B

Baseline `af665e42` and the bulk-drain candidate were compiled independently
against the same headers and test (GCC 14.2.0, official OpenJDK 21.0.8+9 JNI
headers, C11, `-O2 -Wall -Wextra -Werror -pthread`). This uses the actual
`opencore_input_drain()` and native JNI C producer entry points on a Linux
x86-64 cloud host, with a fixed CPU affinity within each comparison. There
is no JVM or Android game. The harness checks the exact mixed event output
outside the timed interval.

The following are medians of process medians from seven alternating pairs,
with three groups excluded for warmup. Single-call timing includes two
monotonic-clock reads without subtracting their overhead. Aggregate
drain-only timing instead fills the ring outside the timed region, then
drains successive batches with one clock pair and checks all events.

| Native drain workload | Baseline (ns/batch) | Bulk (ns/batch) |
| --- | ---: | ---: |
| Empty | 27.378 | 27.575 |
| 1 event | 28.900 | 29.524 |
| 4 events | 38.277 | 32.571 |
| 16 events | 69.875 | 31.969 |
| 32 events | 103.955 | 35.339 |
| 64 events | 188.396 | 39.941 |
| 64 events crossing ring wrap | 166.062 | 46.250 |
| Aggregate empty | 11.635 | 10.347 |
| Aggregate 1 event | 10.240 | 9.445 |
| Aggregate 4 events | 12.769 | 12.346 |
| Aggregate 16 events | 40.507 | 16.166 |
| Aggregate 32 events | 77.717 | 26.077 |
| Aggregate 64 events | 157.156 | 41.884 |

The native 64-event aggregate drain median fell by 73.3% and wrapped
single-call drains by 72.1%. Every measured pair for single-call and
aggregate drains of 16, 32 and 64 events was faster. The empty and one-event
single-call differences were below one nanosecond, and the aggregate
measurements did not show a small-drain regression. These are whole C
function timings, not a direct measurement of mutex hold time or input
latency through the Android framework.

The producer-plus-drain native roundtrip measurements include event
generation/producer calls and the drain. Small four-event results varied;
all original, repeat and aggregate measurements are retained:

| Roundtrip workload / trial | Baseline (ns/batch) | Bulk (ns/batch) | Faster pairs |
| --- | ---: | ---: | ---: |
| 4, initial per-call | 95.477 | 113.024 | 2/7 |
| 4, repeat per-call | 111.850 | 100.112 | 6/9 |
| 4, both per-call trials combined | 109.911 | 110.352 | 8/16 |
| 4, aggregate confirmation | 118.219 | 135.733 | 4/9 |
| 64, initial per-call | 2,000.015 | 1,778.061 | 7/7 |
| 64, repeat per-call | 2,158.335 | 1,879.294 | 6/9 |
| 64, both per-call trials combined | 2,013.738 | 1,803.933 | 13/16 |
| 64, aggregate confirmation | 2,241.769 | 2,129.243 | 5/9 |

The combined per-call 64-event roundtrip median improved by 10.4%. The
4-event aggregate confirmation was about 17.5 ns slower at the median,
while its repeat per-call comparison was faster and the combined per-call
median was almost unchanged. The variable small-roundtrip results do not
support a claim that normal short input is faster, or establish a consistent
regression. No threshold change was justified by these measurements.

These are synthetic native queue workloads, not physical Android or ARM64
input latency, contention under a real renderer, total game performance or
FPS. Absolute host times also include measurement overhead. See the
[full raw host results](input-queue-host.json) for all 141 process pairs
and 20,820,480 timed batches, timing-method details and source/header/binary
identities, including the targeted repeat and aggregate confirmation.
The native unit harness additionally checks empty and invalid requests,
INT32_MAX clamping, full/partial/wrapped queues, motion-coalescing
boundaries, and ordered concurrent producer/consumer operation with no
unintended loss (100,000 and 200,000 events). The candidate also passed
ASan/UBSan for those host checks (leak detection disabled).
An independent check also compiled and linked the ARM64 Android bridge,
GLFW and SDL libraries with Android NDK r27 (27.0.12077973); this was
compile/link verification, not execution on Android or an ARM64 device.

## Reproduce

From the repository root, with a JDK's JNI headers available on Linux:

```sh
python3 scripts/benchmark_input_queue.py --baseline af665e42 \
  --jni-include "$JAVA_HOME/include" --compiler gcc --pairs 7 \
  --workloads empty one four sixteen thirty_two sixty_four wrap_sixty_four \
  roundtrip_four roundtrip_sixty_four aggregate_empty aggregate_one \
  aggregate_four aggregate_sixteen aggregate_thirty_two aggregate_sixty_four \
  --output /tmp/input-queue-initial.json
python3 scripts/benchmark_input_queue.py --baseline af665e42 \
  --jni-include "$JAVA_HOME/include" --compiler gcc --pairs 9 \
  --workloads roundtrip_four roundtrip_sixty_four \
  --output /tmp/input-queue-repeat.json
python3 scripts/benchmark_input_queue.py --baseline af665e42 \
  --jni-include "$JAVA_HOME/include" --compiler gcc --pairs 9 \
  --workloads aggregate_roundtrip_four aggregate_roundtrip_sixty_four \
  --output /tmp/input-queue-aggregate-roundtrip.json
```

The script chooses an allowed CPU (override with `--cpu`), builds separate
baseline/candidate binaries, runs the correctness tests, and records each
timing sample. Do not run other build workloads while timing.

The additional native cross-build used the official NDK r27 Clang 18.0.1
`aarch64-linux-android29-clang`, `-std=gnu11 -O2 -Wall -Wextra -Werror -fPIC`;
all Bridge CMake source objects and the GLFW/SDL shims linked as shared
libraries with `--no-undefined` and `-z,max-page-size=16384`. The resulting
three shared objects were AArch64 Android API 29 ELF files; all 12 PT_LOAD
segments had 16 KiB alignment. This is static alignment evidence only,
not a 16 KiB device compatibility or APK verification. The four original
Android native test executables also cross-linked. The existing
`native/tests/input_burst.c` independently passed on the host with the real
SDL/input sources and a host-only identity surface-coordinate stub
(240 keys, 120 key releases, 320 touch events, 80 touch releases,
net turn 1024/-2048, zero errors).
