# Bounded selective batch experiment

Optional read-only addition to the same Index, not its default. Caller
chooses an explicit group and byte cap. Unique within-region keys only,
preserves caller order, all requested record extents/prefixes verified
against the existing index and same regular FD metadata before and after.
Preflight sums payload, five-byte prefix per record and fixed metadata;
fallible exact reserves and actual retained capacities checked. No results
published until the entire group passes; old batch remains independently
owned. Capped at 1024 keys; zero-key batch allowed. Missing, foreign, changed,
duplicate, over-budget and allocation failures reject rather than fabricate
data. Caller-owned keys/other batches, allocator overhead and OS cache
excluded. Closed stable input only; not a concurrent-world snapshot.

Each record uses one exact requested file range (may require multiple
OS pread calls on short read/interruption), rather than separate prefix
and payload exact ranges; check FD once around batch rather than once per
record. Retained 24 B metadata plus 5 B prefix per record in this x86_64
build. One contiguous buffer, no region mmap or whole-file allocation.

Tests: authored 1024 reverse-order records, sparse maximum 512 MiB region,
maximal 255-sector full 1,044,475 B payload, exact budget and one-byte-lower
reject, duplicate/foreign/count/empty/mutation. Four authorized closed
actual files: all 841 compressed payloads equal independent original
borrowed parser. Independent 995 groups and 3,364 views exact, changed FD
and ownership after file deletion checked. ARM64 Android object compiled;
no actual phone execution. No original world or raw payload is published.

## Paired host study

A: already indexed regular file, repeated individual exact reads + same
rolling digest (one payload at a time); B: same existing index, batch
request + same digest. Index creation excluded. 12 balanced
alternating AB/BA pairs per request size on each CPU. Initial short run
20 repetitions for <=16, 5 otherwise. Final run 200/50 repetitions.
Warm host page cache, x86_64, CPU time not physical disk latency.
All 144 final pairs exact digest; 144 short raw pairs included too.

| Requested per file | Actual across 4 | CPU5 median B/A | CPU8 median B/A | Peak individual payload vs peak batch bytes |
|---:|---:|---:|---:|---:|
| 1 | 4 | +0.98% | +2.60% | 7547 → 7576 |
| 4 | 16 | −8.16% | −16.49% | 7924 → 30327 |
| 16 | 64 | −24.60% | −28.78% | 8419 → 50259 |
| 64 | 256 | −31.09% | −24.29% | 11114 → 225966 |
| 256 | 841 | −36.79% | −28.97% | 11114 → 328369 |
| 1024 | 841 | −33.95% | −28.68% | 11114 → 328369 |

For full maximum batch, both CPUs 12/12 wins (worst −18.75% / −1.96%).
256 request case had one +10.71% CPU8 pair. Other smaller cases mixed
with outliers, e.g. final singleton +87.65%; short 4 request CPU8
median +16.75% and singleton maximum +848.68%. No universal regression
or P99 guarantee, retain original individual reader especially under
tight memory, occasional small demand, or need to consume one payload
at a time. Batch increases peak owned payload substantially when many
are retained. Explicit budget and request shape decide; no automatic
default or actual device memory/heating/FPS claim.

Raw: [long CPU5](results/batch-long5.csv), [long CPU8](results/batch-long8.csv),
[short CPU5](results/batch-short5.csv), [short CPU8](results/batch-short8.csv).
Reproduce long sample with authorized closed files and a private unused
temporary output directory:
```sh
rustc --edition=2021 -O batch-probe.rs -o /tmp/read-batch-probe
taskset -c 5 /tmp/read-batch-probe /tmp/unique-scratch <authorized region files> > host.csv
rustc --edition=2021 -O --target aarch64-linux-android --crate-type lib --emit=obj read.rs -o /tmp/read-arm64.o
```
