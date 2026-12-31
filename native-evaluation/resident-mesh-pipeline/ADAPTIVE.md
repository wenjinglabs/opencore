# Optional exact two-touch resident mesh admission + byte-capped LRU

This is a source-only **derived geometry cache** experiment on the same
original typed resident payload owner and limited opaque-cube section mesh.
It is not a complete Minecraft renderer, does not change device defaults,
does not evict world payloads, and never acknowledges dirty saves. The
current renderer/APK, bounded payload owner's policy, and previous exact
unlimited-cache comparison remain unchanged.

## Contracts

- `pipeline::adaptive::Adaptive::new(radius,Mode,Limits,Policy)` and
  `get(&owner,key)` share the existing exact v1 adapter, fixed scratch
  preflight and geometry builder. Same full signature on a hit, same
  missing/unsupported/scratch error when rebuilding, same deferred unknown
  seam masks; output borrow is tied to both the immutable owner and mutable
  cache. `direct` is an explicit exact no-admission fallback.
- `Policy::TwoTouch`: only after **two successful requests for the same
  current signature** may retain the derived mesh. A compact exact
  ten-u64 center and four horizontal-neighbor generation/revision pairs
  are valid because an owner has unique nonzero loaded generations,
  the neighbor key is determined by the center coordinate, and Y neighbors
  are absent in this single-layer owner. Different owner instance clears
  all observations. A miss never returns data from the observation. An
  actual cache hit still checks the complete old/current Signature.
- `Policy::Eager`: identical cap, representation and LRU but retain on
  first successful build whenever a single entry fits. Useful same-budget
  comparison, not a universal recommendation. Both policies build at most
  once per request; budget too small, first touch or no tracking returns
  the scratch result without a second build/copy.
- On owner instance/epoch changes prune stale **cached** signatures
  (center and relevant presence/revisions of neighbors). Exact seen
  observations are checked against the fresh signature when queried; never
  serve geometry. Owner shape mismatch, missing cell or unsupported
  material rejects before any stale output. Pin/save-only changes retain
  exact geometry by signature. Epoch/signature invalidation precedes
  output; a caller-held borrow prevents concurrent owner mutation.
- Cache hits promote a bounded u16-indexed doubly linked MRU/LRU list.
  Budget admission first preflights an individual entry, then evicts
  valid oldest *derived* entries until it fits, then allocates the
  candidate. Evicting clears that slot's observation to require fresh
  reuse proof. No whole-world eviction, no asynchronous work/IO.
- Byte cap includes fixed slot backing, separately boxed full Cached
  records (including complete Signature and deferred arrays) and boxed
  exact quad slices. No temporary second cached mesh is allocated before
  eviction makes room. Fixed reusable scratch is measured separately;
  if tracking metadata cannot fit a tiny budget the instance uses zero
  slot backing and direct-only output. Bounds are logical requested/backing
  bytes, not actual allocator overhead, process RSS, GPU memory or a
  fallible allocation guarantee.

## Evidence and reproduction

```sh
rustc --edition=2024 -O --test pipeline.rs -o /tmp/resident-mesh-tests
/tmp/resident-mesh-tests --test-threads=1
rustc --edition=2024 -O adaptive_probe.rs -o /tmp/resident-mesh-adaptive
taskset -c 6 /tmp/resident-mesh-adaptive > adaptive-results/host-paired.csv
python3 summarize_adaptive.py
rustc --edition=2024 -O --target aarch64-linux-android --emit=obj adaptive_probe.rs -o /tmp/resident-mesh-adaptive-aarch64.o
```

26 tests pass including previous independent core/mesh tests plus directed
LRU promotion/eviction, re-observation, instance reset, tiny/no metadata,
oversized entry and unsupported state, seam edit/pin/save/move parity.
ARM64 Android object compiled, not linked or executed.

