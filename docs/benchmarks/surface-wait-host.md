# Shared native surface generation: attached-frame fast path

Both the clean-room GLFW and SDL swap entry points reach
`opencore_egl_swap_buffers()`. Before each main-context swap, that function
calls `opencore_surface_wait(100)` to detect window replacement, or wait
briefly for an absent surface. With an unchanged attached surface, the
render thread already owns its `ANativeWindow` reference. It only needs to
observe the scalar generation, not take the surface mutex again.

The candidate publishes a single atomic unsigned generation (zero denotes
the unavailable/slow path) using a release store under the existing mutex
after the attach or detach state update. A nonzero acquire-load result
returns immediately. Zero still takes the original mutex, rechecks the
window predicate and, for positive timeouts, waits on the original
monotonic condition. Thus an attach between the load and the lock is not
missed. Failed attach leaves the previous state untouched, same-window
attach advances generation as before, and generation wraparound falls
through to the original locked check. The published value is only a scalar;
no window pointer, dimensions or refcount is read lock-free. Acquiring a
new native window and its matching dimensions/generation remains locked.
A concurrent replacement can occur after a generation observation, as it
could after the baseline unlocked; the render thread retains its own
reference and detects replacements through the existing rebind logic.
The C ABI, EGL ownership, swap interval, pointer mapping and wait deadline
are unchanged.

## Host A/B

Both versions use independently compiled copies of the actual production
`surface_bridge.c` and the same harness, with baseline `0f93be5c`. This is
a Linux x86-64 host microbenchmark, using GCC 14.2.0, C11, `-O2`, official
OpenJDK 21.0.8+9 JNI headers and real pthread mutex/condition operations.
The Android window and logging APIs are explicit host stand-ins; the
Android monotonic condition is adapted to glibc
`pthread_cond_clockwait(CLOCK_MONOTONIC)`. There is no EGL driver, JVM,
Android surface or game execution in the measurement.

Seven alternating process pairs per workload were pinned to CPU 0.
Each process used three excluded warmup groups and 15 timed groups of
100,000 to 1,000,000 cycles; the generation checksum is verified outside
each timed group. One monotonic clock pair measures each entire group.
The table reports medians of process medians (ns/cycle), and the median
of the per-process nearest-rank p90s of the group means, not individual
call latency percentiles.

| Workload | Baseline | Candidate | Baseline p90 | Candidate p90 | Faster pairs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Attached wait(100), generation check | 20.369 | 3.040 | 28.213 | 4.481 | 7/7 |
| Attached wait(0) | 20.607 | 3.321 | 24.078 | 5.207 | 7/7 |
| Detached wait(0), no blocking | 20.740 | 26.187 | 26.865 | 31.820 | 0/7 |
| Locked acquire/dimensions/release (control) | 48.211 | 53.040 | 68.478 | 70.865 | 2/7 |
| Same-window reattach + wait | 58.307 | 54.897 | 77.043 | 85.956 | 4/7 |
| Attach + wait + detach + wait(0) | 105.778 | 82.712 | 140.366 | 105.195 | 7/7 |

The main-frame generation check used 85.1% less time in this isolated
benchmark, an absolute saving of about **17.3 ns per call**. The detached
nonblocking control paid about 5.45 ns extra for the initial atomic check
before the existing mutex; positive detached waits still use their original
bounded deadline and wake logic. The unchanged locked acquire/release
implementation varied by 4.83 ns at the median in these runs, and the
same-window reattach p90 worsened despite a small median improvement.
The lifecycle cycles exercise native bridge publication and fake refcounts,
not real Android attach/detach latency. Whole-process CPU time includes
warmup and setup, and peak RSS is subject to the parent-process floor;
neither measures phone battery or memory use. These results justify the
small attached-path lock removal, not a claim about total rendering time,
game FPS or a measured ARM64 improvement.

The [raw host results](surface-wait-host.json) retain all 42 process pairs
and 714,000,000 timed cycles, compiler flags and source/header/binary
identities. Both baseline and candidate pass the exact lifecycle tests,
including absent/failed/null attach, same-window resize, scaled dimensions
and pointer mapping, held references surviving replacement/detach and owner
release, a genuinely detached 25 ms timed wait, and attach waking a real
monotonic condition waiter. The concurrency test runs 40,000 writer
transitions and two readers (at least 40,000 observations each), checking
the coherent acquired ref/dimension/generation snapshot, nondecreasing
ready generations and balanced references. The candidate also passed host
ASan/UBSan with leak detection disabled. This is not an Android or TSan
test.

Independent ARM64 verification compiled and linked the native bridge,
GLFW and SDL Android shared objects with the official NDK r27
(27.0.12077973), Android Clang 18.0.1 `aarch64-linux-android29-clang`,
`-std=gnu11 -O2 -Wall -Wextra -Werror -fPIC`, `-shared`,
`-Wl,--no-undefined` and `-Wl,-z,max-page-size=16384`. The AArch64
`opencore_surface_wait()` disassembly contains an acquire `LDAR` and a
return without calling the mutex on the nonzero branch; publication uses
release `STLR`. The 64-bit atomic is always lock-free on that target.
All 12 load segments of the three linked ELFs have 16 KiB alignment.
The original `input_burst`, `sdl_clock`, `display_rate` and `controller_abi`
test executables also cross-linked. Independent host regressions for
`input_burst`, `sdl_clock` and `controller_abi` passed with platform
stand-ins. This is compile, link and static instruction/alignment evidence
only, not execution on an Android device or 16 KiB runtime/APK compatibility
testing.

## Reproduce

From the repository root on Linux with a JDK's JNI headers:

```sh
python3 scripts/benchmark_surface_wait.py --baseline 0f93be5c \
  --jni-include "$JAVA_HOME/include" --compiler gcc --pairs 7 \
  --output /tmp/surface-wait-host.json
```

Use `--cpu 0` to reproduce the affinity when that CPU is allowed. The
compiler flags are `-D_GNU_SOURCE -std=c11 -O2 -Wall -Wextra -Werror
-Wno-format-truncation -pthread -ffunction-sections -fdata-sections
-Wl,--gc-sections`. The format-truncation warning suppression is for the
unchanged render-thread directory-name formatting in the baseline and
candidate. The script builds both implementations separately, checks
their correctness and records every timing sample. Do not run other
compilation workloads while timing.

One trailing blank line in the host-only `platform.c` stand-in was removed
after the recorded benchmark to satisfy Git whitespace checks. Rebuilding
both variants at identical paths before and after that formatting-only
change produced byte-identical executables in each variant, and both
lifecycle/concurrency checks passed again. The raw report deliberately
retains the original measured stub and binary hashes.
