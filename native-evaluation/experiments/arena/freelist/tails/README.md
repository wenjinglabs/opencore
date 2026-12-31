# 32-operation synthetic allocator windows (V1 only)

Apply the **isolated original FreeList candidate** (SHA256 559e51e8ffbe442a4a645126eeac3094e99c78fb843afcd2936e165a0fd36b98 after patching) to pinned arena.rs using the same source/toolchain as the freelist harness. Twenty 512-grain free lists, deterministic random upload/release pressure with active handles, 256 warm-up windows and 2,048 measured windows per process, each of 32 operations. Both programs return placement digest bd05226f18e4c139. Nearest-rank P50/P95/P99 and maximum within one replay. For time results report each policy's median across 15 alternated paired Linux processes pinned to CPU 8; unlike the work counts, time percentiles depend substantially on the environment.

| Statistic | P50 | P95 | P99 | Maximum |
|---|---:|---:|---:|---:|
| Original range entries visited/window | 2032 | 2939 | 3302 | 3783 |
| Candidate range entries visited/window | 219 | 347 | 410 | 517 |

This is a deterministic reduction in search work, not in the number of GPU resources or geometry bytes. For 32 operations the host CPU clock returned medians P50 6.834→3.640 µs and P95 9.302→4.627 µs. Host P99 was extremely noisy (per run original 108.7–588.6 µs; candidate 6.8–193.8 µs), so do not translate it to frame or real-device tail claims. The fenced short measurement intervals make this a cost diagnostic, not an energy benchmark. We did not measure watts, battery, FPS, real driver waits or Android frame P99.

```sh
python3 run_tail.py /path/to/pinned/arena.rs /path/to/freelist.patch 559e51e8ffbe442a4a645126eeac3094e99c78fb843afcd2936e165a0fd36b98 results rustc 8
python3 work_tail.py /path/to/pinned/arena.rs /path/to/freelist.patch 559e51e8ffbe442a4a645126eeac3094e99c78fb843afcd2936e165a0fd36b98 results rustc
```

Each run is offline. Set an available CPU instead of 8 if needed. The work-counter binary is separate from the uninstrumented timing binary.
