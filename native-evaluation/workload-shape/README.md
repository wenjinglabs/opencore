# Shared anonymous natural-section synthetic workload

This small independent generator standardizes future storage, residency,
decode and mesh input benchmarks. It uses **only** two anonymous
cardinality histograms and the restart-only dominant-state-count
histogram from [the authorized closed normal-world aggregate](../mc-headless/qa/NORMAL-WORLD-WORKLOAD.md).
It does not read or reconstruct the world, original seed, positions,
palette identities, section correlations, texture/geometry or raw file
data. All labels are **synthetic local indexes**, never actual registry
IDs or air/solid semantics.

- `InitialBalanced`: exact initial cardinality histogram, deliberately
  balanced synthetic counts; initial real dominant counts weren't
  recorded and are **not inferred**.
- `RestartDominant`: exact restart marginal cardinality histogram and
  dominant-count buckets, independent deterministic synthetic permutation;
  the joint distribution isn't available. Choose a feasible synthetic
  count in each bucket; remainder balanced across other live labels.
- `Shuffled` vs `RunGrouped`: same per-section cardinality, dominant count,
  exact label multiset and section order for the same shape + seed, with
  independent deterministic spatial RNG. Only synthetic layout differs;
  neither models actual Minecraft spatial correlations.

All 216 sections × 4,096 cells, 135 uniform/81 mixed; seed is a local
benchmark knob, not a world seed. Consumers must explicitly map local
labels into their own known synthetic registry and semantics before
measuring; never interpret zero as air without that mapping.
No generated arrays or official materials committed. Generation outside
timed regions, test identical input digests and use same shape/layout/
seed when comparing algorithms. Publish benchmark cases and where
shape, layout, materials or access patterns differ; do not pool them.

Tests generate both shape and layout variants over five seeds; every
per-section label count and dominant count exact, aggregate histograms
equal documented source; determinism and equal paired-layout value
multisets verified. Rust1.97 host pass; no output artifact, APK,
on-device or real-world generation/performance claim.

    rustc --edition=2021 -O -Dwarnings --test profile.rs -o /tmp/workload-test
    /tmp/workload-test

Consumers may include this original source directly. It does not change
prior benchmark definitions or historical results.
