# Bounded resident palette construction (source-only offline experiment)

Baseline: Starling MIT commit `97dd36553a67cbd7af3038603464f7725b9efaa0`; only `crates/horizon-core/src/{paletted,storage}.rs` plus the two notices. This is a CPU-side synthetic Rust component; no client, game asset, real map, mobile device, GPU or Java mod was run. No website, app, or external infrastructure deployment.

## Changes

A homogeneous section returns immediately. Otherwise, retain any verified multi-cell prefix as ID zero. Use one byte per provisional resident palette index (at most 256 block states or eight biomes). The ninth biome or 257th block state is a proof that the representation is global: stop collecting ids, clear any touched dense lookup entries, and feed original values directly into unchanged `pack_words`. A partially-filled local section is encoded one word per chunk, folding its *known in-range* indices in reverse. Do not use this fold on raw global values: the pinned writer preserves unusual spill bits on over-wide registry values. Save-time `palette_ids` is byte-for-byte unchanged and still gathers all distinct values in first-occurrence order. The preexisting dense eligibility test can still look at the entire slice; this is **not** a promise to read only 9 or 257 cells, nor a cap on retained dense TLS.

To isolate incremental benefit, the repeat harness optionally uses the independent previous prefix-only candidate as the comparator. Do not add the prefix-only gain to any numbers for this combined candidate.

## Reproduction and metrics

Run `RUSTC=/path/to/rustc CPU=0 ./reproduce.sh` on 64-bit Linux (choose an available CPU). No Cargo dependencies or network needed. Without a vendored upstream, copy the two pinned modules to `paletted.rs.orig`/`storage.rs.orig` and apply `global.patch` to produce `paletted.rs`. For the optional comparison, copy the previously prepared `../prefix-candidate/paletted.rs` into `prefix.rs`. Data and probe code use no game assets. The original files and patch products in this directory accompany the test solely under the two notices.

Measurement machine: Linux x86_64, rustc 1.97.0 (2d8144b78), LLVM 22.1.6, opt-level=3, codegen-units=1, default target CPU; no PGO or profile instrumentation. One process, one native thread, same fixtures for both implementations. Each of 15 pairs per workload alternates baseline-first/candidate-first. Time measures build + drop, one representative cell/width read and common loop; the checksum must agree every time. CPU is Linux CLOCK_THREAD_CPUTIME_ID, wall is Instant, captured over the same trial. Initial 264 block/8192 biome builds per sample pinned to CPU 6; repeat 960 block/32768 biome builds per sample pinned to CPU 6. Unequal workload weighting between microcohorts and an actual game. Per-pair percent is median(candidate/base - 1); medians of absolute times can produce a slightly different ratio. Shared cloud clocks and scheduler are noisy; no confidence interval or significance claim.

`time.csv`, `repeat.csv`, `prefix.csv`: cohort,pair,builds,base_cpu_ns,new_cpu_ns,base_wall_ns,new_wall_ns. In `alloc.csv` (separate binary, warmed TLS; heap accounting never enabled during timing): cohort,builds,base_calls,base_total_requested_B,base_peak_live_requested_B,candidate_calls,candidate_total_requested_B,candidate_peak_live_requested_B. Peak includes result + any surviving temporary requests during the build; temporary vecs may drop before resident allocation. Mixed: 11 round-robin fixtures for initial microprobe; 15 for repeat. Peak is NOT additive over builds. Reallocation is old logical request replaced by new request; no possible realloc-copy overlap, allocator metadata/arena, input buffer, TLS retained before measurement, thread stack, process RSS/PSS or GPU accounting.

`paletted.rs.orig` SHA256: 23c7eebd1796b7255ba56d895341b9de62314f4fe6bb9838e42091a24597fbfc
`storage.rs.orig` SHA256: 09f4ea9622d422285f430dc45ab81213cf2f8c3655df7d7f5d324095c0353b28
`paletted.rs` SHA256: c210feed7461f2a05e3bc1db62df4fea947584e0518b7549883ceca1785fbad1
`global.patch` SHA256: 94ca088f19d94004d72e5ce72841393d092dd5a58ebfecc0d92cd1da6d478a7c


## Saved path and isolation

In development, a shared generic builder changed the machine-code path for canonical saves: one run with 4096 distinct cells reported +15.6% CPU. That proposal was rejected. The included revision keeps the pinned saved builder intact and confines new code to resident construction. `check_scope.py` verifies that removing the resident-only helper and substituting the original `from_values` restores the *whole* original module byte for byte, not just selected signatures.

`direct_ops.rs` is a standalone save-only guardrail. For this final source SHA, two runs on CPU 7 found +1.0% / −13.6% paired median save CPU at 4096 distinct cells; local-16 saves measured +17.0% / +5.7%, local-2 +1.8% / +14.0%. There is **no** general save-speed claim: these small shared-host test runs can vary despite the exact same saved algorithm. The 264-save probe tests identical canonical contents before timing. Keep real-device autosave and code-size/CPU tests as gates before promotion. A host ELF or Android 64-bit relocatable object is not an Android app or proof of game/renderer performance.

Across 15 equal-weight input families in the extended constructor probe, median paired CPU changed −48.2% relative to original and −40.7% compared with the previously prepared prefix-only revision, each 15/15 faster pairs. Do not add these numbers together. All-uniform alone was −73.1% vs original but +16.3% vs prefix-only (4/15 faster); mixed workload synthetic, not measured use proportions. In original-vs-final late257 (cycling all 256 old values until the last cell introduces a 257th), change was −1.6%, 8/15 faster. First probe and repeat differ in mix and sample batching; do not average ratios from different cohorts.
