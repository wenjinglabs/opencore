# Missing-edge hot/cold-path refinement: rejected

Fixed historical Starling MIT pin 97dd36553a67cbd7af3038603464f7725b9efaa0.
`previous.patch` is the prior inlined boundary sampling candidate; this cold-path experiment uses `#[cold] #[inline(never)]` on the exact same fallback logic to keep it out of the hot loaded-neighbour loop. Upstream mesher blob 9c87aecdaed8b44b4f7e5f913294019a64f7a120; previous caeadad09079723b769e2595a7cfe124b92679ec; cold 3996afe7fc5eba8b701f1261f183a132c891b0e8. `prepare.py` validates six exact upstream blobs (including license/notices), applies both patches independently, and extracts real `Padded::fill`, palette/light accessors; no whole engine build.

All three versions match independent raw block ID/light oracle on 7,680 cases, each with 8,000 cells (61,440,000 cells/arm). Original centre scratch is exactly unchanged. ARM64 Android object compile succeeds (not linked/run). No new buffers; no RAM/power/frame claims.

## Controlled ABC results (x86_64 cloud host)

Rotating all six ABC permutations, 3 warm-up then 12 measured triples/fixture, each containing 1,024 complete section padding fills. Linux thread CPU nanoseconds; pinned vCPU 6. A original, B prior inline patch, C cold-path helper. The 64-fill mixed schedule is 75% all-present masks (48), 12.5% one north missing (8), and 12.5% miscellaneous one west missing/four corners/isolated (4/2/2). It is a synthetic schedule, not observed player telemetry or gameplay. Includes uniform, global, mixed storage/layout families; top/bottom and internal section heights.

| Mixed storage fixture | B vs A paired median | C vs A paired median | C vs B paired median |
|---|---:|---:|---:|
| All neighbours loaded | +0.31% | +0.96% | −2.25% |
| 75% loaded mixed schedule | −15.40% | −7.39% | −0.70% |
| Only centre loaded | −55.75% | −37.32% | +33.59% |
| Only west absent | −18.30% | −10.89% | +12.75% |

Metrics are medians of within-triple ratios, not ratios of separate medians, hence they need not be transitive. In isolated uniform/global storage the new C is +45.49%/+30.84% slower than prior B, 0/12 wins each. Loaded-control performance gains are not robust. **Reject C; do not ship or promote it.** Prior B remains a plausible isolated candidate, with only 8/12 wins in the mixed-storage synthetic schedule (~15.4% paired median CPU reduction); Android true-device A/B and full render parity remain gates. No FPS, total memory, or power claims.

## Reproduce

From this directory, Rust 1.97.0 Linux x86_64 host:
```sh
python3 prepare.py --fetch --source-dir inputs --out-dir build
# Offline: provide six exact input text files and omit --fetch.
"$RUSTC" --edition=2024 -Copt-level=3 -Ctarget-cpu=generic build/probe.rs -o build/probe
build/probe
taskset -c 6 build/probe --bench > rerun.csv # choose an allowed vCPU
python3 summarize.py rerun.csv
"$RUSTC" --edition=2024 -Copt-level=3 --target aarch64-linux-android --emit=obj build/probe.rs -o build/aarch64.o
```
Primary raw run `samples-abc.csv` and paired summary `summary-abc.csv` included. Exact license text retained. No binaries or upstream game data.
