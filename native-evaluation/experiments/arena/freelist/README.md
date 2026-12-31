# Learn which fragmented pages cannot satisfy a first-fit request

**Isolated CPU-side allocator candidate, not a production renderer change.** Compare directly with the same unmodified source as the growth experiment; do not add the two experiments' numbers. This experiment never changes GPU page growth, policy, compaction, uploads or dimensions. Given the same calls it must return the same first-fit result and maintain identical free ranges.

## Change and invariant

Keep one extra `u64` per page's free list: an **upper bound** on its longest contiguous free range. The initial bound is capacity. A request larger than the bound cannot fit. Otherwise run the original address-ordered search. If that search misses for length R, all holes are shorter than R: record `R.saturating_sub(1)`. This does not calculate a maximum, add a second scan, or add work per visited tree node. Successful takes only shrink/remove holes, so the old bound stays safe. When giving back a range, first coalesce both neighbors, then lift the bound to include that merged length. The sorted bulk-merge path (64 or more ranges) discards the hint and lets the next miss relearn it. The hint is deliberately excluded from structural equality.

A miss can become constant time without maintaining a second tree or allocating more memory per hole. The inline free-list structure grows from 24 to 32 bytes on the tested x86-64 ABI. **This does not lower vertex/geometry memory usage.** There is an extra per-request guard, a store on a learned miss, and potentially a store on a release. Smaller descending miss lengths learn a succession of thresholds; while an exact maximum would have helped, this candidate preserves the fast path without asking for that exact maximum.

## Source and reproducibility

Pinned [historical MIT renderer source](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/gfx/arena.rs) SHA256 `347cb49837831c0ff1b62d3fc4d76aa3069144ac3ec945c906598aca6c284d47`. See [the pin's third-party notices](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/THIRD_PARTY_NOTICES.md) and `LICENSE-upstream-MIT`. No full renderer or assets shipped. Scope: this source and patch only, not all engine/dependency licenses. `freelist.patch` SHA256 `22ade37a58e98d6a22f975405a70b25b2625397b80cced838e0ef8da921839bc`, patched file SHA256 `559e51e8ffbe442a4a645126eeac3094e99c78fb843afcd2936e165a0fd36b98`. One private test fixture that constructs the tuple directly now seeds its bound explicitly. The adjacent pinned `arena/source_tests.rs` has no references to the private FreeList constructor.

With the historical arena.rs available locally, run on Linux:

```sh
python3 run.py /path/to/pinned/arena.rs --rustc /path/to/rustc --out comparison --pairs 15 --cpu 3 --android
```

Pick an available CPU for `--cpu`; omit `--android` if the aarch64-linux-android standard library is not installed. Offline after acquiring rustc, the target and the source. Both versions are extracted directly from the verified, separately patched source and compiled in release mode; the extractor does not reimplement the allocator. The six tests comprise three pure free-list upstream tests and three new tests for negative-bound invalidation and equality. The independent occupancy oracle matches lowest addresses and verifies the full map against a bitmap during 64 seeded traces. Additional forced fills before batch releases are not included in the 320,000 main operations count. Both Android objects are compile-only, not Android executions.

## Workloads and interpretation

Each timings cell records three runs of one deterministic trace, after an untimed warmup in the same process. One process per version per pair; alternate old/new then new/old, Linux thread CPU clock, fixed affinity. Percentages are the median of within-pair percentage changes (not ratio of aggregate medians). An additional, separate instrumented binary counts *range entries visited*, including setup; it does not time those atomic counters. Each case checks returned-address digest equality, but the bitmap oracle is the stronger correctness check.

- **repeated_miss256**: 256 one-unit holes, 20,000 requests for 2–11 units, no releases. Synthetic high-benefit extreme; not an FPS speedup.
- **last_fit256**: same fragmentation but a tail always satisfies the request; successful searches traverse 256 small holes. No skip expected.
- **dense_first_fit**: 120,000 successful first-hit allocate/release pairs on a single page. Measures the guard and updates without misses.
- **stream_churn**: 20 pages of 512 grains, 28,000 allocation/release events, 58% chance of attempting allocation, lengths 1–48; failures fall through to later pages. No page growth, trim or actual GPU buffers.
- **batch_and_descend**: 250 new fragmented pages released in bulk followed by descending miss requests (64 down to 2): deliberately defeats the learned threshold.
- **empty_page_miss**: 300,000 small misses against a zero-entry map; old code already examines zero range entries per miss.

See `results/summary.json`, `paired.csv` and `visits.json` (under `results/`), not just best-case numbers. This is host CPU work, not queue or draw time. Gate any integration on real terrain allocation traces, full-engine test suite and Android ARM64 frame-time/PSS measurements.