Synthetic supported cube workload inspired by the anonymized normal-world
section-class counts (135/216 air, 63/216 mixed, 18/216 other); it does not
contain real game data. Same typed payload owner and source codec on every
path. Unit meshes only, same scratch. Prewarm all with one identical scan.
Each timed group executes all four paths in balanced orders (12 groups,
each path 3 times at each position), including exact owner movement,
seam mutations where specified, and the same geometry requests. Six traces
(stationary, small shift, high overlap, seam edit, teleport, mixed
stationary/shift/teleport); each measured at 128/256/512 KiB cap.
Old direct and legacy unlimited cache are comparators at their original
32 MiB cache cap, not subject to these smaller caps. Eager and two-touch
share the small cap. Old direct internal counters are not instrumented
(raw CSV zeros), **not zero builds**. All counts include warm-up except
request/load/quads/deferred counts which are timed workload only.
For each trace/cap/path a separate untimed validation compares **every
quad, deferred mask and signature on every request** against the direct
path and records full trace digest. Timed paths match request counts,
sampled first/last quad/deferred digest and final full digest; the timing
loop intentionally does not fully hash every quad. Report exact logical
retained and peak cache, fixed scratch and payload owner bytes. Linux
thread CPU and monotonic wall, per-run cycle p95 nearest rank. The
paired P95 of 12 runs is the worst observed ratio, not a device frame P95
or stable statistical tail. No GPU/render/presentation/phone/battery or
gameplay claim.

Raw paired inputs and reproducible results: [adaptive-results](adaptive-results).

## Results and decision

All 18 case/cap configurations, 864 timed runs and 216 matched four-way
groups completed with exact verification. Both independent and integrated
oracles passed. A separate reviewer exercised 3,584 actual-owner requests
over 28 policy/mode/cap combinations, 12,431,132 exact expanded known
faces and deferred/winding checks, and independently matched admission,
LRU, invalidation, hit/miss and bound accounting. No production default.

Selected **512 KiB** results (paired median thread CPU delta; A=old
direct, B=legacy unlimited, C=eager budget, D=two-touch budget):

| Trace | D vs A | D vs C | D vs A wins | D retained / peak derived bytes | B retained derived bytes | D hits |
|---|---:|---:|---:|---:|---:|---:|
| Stationary r2 | −93.32% | +4196.20% | 12/12 | 317120 / 317120 | 314720 | 425 |
| Small shift r1 | +0.73% | −5.53% | 5/12 | 864 / 864 | 104696 | 0 |
| High overlap r3 | −58.67% | −42.00% | 12/12 | 460376 / 460376 | 751128 | 420 |
| Seam edit r3 | −49.82% | −50.75% | 12/12 | 505912 / 507448 | 751128 | 444 |
| Teleport r2 | +0.10% | +4.80% | 6/12 | 2400 / 2400 | 310992 | 0 |
| Mixed r3 | −25.80% | −22.31% | 11/12 | 502040 / 523880 | 751128 | 337 |

All derived bytes are separate from identical 217280-byte fixed scratch
and unchanged resident payload bytes (r1 73728, r2 204800, r3 401408);
do not report metadata-only savings as total memory/RSS savings.
At 128 KiB cap mixed median regressed +4.19% vs direct (5/12 wins),
at 256 KiB mixed was −11.25% (10/12), and even at 512 KiB its worst
observed paired CPU ratio was **+18.79%**. At 512 KiB high overlap and
seam edit worst observed ratios were −44.65% and −43.87% and paired median
per-cycle CPU P95 changes −22.57% and −19.22%. Small shift/teleport admit
no geometry at any cap, but timing differences are noisy and not robust
speedups. Stationary 256 KiB two-touch improves on direct (−59.39%) and
equal-budget eager thrashing (−62.71%). When all stationary meshes fit
512 KiB, both eager/unlimited are already warm after the same one-scan
setup; two-touch pays one additional measured rebuild scan and loses
heavily to those two caches. That is the deliberate cold-admission
trade-off. Legacy unlimited/direct remain valid options; no inferred
universal threshold/adaptive default and no promise of an optimal
on-device selection without actual renderer and phone traces.

The legacy comparison's archived source input digest identifies the
original pipeline at the prior 7b645ed baseline; this experiment adds
only the optional child-module declaration to that file. Exact new
inputs and raw values are in adaptive-results/source-inputs.sha256,
host-paired.csv and summary.json. No raw world, compiled object(s) or
private user records included.
