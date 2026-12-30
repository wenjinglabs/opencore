# Rust warm mod graph · host-only benchmark

2026-12-30: baseline OpenCore `ee08b56` versus this change, on the same Linux
x86_64 cloud host (9 visible logical CPUs), Rust/Cargo 1.97.0. Both binaries used
the default Cargo test profile (unoptimized + debuginfo), not the Android release
profile. The benchmark uses synthetic metadata, not third-party mod content.

The fixture creates 192 Fabric mod JARs with version predicates, dependencies,
aliases and conflict maps; 48 contain nested mod metadata. It uses genuine ZIP
classpath files with matching test receipts. Initial installation is a loopback
fixture; its server is stopped before measurement. After an initial cold scan
and three excluded warm-up calls, each process times 40 local
`health::prewarm` calls. Every warm call must reuse all 192 mod entries and the
graph, open no mod archives, and not republish the startup index. The index bytes
must remain unchanged within each process.

Five process pairs were run in order AB, BA, AB, BA, AB (A = baseline).
The table gives each process's median/P90 of its 40 timed calls and Linux
`wait4` peak RSS in KiB for the **whole test process**, including fixture setup.

| Pair | A median ms | B median ms | A P90 ms | B P90 ms | A peak RSS KiB | B peak RSS KiB |
|---|---:|---:|---:|---:|---:|---:|
| 1 | 14.433 | 15.048 | 16.018 | 21.024 | 18,992 | 18,252 |
| 2 | 16.270 | 11.296 | 22.337 | 14.208 | 18,964 | 18,340 |
| 3 | 13.531 | 6.577 | 16.080 | 9.877 | 18,876 | 18,336 |
| 4 | 15.026 | 10.810 | 19.242 | 13.320 | 19,040 | 18,512 |
| 5 | 9.810 | 12.037 | 16.823 | 15.955 | 18,996 | 17,872 |
| Median of runs | **14.433** | **11.296** | **16.823** | **14.208** | **18,992** | **18,336** |

The observed median time is 21.7% lower, and whole-process median peak RSS
is 656 KiB lower (3.45%). Results fluctuate: B is faster in only three of the
five pairs. The code removes redundant deep clones of cached mod metadata,
but these timings are directional evidence for the host test profile, not a
guaranteed runtime speedup, an isolated warm-heap measurement, Android memory
use, end-to-end game startup time, or FPS. No game was launched.

## Reproduce

Use the same host, Rust version, features and build profile for both checkouts.
Copy only the benchmark test source
`rust/opencore-orchestrator/src/health_tests.rs` from this revision into the
baseline checkout, leaving its production code unchanged. In each checkout run:

```sh
cd rust
# Fetch pinned dependencies beforehand if they are not already available.
cargo test --locked --offline --workspace --no-run --message-format=json
# Set ORCHESTRATOR_TEST to the opencore_orchestrator test executable
# reported by Cargo (not the library artifact), then run it directly:
"$ORCHESTRATOR_TEST" warm_mod_graph_benchmark \
  --ignored --nocapture --test-threads=1
```

Capture the line beginning `WARM_MOD_GRAPH` from each independent process.
Alternate the binary order, five pairs or more, without concurrent builds.
On Linux, use the child process's `wait4` peak RSS (or GNU
`time -f %M` if installed) for process-level memory. Repeating both with
`--release` is useful for additional evidence, but do not mix profiles.
