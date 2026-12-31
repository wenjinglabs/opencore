# Real section-padding edge reads (isolated evaluation)

**Target:** Starling `97dd36553a67cbd7af3038603464f7725b9efaa0`, not current upstream. Patch only `crates/horizon-client-render/src/mesher.rs` (Git blob `9c87aecdaed8b44b4f7e5f913294019a64f7a120` → `caeadad09079723b769e2595a7cfe124b92679ec`). See the historical MIT notice and the pinned third-party notices in the preparation step. No base engine, standalone game, assets, libraries or compiled APK are distributed here.

### Why this path

The mesher already exits immediately for a uniform-air section (while preserving section mod geometry). A hidden solid block may still be an emitter or block entity, so skipping all hidden blocks is incorrect. Instead this patch changes preparation of the exact 20×20×20 array consumed by geometry/light/leaf/visibility logic.

With a neighbour missing, vanilla-style boundary sampling here extends the centre column's block/light values, not generic air. Upstream looked up the centre section twice for each fallback cell; adjacent west/east cells sampled the identical clamped position. Reuse the centre section/outside-light result already computed for the current world height. In a missing 16-wide north/south row, decode a contiguous run; in an absent west/east side read the single clamped value and broadcast it. When the centre is outside the world, return its precise air/light pair (dark below, sky above); when the centre is entirely absent, preserve explicit `0xF0` fallback. No change to the state/lighting representation, hidden blocks, mod remapping, shape generation or quality settings.

In an isolated interior section there are 2,880 fallback cells. The prior loop semantically calls `Chunk::get` and `Chunk::light` 2,880 times each; the new fallback does not look up height at all (the shared `sources` table still does), and reads at most 2,080 individual block/light pairs or equivalent contiguous-run cells. This is a source-level count, not measured instruction retirement.

### Results

Full pinned `Padded::fill`, `fill_run`, `PalettedContainer`, storage, and underlying chunk/section/light accessor bodies, paired against a raw-data scalar oracle. The harness stubs only unrelated chunk/section fields and exposes scratch through a wrapper; neither whole-engine timing nor a mesh geometry benchmark. All 7,680 cases passed both arms: all 512 neighbour masks, all three section heights, and five uniform/list/global/mixed fixtures covering all light encodings. This compares every cell's full state ID + packed sky/block light (61,440,000 cells per implementation) and both arms' 4,096 centre scratch IDs.

On Dot cloud x86_64, Rust 1.97.0, generic CPU, opt 3, per-thread CPU clock, twelve paired alternating batches of 2,048 fills after two warm-ups per fixture, pinned to vCPU 4. For mixed palette/light (family 4), median paired CPU change:

| Neighbours | Baseline / candidate median µs per fill | Paired change | Candidate wins |
|---|---:|---:|---:|
| None (only centre loaded) | 40.58 / 16.77 | −57.1% | 12/12 |
| Only west missing | 68.68 / 32.05 | −31.6% | 11/12 |
| North/south rows missing | 32.61 / 19.04 | −41.2% | 11/12 |
| Four corners missing | 22.29 / 20.27 | −12.1% | 11/12 |
| All present (control) | 18.07 / 17.01 | −8.4% | 8/12 |

Ratios are medians of paired B/A changes, not ratios of separate medians. In the same long run the all-present global palette control was +0.92% (5/12 wins). Short control batches were noisy (including +18.1% in the pinned mixed control); **do not claim all-present speedups or promote a default until phone mixed/loaded controls are repeated**. Both versions had zero allocations and reallocations over 1,536 warmed fills, counted separately from timing. Scratch payload is unchanged (40,000 B for 8,000 IDs + light, plus the existing 16,384 B centre buffer); no peak RSS/physical RAM, game P99, FPS, power or phone thermal measurement. Android AArch64 object compilation passed; no link/run on device.

### Reproduce (Linux x86_64; no Cargo or game assets)

Set `RUSTC` to the pinned host compiler. From this directory:

```sh
python3 prepare.py --fetch --source-dir inputs --out-dir build
# For offline reproduction, prepopulate six exact text files in inputs/ and omit --fetch.
"$RUSTC" --edition=2024 -Copt-level=3 -Ctarget-cpu=generic build/probe.rs -o build/probe
build/probe
"$RUSTC" --edition=2024 -Copt-level=3 -Ctarget-cpu=generic --cfg long_samples build/probe.rs -o build/probe-long
taskset -c 4 build/probe-long --bench > rerun.csv  # use an allowed CPU
python3 summarize.py rerun.csv
"$RUSTC" --edition=2024 -Copt-level=3 --cfg alloc_probe build/probe.rs -o build/count
build/count --alloc
"$RUSTC" --edition=2024 -Copt-level=3 --target aarch64-linux-android --emit=obj build/probe.rs -o build/aarch64.o
```

`samples-long.csv` is the primary host run. `samples.csv` and `samples-pinned.csv` are shorter 96-fill runs (unbound, then pinned), included for transparency. The vCPU distribution was noisy; do not compare medians across scenes. APK integration, full render parity and on-phone A/B are still gates.
