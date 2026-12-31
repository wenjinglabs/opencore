# Compact terrain staging: exceptional tail growth correction (evaluation only)

Patch SHA-256 `451ce3d9fcf18ade639d56edf3299977be558963a847741137f307e42f5cd98a`. Base [historical Starling 97dd365](https://github.com/starling-client/starling/tree/97dd36553a67cbd7af3038603464f7725b9efaa0), same near-terrain compact mesh path as previous 34597aa experiment. Unapplied; not a production default. Source-only MIT patch with original license grant.

## Changes and exact semantics

The baseline retains a 28-byte Option per observed quad per worker. This candidate retains at most 4,096 requested 24-byte compact records (96 KiB), with geometrically grown reusable scratch; where the output can already hold the padded header it stages directly into the output. For ordinary staging, process chunks of 256 records using exact-length iterator bulk extension; count FULL tags after each chunk rather than branch on every append. A valid record cannot use FULL. Once the count exceeds the maximum profitable number of spilled quads, stop after that chunk and clear the stage. No output allocation on rejection.

For exceptional meshes whose observed tints exceed 4096, insufficient output room, retain a bounded prefix. Reserve the header only after enough successful records prove the final layout will be profitable even if every remaining quad spills. Re-encode any uncertain prefix beyond the retained prefix only; compute the rest once. **Only** the exceptional final tail reserve uses reserve_exact to prevent doubling an already-committed fresh header on a single late spill. The initial header reserve remains amortized, which avoids repeated growth for progressively larger reused meshes. Ordinary output reserves remain amortized as upstream.

Final output is byte-identical, including missing/excess tint handling, incomplete trailing vertices, original FULL relative offsets, padding, and original POD spill vertices. No unsafe code in the patch, drawing/shader/geometry changes or gameplay assumptions. Scratch is bounded in requested slots, not actual allocator overhead or RSS. No new allocation on repeated fixed-size rejected requests once scratch is warm. Previous larger output buffers may stay retained, as upstream; no shrink/reclaim policy.

## Reproduce

Provide original flat `mesher.rs`, `packed.rs` from `crates/horizon-client-render/src` and `.../mesher` respectively, `LICENSE` and `THIRD_PARTY_NOTICES.md` from the pinned revision. Runner verifies SHA256, applies patch to temporary copy, extracts the exact 24-byte vertex struct, and compiles both entire packed modules with equivalent local POD byte comparison/bitcasts. Upstream modules and game assets are not distributed. The MIT license is in LICENSE-upstream.txt; no foreign components in notices are modified.

```sh
taskset -c 6 python3 run.py --source-dir /path/to/pinned-files --rustc /path/to/rustc --emit-arm --samples 16
taskset -c 7 python3 run.py --source-dir /path/to/pinned-files --rustc /path/to/rustc --alloc-only
```

Rust 1.97.0, x86_64 Linux. 11 tests (baseline/candidate original tests and differential cross-check; 2,560 parameter combinations, 20 sizes × 8 geometry arrangements × 4 tint lengths × 4 vertex tails), then byte parity on each timing fixture. Android AArch64 object generation only, not full app linking/run. For each scene, 16 alternated AB/BA thread CPU pairs; fresh joined worker per variant/sample, one operation cold and eight operations warm after one warmup; timing ledger disabled. Allocation ledger in separate binary counts net requested live bytes above entry and allocator calls, excluding existing allocations, metadata, and realloc-internal overlap.

## Why exact final reserve is necessary but exact initial reserve is not

Independent review of previous 34597aa: 8192 quads with just the final quad spilling output the same 8196 slots, but geometric final growth inflated candidate storage to 16384 slots. Combined original 426,080 B versus previous candidate 491,520 B (+15.36%). This experiment fits the final tail exactly. The intermediate rejected f2368dd changed both initial and final reserve to exact: gradual accepted growth 8192→8448 resulted in 64 reallocations for candidate versus 2 upstream. The delivered patch restores amortized header reserve and retains exact final tail growth only. Not a guarantee of lower **instantaneous** allocator peak: realloc may transiently overlap old and new buffers.

## Final matched measurements and disposition

The raw ledger confirms requested live peak starting from fresh output and combined retained allocation: 8192 last spill original **426,080 B → 295,008 B** (-30.8%); 16384 last spill **852,064 B → 491,616 B** (-42.3%). Output capacity matches upstream in these cases. Fresh 4,096 packable: 212,992 → 196,608 B; retained TLS 114,688 → 98,304 B. Warm one-hit-then-reject: both zero allocations/reallocations, output unchanged. For 256 successively growing all-valid sections from 8192 to 8448, upstream 2 reallocs → candidate 1; for exactly one trailing spill on each gradually growing section, 2 → 1 with equal final output capacity. The separate allocation-recheck.csv includes the latter case; it was added after the timing program had been generated. No large growth fix claimed for arbitrary future input distributions.

The timing results are highly variable in this shared host and conflict across runs; use paired median ratios, not median-of-time ratios or peak FPS. The final matched 16-pair timing file shows ordinary late-spill cold -25.61% (only 9/16 wins, not a reliable speedup, and medians of absolute times actually favor baseline); warm -4.14% (9/16), fully-packable warm +1.50% (6/16), threshold reject warm +9.06% (6/16). Large late-success cold +80.23% (5/16) and giant late-success +44.04% (1/16); 8192 last spill cold +32.17% (6/16). A long prefix beyond bounded scratch can require exact recomputation. These cold costs are an unresolved gate. Allocation findings justify further experimentation but **do not adopt by default**. Confirm controlled real-device section distributions, same-scene frame-time, energy, and actual memory with allocator overhead and realloc overlap. No on-phone, GPU, power, RSS or whole-engine claims.
