# Backpressure fast path for light/mesh scheduler selection

**Scope:** a small, independent historical-source patch. When there is no room to submit a lighting or meshing job this tick, skip the read-only 3×3 readiness checks, distance calculation and temporary candidate pushes **only after** the live-state cleanup has happened. This is not a strict bound on all queued work, memory, or sections. It does not change generation, save jobs, upload budgets or the positive-room selection policy.

In the pinned `Streaming::complete_commit`, idle-room computation previously happened after scanning every dirty entry; `nearest_first(..., 0)` would discard all constructed candidates. The patch moves the same saturated-subtraction calculation before that stage's scan. The coordinator-owned counters used to calculate room are not mutated by the candidate scan. Dirty-light entries with missing columns are still collected and removed. Missing mesh columns are still purged, and out-of-view sections still move to the waiting set, irrespective of room. Waiting-area recovery before candidate selection stays in place. Positive-room readiness, ordered candidates, rebuilding from the current center, and submission are unchanged. The scratch vectors are explicitly cleared at the start in both versions. **Already allocated scratch capacity is not freed by this patch.**

The mesh calculation counts active sections and upload backlog, but upstream selection limits the number of *columns*, each of which may contain several dirty sections. This separate source issue and any fixes changing batches are outside the behavioral scope of this patch.

## Provenance and reproduction

Use only historical [starling-client/starling 97dd365](https://github.com/starling-client/starling/tree/97dd36553a67cbd7af3038603464f7725b9efaa0). The root MIT LICENSE is included and the complete fixed THIRD_PARTY_NOTICES.md is a required hash-checked input. The notice does not list the selected streaming stage loops or either helper as a special separate license; no inference is made about the rest of the engine or assets. No complete source module, assets or third-party game data ship here. The only required files, supplied together in a directory by basename:

- [streaming.rs](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/streaming.rs), Git blob b94b9394fddea3939e47d2e20ad72496a24339f6.
- [bounded.rs](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/streaming/bounded.rs), Git blob 0d7b89a4a8b099d5f06f9d04e9151f0e1d512142.
- [dynamic_emission.rs](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/streaming/dynamic_emission.rs), Git blob 8574becc67ba93c050816be39089d25aef28906a.
- [LICENSE](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/LICENSE) and [THIRD_PARTY_NOTICES.md](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/THIRD_PARTY_NOTICES.md).

On Linux x86-64, using Python 3, GNU patch and rustc 1.97, from this directory:

```sh
python3 run.py /path/to/pinned-inputs --output /tmp/stage-results --pairs 9
# To reproduce pinning, add --cpu N for an available CPU. With matching target std
# installed, --android-object compiles and checks an AArch64 ELF relocatable object.
```

The runner checks SHA-256 against **all five inputs**, the patch, and the reconstructed candidate. The stage loops, nearest-first selection and light readiness helper are taken from actual source, inside an original state/collections shim. Full worker submission, region creation, dynamic world generation, driver, render and gameplay are not executed. We substitute deterministic std hash maps, a square visibility fixture, synthetic section sets and inexpensive squared distance; the engine's full range logic, neighbor types and hashers have different costs. There are 30 independently initialized scenarios × 64 ticks; ordered selected light/mesh candidates, retained dirty columns and parked sections are hashed every tick. Saturation patterns include both stages saturated, open, alternating independently, each individually full, and a moving center with missing columns/neighbor state changes. Empty/positive-room currently preserve selection signature in these tests. These are not all possible engine states.

## Measurements

The 32×32 artificial dirty-column cohort uses 48 stage passes. Counts are built separately from optimized, uninstrumented CPU runs. Bytes are *capacity of the two candidate vectors only*, not the columns snapshot, region objects, process peak, GPU resources or physical memory. Inputs start with empty vectors. Mixed cohorts that later open can reach the original capacity; this is work avoidance, not eviction. Timed stages include mock bookkeeping and selected sorting, not game ticks or frame time. Repeated identical dirty cohorts model scheduler pressure rather than complete played sessions.

Raw counts, paired clock results, compiler information and differential checks are in `results/`. `p99_stage_cpu_ns` is a statistic of 48 *host stage CPU intervals*, not frame P99. No watts, energy per frame, driver residence, thermal performance, FPS or Android runtime results were obtained. Confirm equal game output and stale-job behavior on multiple real packs/devices, track producer/consumer backlog, resumed-work latency, capped/uncapped frame tails, power and whole-process memory before enabling in a product.

### Recorded run (Linux x86-64)

On 9 alternating process pairs (CPU 4), paired-median **stage thread CPU** changed by −87.70% for both stages saturated (9/9 faster), −52.23% alternating (9/9), −18.12% light-only saturation (8/9), −62.69% mesh-only saturation (9/9), −43.09% edge-state cohort (9/9). Open positive-room stages had identical counted operations; −5.90% timing (6/9 faster) is not evidence of faster algorithmic work in this case. At full saturation the 48-pass fixture avoided 49,152 light-ready calls, 97,488 distance calls and 437,064 each of lit and lighting mesh-neighbor membership checks. Two newly grown candidate-vector capacities fell from 40,960 to 0 B. Mixed/open cohorts can still retain 40,960 B. All 1,920 timed-independent differential ticks had equal aggregate digest 85f4df244ce8b254, and both compiled as Android AArch64 relocatable objects (not Android execution).
