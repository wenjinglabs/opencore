# Compact section-mesh packing without retained per-worker records (evaluation only)

Source: [Starling historical revision 97dd365](https://github.com/starling-client/starling/tree/97dd36553a67cbd7af3038603464f7725b9efaa0). This is an unapplied experiment, not an Android binary or production default. Scope: near terrain, compact packing enabled, solid quads sorted and accompanied by tints. The renderer, far-layout function, sorting and vertex encoding themselves are unchanged. Do not infer phone FPS, power or total RSS.

## What changed

The baseline worker retains an `Option<[u32;6]>` vector per OS thread, separately from the output. The candidate temporarily uses the final output's header: a valid record cannot set word 5's high FULL bit (12 light bits and 18 orientation bits); that bit denotes exactly one spill. The final pass writes the original relative spill offsets and copies all four untouched POD vertices of each rejected record in order. Padding remains zero. Quads from incomplete vertex tails are ignored. A short tint slice is accounted for in the profitability threshold exactly as upstream, but its unmatched vertices are not emitted. Inputs are borrowed; output has a single owner, no unsafe code in the patch, and no worker state outlives the call.

With `n` input quads and header length `h=round_up(n,4)`, baseline accepts only if `h+4*full < 4*n`. Once `full > (4*n-h-1)/4`, more packing can no longer make the result beneficial. Capacity present before a rejection is retained; a new temporary buffer is speculative if the current output cannot fit the header. Capacity and allocation call counts are intentionally not identical to baseline.

## Verify offline

Provide `mesher.rs`, `packed.rs`, `LICENSE`, and `THIRD_PARTY_NOTICES.md` as four flat files, from the exact revision above. The first two originate at `crates/horizon-client-render/src/mesher.rs` and `crates/horizon-client-render/src/mesher/packed.rs`. The runner verifies all four SHA-256 values before use, patches a temporary copy and runs baseline and candidate in one process. Original source is not fetched by the runner. Upstream MIT grant is reproduced in `LICENSE-upstream.txt`; third-party notices identify other scoped components, none of which are extracted by the harness. No game, assets, upstream dependency tree, modules or shaders are distributed here.

```sh
python3 run.py --source-dir /path/to/pinned-files --rustc /path/to/rustc --emit-arm --samples 16
```

Rust 1.97.0; Linux x86_64. Full `packed.rs` compiled twice, exact vertex fields extracted from `mesher.rs`; bytemuck replaced only by equivalent 24-byte POD slice/bitcasts for this stand-alone harness. Five upstream unit tests per version, one additional differential test (1,680 invocations, short/excess tints, incomplete final quad, reuse, mixed layouts) plus byte-equal output asserted for each 4,096-quad timing workload. Android target checked by AArch64 object generation, no linking, Android runtime or device execution. Tests use synthetic generated coordinates/tints, not sampled worlds.

## Results and limits

On one Dot x86_64 host, CPU affinity core 6, `CLOCK_THREAD_CPUTIME_ID`, 16 alternated AB/BA pairs; one call to fresh output for cold, eight calls averaged after one warmup for warm, fresh joined worker per variant/sample. Timing ledger disabled. See `raw-host.txt` and `cpu-summary.csv`: results are noisy, percentages are medians of paired ratios, not a product benchmark. In particular late-spill cold regressed +22.7% (candidate faster 3/16); early-spill warm regressed +7.3% (7/16); fully packable warm -9.2% (11/16). Do not enable globally on these CPU measurements alone.

Allocation results are deterministic requested layout bytes in a separate counting-allocator binary. For 4,096 fully packable quads on fresh outputs: live requested peak attributable to layout **212,992 → 98,304 B**, same output (98,304 B), retained TLS scratch **114,688 → 0 B**. With one quarter spills, **311,296 → 196,608 B** leaving the same 196,608 B output. All-spill warm does not allocate in either, but the baseline retains its TLS. **Counterexample**: repeated calls with one initial packable quad and all others un-packable (and small or empty output) temporarily allocate and drop 98,304 B every time; baseline after warmup makes no allocations and retains 114,688 B instead. For an output one slot short of fitting the header, the old allocation coexists with the fresh one until acceptance. Peak extra excludes existing output/input, allocator metadata, actual RSS, and any internal overlapping allocation during realloc. These results do not prove uniform peak or throughput improvements. Keep this opt-in until recording real Android section distributions, live workers and allocator churn; reject if sustained frame-time/energy deteriorate.
