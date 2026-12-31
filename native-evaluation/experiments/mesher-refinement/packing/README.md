# Bounded compact-staging layout for sorted terrain quads (evaluation only)

This follows the earlier zero-TLS compact-staging experiment against [historical Starling 97dd365](https://github.com/starling-client/starling/tree/97dd36553a67cbd7af3038603464f7725b9efaa0). Patch SHA-256: `34597aa193ccddff14717e0b184e4627501792592c02583d38868b61426496cf`. It is an **unapplied candidate, rejected for defaults**. The previous experiment removed per-worker retained scratch but speculatively allocated and freed output on repeated rejection, especially a single successful record followed by many failures. This version trades some bounded worker scratch for zero repeated allocations on that path. It does not change vertex encoding, lighting, draw order, shader/picture quality, LOD packing or `place_into`.

## Mechanism and invariants

- Use `out` itself to stage records when its capacity already holds the padded header. Otherwise stage 24-byte tagged words instead of 28-byte `Option<[u32;6]>`. A genuine record's word 5 contains only 12 light bits and 18 orientation bits, so FULL is an unambiguous spill marker.
- The worker requests at most 4,096 staging slots (96 KiB), geometrically grown and reused. This is a requested capacity bound, not a bound on allocator overhead/RSS. Old scratch allocations from earlier calls may remain; a warm successful call that already has output room incurs no new TLS allocation but does not necessarily release old scratch.
- For input `n` quads, padded header `h = n.next_multiple_of(4)`, the baseline accepts exactly when `h + 4*full < 4*n`. The maximum allowed spill count is floor((4*n-h-1)/4). Once reached and exceeded, rejection is final; once the success count reaches `n-max_full`, acceptance is guaranteed regardless of remaining input.
- In the exceptional large-input, insufficient-output path, retain only the first 4,096 exact pack results. Once success is guaranteed, reserve the header, copy the cached prefix, recompute any uncovered prefix (only that interval), process the suffix once and then append original spill vertices. No output allocation until acceptance; extremely long uncertain prefixes can cost redundant packing. Final output reserve uses amortized growth, as upstream.
- Match all baseline bytes, including short/excess tint slices, incomplete trailing vertex groups, zero padding and missing-tint zero header slots. Actual spills retain relative offsets and exact original POD vertex bits. On rejection, keep existing output capacity (but clear length). No shared mutable state, raw pointer or unsafe code introduced in the patch; the borrowed slice and caller-owned vectors are disjoint.

## Reproduction

The experiment includes a patch and a standalone runner, no full upstream modules or game assets. Supply a directory with the four original flat files from the pinned revision: `crates/horizon-client-render/src/mesher.rs`, `crates/horizon-client-render/src/mesher/packed.rs`, `LICENSE`, `THIRD_PARTY_NOTICES.md`. The runner verifies the SHA256 of each and applies the patch to a temporary copy. MIT grant retained in `LICENSE-upstream.txt`; scoped changes do not touch the third-party components listed in notices.

```sh
taskset -c 6 python3 run.py --source-dir /path/to/pinned-files --rustc /path/to/rustc --emit-arm --samples 16
```

Linux x86_64 Rust 1.97.0; pinned-extracted full packed module, exact vertex field layout, local equivalent 24-byte POD cast shim (not a full upstream dependency build). Original five tests plus candidate five tests and one differential test (2,240 inputs across 20 sizes, including 4095/4096/4097/8192/16385; seven arrangements, four tint lengths and four vertex tails) pass. The timing workload tests exact byte parity before measurements. Generated an Android AArch64 relocatable object; this is not a linked Android app or device run.

## Requested allocation bytes and churn (separately instrumented)

The results below refer only to this isolated operation, not whole-engine memory. Peak live requested bytes are new bytes above entry, excluding allocator rounding/metadata and realloc-internal transient copies:

| 4,096 quads; fresh output | upstream | candidate |
|---|---:|---:|
| all packable peak | 212,992 B | 196,608 B |
| all packable retained scratch | 114,688 B | 98,304 B |
| quarter-spill peak | 311,296 B | 294,912 B |
| late-spill peak | 409,600 B | 393,216 B |

Unlike the previous zero-TLS approach (which had a smaller packable peak of 98,304 B), this version eliminates the repeated 98,304-byte speculative output allocation on the warmed one-hit-then-reject pattern. Warm identical inputs: baseline and candidate both 0 allocs, 0 reallocs. Across gradual reject sizes 2049..2304 inclusive, with 2048 pre-warmed, baseline and new candidate both make 1 realloc: +57,344 vs +49,152 B. At 32,768 all packable quads, fresh operation peak 1,703,936 -> 884,736 B; retained scratch 917,504 -> 98,304 B. Output length and exact words match.

## CPU limitations and decision

16 alternating AB/BA pairs, pinned CPU 6, thread CPU nanoseconds (not wall time); fresh output and joined worker per cold sample, one warmup then average eight calls for warm. Separate binaries for allocation ledger and timing. Report `cpu-summary.csv` paired median ratios, `raw-host.txt` raw samples/allocator data.

The final run is noisy and cannot establish a uniform speedup. Warm late-spill -12.94% paired median (10/16 wins), warm one-success reject -52.77% (14/16); cold late-spill +20.58% (7/16 wins), all packable cold +30.93% (5/16 wins), 8192 all packable cold +39.17%, giant late-success cold +35.87%. The earlier version had -8.33% for cold late-spill, which did not reproduce. The mechanism fixes repeated speculative allocations and bounds retention, **not** every cold throughput regression. Keep as an opt-in experiment only; gather actual mesh-size/rejection/pool-capacity distributions and confirm on-device before considering an automatic memory-pressure policy. No FPS, thermal, energy, total RSS, gameplay or real-world GPU improvement is claimed.

Independent reviewer counterexample (same patch): n8192 with a single final spill and fresh output; byte output length is 8196 both, baseline output cap8196 vs candidate cap16384 due to exceptional-path header reserve followed by amortized growth. Combined output+TLS requested capacities **426,080 → 491,520 B (+15.36%)**, 2 alloc/0 realloc vs 2 alloc/1 realloc. At n16384, 852,064 → 884,736 B. This reverses the overall retained allocation win. Even exact-size final reserve can temporarily retain old and new buffers during realloc, so requested capacity is not measured allocator peak. Keep rejected for defaults; the exceptional final reserve strategy needs revision with a matching benchmark before promotion.
