# Sparse success cache for oversized cold compact section meshes

Unapplied evaluation patch SHA256 `33d502787de69ada74ae4b01bdb60c54f206ec7bb04b8d13a720ee916b6cf86f`, based on [historical Starling 97dd365](https://github.com/starling-client/starling/tree/97dd36553a67cbd7af3038603464f7725b9efaa0). Refines previous `451ce3d9fcf18ade639d56edf3299977be558963a847741137f307e42f5cd98a` experiment. Not a production default. Same MIT grant; source-only patch.

## Mechanism

The previous bounded 4096-slot TLS retained the first 4096 records (24 bytes each), including failed records. A large mesh with a long prefix of failures could waste nearly its entire cache on known failures, requiring a second `pack_quad` pass once enough later successes guarantee a beneficial layout. The new exceptional, insufficient-output-capacity path reserves the **same single vector** (96 KiB requested maximum). The first ceil(min(observed quad count, 32768)/192) 24-byte slots hold bit flags, each representing 192 input positions; remaining slots hold only successful exact words, in encounter order. Missing or invalid quads leave zero bits. After profitability is certain, replay the bounded prefix: a zero bit emits FULL directly; a set bit consumes the next cached successful record, or exactly re-packs it if the cache is exhausted. Outside the bitset, re-pack as before. No separate TLS or bitset allocations; disjoint flag/cache slices and single vector ownership. Ordinary stage, exact exceptional tail growth, padding, original spill vertices, reject threshold, small/large growth policy and renderer semantics are unchanged.

Within the flagged interval, classification bits are only written for pack_quad successes, in ascending input order. Therefore cached successes are consumed in exactly that order, and spill offsets/words are reconstructed by the unchanged finish helper. For short tints, only observed positions are flagged and unmatched slots remain the upstream zero padding. No unchecked indexing or unsafe code in patch.

## Reproduction

Provide flat pinned original `mesher.rs`, `packed.rs`, `LICENSE`, and `THIRD_PARTY_NOTICES.md` files (source paths crates/horizon-client-render/src/mesher.rs and crates/horizon-client-render/src/mesher/packed.rs). Runner verifies SHA256, extracts exact TerrainVertex fields and compiles both whole packed modules with equivalent 24-byte POD shim; not a full upstream build.

```sh
taskset -c 6 python3 run.py --source-dir /path/to/pinned-files --rustc /path/to/rustc --emit-arm --samples 16
taskset -c 7 python3 run.py --source-dir /path/to/pinned-files --rustc /path/to/rustc --previous-patch /path/to/451ce3d9.patch --samples 16 --cases oversize_grid,oversize_late_success,giant_late_success,8192_last_spill
taskset -c 5 python3 run.py --source-dir /path/to/pinned-files --rustc /path/to/rustc --previous-patch /path/to/451ce3d9.patch --count-packs
```

Previous patch is the retained mesher-followup/packing/compact-staging.patch (hash verified by runner). Upstream MIT license included; foreign notice-listed components untouched. Rust 1.97.0 Linux x86_64. 12 tests passed: ten upstream/candidate unit tests, 2,560 parameter differential checks and 135 additional flag-prefix cases (4097/4288/8191/8192/8193/32767/32768/32769/32961 sizes, varied record success/failure, short/exact tints and reuse). Timing inputs separately assert exact output. Android AArch64 object generated only, not a full linked application or real-device run.

## Deterministic pack_quad work and capacity

A separate count-only build instruments the exact pack_quad entry, not the timing build. Half-failed prefix then full-valid suffix, initially empty output:

| Quads | Previous calls | New calls |
|--:|--:|--:|
| 8192 | 10,241 | 8,192 |
| 16384 | 24,577 | 16,471 |
| 32768 | 53,249 | 37,036 |
| 32769 | 53,251 | 37,038 |

Tradeoff: for 32768 **fully valid** quads the bitset takes 171 record slots; calls increase from 36,865 to 37,036. For extremely long prefixes above the flag bound, extra recomputation remains. Count-only file pack-calls.csv includes reject patterns and 65536 cases.

Independent allocation ledger (new live requested bytes, excluding old inputs, allocator overhead and internal realloc coexistence) still preserves old counterexamples: n8192 one final spill 426,080→295,008 B, n16384 852,064→491,616 B (upstream vs new); no repeated allocation on warmed same-size rejection. 96 KiB remains the requested TLS bound, not an actual RSS/heap bound. No change to output capacities relative to previous patch.

## CPU results and decision

Thread CPU time, 16 alternating AB/BA pairs, one cold call per newly joined worker / eight warm calls after one warmup; host pin core 6 upstream-vs-new, core 7 previous-vs-new (separate runs under shared load). The counter instrumentation is absent. Raw timing/allocator files `raw-host.txt`, `raw-prior.txt`, derived `cpu-summary.csv`, `cpu-vs-prior.csv`. Paired median percent change, not absolute-time median ratio.

Direct previous-versus-new, cold 8192 late-success **-29.72%** (13/16 wins); cold 32768 late-success -5.92% (9/16 wins, mixed), cold 8192 last-spill -9.25% (13/16); cold 8192 all-valid +1.32% (8/16). Versus the actual pinned upstream without the previous experimental bounded staging, cold 8192 late-success still +20.39%, 32768 late-success +19.91%. The earlier +80.23% and +44.04% were from a different noisy run; do not compare them as controlled A/B. Thus this version demonstrably reduces duplicate packing work and improves one important cold workload relative to the previous experiment, but does not remove all cold regressions relative to upstream. Keep evaluation-only, not a global default. Growing accepted 8192→8448 (both all-valid and one last spill) retains 2→1 reallocations relative to original. Warm repeated same-size rejection remains 0 allocations and 0 reallocations. Real modpack section distribution, Android frame times, energy and actual memory/RSS remain unmeasured.
