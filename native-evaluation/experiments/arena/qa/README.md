# Independent CPU-side replay of terrain arena allocation

These tests compile selected functions from the **exact supplied Rust sources**, not a translation of the growth decision. They compare three candidates **separately** to upstream commit `97dd36553a67cbd7af3038603464f7725b9efaa0`, renderer `crates/horizon-client-render/src/gfx/arena.rs`, SHA-256 `347cb49837831c0ff1b62d3fc4d76aa3069144ac3ec945c906598aca6c284d47`. Supply that source and the patched copies from the enclosing experiment; no entire upstream source is included here.

Offline, with Python 3 and rustc (tested rustc 1.97.0, native Linux x86-64):

```sh
python3 replay.py /path/to/original/arena.rs /path/to/growth/arena.rs \
  --candidate-sha a4e83f80aedfa959de9973e6770a7b62813288f14eb8cc53f2bf1914d908ade0 > /tmp/growth.csv
cmp raw.csv /tmp/growth.csv
python3 freelist_qa.py /path/to/original/arena.rs /path/to/free-list/arena.rs > /tmp/free-list.csv
cmp freelist.csv /tmp/free-list.csv
```

Both scripts accept `--rustc /path/to/rustc`. This is an offline functional test, not a GPU benchmark. The runner builds temporary host binaries, omits upstream test modules, and uses no crate downloads or game assets.

## What runs and what is simulated

The probe extracts upstream `FreeList`, `Page` and `Arena` declarations, plus verbatim allocation, growth, source-buffer, release, trim, prewarm, cap and spare methods (see the named list in `replay.py`). A small CPU device substitutes logical buffers and injectable allocation failures. It stores a distinct object number in every allocated, 256-vertex grain and immediately replays command-ordered copies between virtual handles. The **caller-side bitmap oracle** reconstructs occupied/free grains from the returned handles, independently scans for first fit before allocation, compares the oldest viable page and start where applicable, and verifies every live grain’s identity and the exact complement of the source free lists at each tick. Sidecars are checked where present on non-faulting traces. There is no real game, mesh generation, GPU, or full renderer build.

The model uses stride 32 and an explicit regular-page ceiling of 32 MiB with device page limit 256 MiB. This emulates the **policy configuration** of 64-bit Android; it does not run Android code or measure an Android memory allocator. `allocs` counts successful logical section allocations, not physical allocation calls. `copies_B` sums the command copy lengths for grown geometry and optional sidecar buffers. `peak_live_B` samples only live page capacities. `peak_with_refs_B` additionally tracks simulated virtual buffers including any spare, geometry routed by trim to a four-frame retirement queue, held command references, and old/new overlap. Commands are held for two simulated frames on submission; those assumptions are explicit and not a driver lifetime guarantee. Old and new may overlap transiently even though the CPU mock executes copies synchronously. These sizes are not physical VRAM, host RSS, process PSS, frame time or bandwidth. No real spill-to-host allocation, source-identity recovery after a failed grow sidecar, fence timing or shader rendering is simulated. Faults are imposed at the logical creation API, not exact wgpu allocator behavior.

## Grow-or-open result: 38 matched scenarios

14 focused cases and three cohorts of eight deterministic seeds. Each seed/cohort has 200 scripted arrival/remesh ticks, 4–9 incoming sections per tick, a rolling 96-object live window, replacement before old release every third tick, and optional large arrivals or full unload. In the periodic-teleport cohort the model also finishes a tick for every batch unload. These traces are synthetic **probes**, not recorded Minecraft player sessions. Each policy performed 32,895 stream allocations plus 31 directed allocations. The outputs had equal live-object/length digests in every pair. No payload, first-fit or free-space mismatch.

| Probe | Original | Growth candidate |
|---|---:|---:|
| Full 24 MiB page, next request 10 MiB: encoded geometry copy | 24 MiB | 0 |
| Same case, with a source sidecar: encoded total copy | 25.5 MiB | 0 |
| 24 MiB page with 2 MiB free tail, 10 MiB exact-fit request: geometry copy | 24 MiB | 24 MiB |
| Full 24 MiB page, then 32 MiB, then 8 MiB: final pages / geometry capacity | 2 / 64 MiB | 3 / 88 MiB |
| That last trace, peak including our simulated in-flight references | 88 MiB | 88 MiB |

The future-layout counterexample matters: the original eager grow had created a residual 8 MiB hole that serves the future request. Skipping that copy loses the hole. In the final trace the candidate saves one 24 MiB copy but holds **24 MiB more geometry capacity** at the end. It is not a universal allocator improvement.

- In **8/8 regular flight and 8/8 mixed remesh** traces, all recorded counters remained identical.
- In the **8 teleport traces**, total copy bytes fell in 4, and stayed equal in 4. Across-seed medians were 224.46 → 210.31 MiB (medians of totals, not the median paired saving). With our retirement/overlap model, 7 seeds had the same peak and one fell by 34 MiB. Do not substitute a difference of group medians for a typical paired result.
- Additional probes cover an interior (not tail) free range, grain rounding, zero request, request larger than the growth or device limit, closing exclusion, spare-slot reuse, source allocation failure or device storage cap, two creation failures with exact-size page fallback, and all three eligible creation attempts failing without changing live handles.

**Recommendation:** retain this as a separately selectable evaluation patch until representative Android traces establish utility. Measure request-size/upper-limit distribution and both steady capacity and copy burden before enabling. Reporting only “copies avoided” hides the demonstrated counterexample.

## Free-list bound result, separate candidate

The second runner requires SHA-256 `559e51e8ffbe442a4a645126eeac3094e99c78fb843afcd2936e165a0fd36b98`. It repeats the 38 whole-arena probes, adds partial-release sizes 63/64/65/96/127 around the bulk-merge crossover, and six 8,192-step `FreeList` mutation streams, comparing every returned allocation to a separate bitmap first-fit oracle. These streams include oversized and maximal-length queries, repeated misses, successful splits and merged releases. Directed probes learn a miss bound, coalesce adjacent frees and immediately allocate from the newly formed hole. All 49 rows must match baseline exactly, including copy bytes, logical page capacities, object digest, virtual allocations and fault counts. For the six stand-alone bitmap rows, the fake world is not used: `allocs` is the number of successful bitmap operations and geometry metrics carry no meaning. This checks allocation semantics, not CPU speed.

## Opt-in spare-pressure result, separate candidate

`python3 spare_qa.py /path/to/original/arena.rs /path/to/spare/arena.rs > /tmp/spare.csv`, then `cmp spare.csv /tmp/spare.csv`. Candidate SHA-256 `391c8805e4f42a1148a3f208c217d144fac64e0dd562023a83c225f9b9502897`. The 38 default traces require exact counter and digest parity. In four pressure-specific scenario rows, additional in-process assertions check that (1) a prewarmed 2 MiB buffer leaves the spare immediately but its virtual allocation remains held until the actual source `Graveyard` advances four times **and** its returned handle is dropped, (2) pressure never invalidates live allocations, (3) clearing pressure does not itself allocate, yet later prewarming and spare reuse work again, and (4) an originally ineligible arena stays ineligible. Pressure is scripted by this harness, not emitted by an actual OS event. A paused event loop is not necessarily advancing frames, and an external driver may retain further references after the final host release.
