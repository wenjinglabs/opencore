# Idle scratch release: recovery-cost experiment (not a new integration patch)

Pinned Starling MIT commit `97dd36553a67cbd7af3038603464f7725b9efaa0`. The prior `idle-scratch.patch` is copied byte-for-byte for independent application. `run.py` verifies exact SHA-256 of the five input files (paths flattened in source directory). `fixture.rs` exercises actual sort, pack, and the previously patched physical-worker release helper, using synthetic quads. No game assets, full game or renderer build. Only missing serde/bytemuck proc-macro dependencies are shimmed: field words implement the same little-endian vertex comparison/cast, and visibility is broadened only inside fixture. Original MIT license attached. Nothing in this packet should be applied as a new bounded policy.

Reproduce with verified rustc 1.97.0 and ARM64 Android std:
```
taskset -c 2 python3 run.py /path/to/mesh-work/idle-scratch/source --rustc /path/to/rustc --pairs 18
```
Adjust CPU affinity to a permitted core. This runs host CPU-timing and allocator-instrumented binaries separately, then compiles AArch64 Android relocatable object. It uses CLOCK_THREAD_CPUTIME_ID; setup/refill, output-equality checks and simulated idle waiting are outside timed phases. Each randomized-order (all 6 permutations, 3 repetitions) three-policy comparison starts from fresh thread TLS; four equal preceding jobs warm buffers, idle action runs once, next job is measured and eight further jobs are timed. Four additional consecutive same-thread idle/resume cycles at 512 and 600 quads exercise borderline cap policy without timings. Allocations count only within measured helper operations, not worker creation, real allocator page trimming or surrounding engine. The separate allocator instrumentation reports allocations/reallocations/frees with an alloc-zeroed hook and no CPU timing. Exact geometry, tint, source, sort metadata, and compact records checked after each job. All passed, ARM64 static compile succeeded; not a real ARM execution.

Policy 0 = retain all (original); 1 = release actual helper (all six vectors); 2 = experimental bounded release (keep sorting only if <=65536 B reserved element capacity, packing only if <=16384 B; otherwise completely drop that cache). Policy 2 is test-only and not production code. The zero-allocation release never runs in active jobs. The source snapshot must include registered render Jobs at physical worker timeout; final unregister-before-timeout remains an acknowledged defect of coverage, not addressed here. Dedicated Far meshing threads not covered.

`cpu.csv` 378 data rows, `alloc.csv` 63 rows are final single-CPU-affinity run; `cpu-unpinned.csv` and `alloc-initial.csv` prior exploratory 5-case runs preserved as negative/noisy evidence (before adding 512 and 600 cases). CPU values are nanoseconds; *_x fields in allocation run are allocation counts; steady8 is sum of eight individually timed jobs. Retained bytes are sum of actual Vec capacities times element sizes; neither total heap, RSS/PSS nor physical pages. Layout outputs are owned separately, not added to these TLS totals.

| Previous→next quads | Keep-all idle capacity | Full-release idle capacity | Bounded idle capacity | Full vs keep paired median CPU resume ratio |
|---|---:|---:|---:|---:|
|256→256|37120|0|37120|1.022|
|512→512|74240|0|74240|1.005|
|600→600|87000|0|0|1.051|
|1024→1024|148480|0|0|1.075|
|4096→4096|593920|0|0|1.054|
|4096→256|593920|0|0|1.015|
|256→4096|37120|0|37120|0.830|

Full release: exactly six frees on idle, six allocs upon equal/smaller next mesh (keep all: zero). For 256→4096, six allocs + one realloc rather than zero allocs + seven reallocs. Median 256→256 resume 41.455→42.291 us with full release; 17/18 paired slower by median 2.2%; median idle CPU 0.346→0.935 us. Mid/large CPU and steady-job timings noisy on shared x86_64 cloud, and earlier unpinned results changed signs; **no stable CPU speed claim**. Bounded retains 37/74KB at small workloads with no new allocations, but releases larger workloads identically and does not consistently improve timings. No measured device energy/thermal or memory-pressure benefit. Recommendation: treat full release as conditional memory-first candidate after actual physical-worker idle, not deploy arbitrary caps yet; app/phone counts and repeated-resume tail timings should gate any default. A future registration-independent physical-thread idle callback may address world teardown but requires independent lifecycle proof. No such fix here.
