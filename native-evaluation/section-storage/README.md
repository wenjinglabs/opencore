# E2 — Adaptive 16³ state-section storage (isolated experiment)

**Decision: not a production default.** This is a reversible proof of storage
correctness and a measurement of memory/CPU tradeoffs, not a new game storage
format, Minecraft compatibility claim, or phone FPS result. It neither reads nor
includes actual Minecraft world data. The synthetic sparse-3 fixture uses only
the aggregate distribution 4,087/8/1 of the previously observed private section,
with unrelated positions and opaque numeric IDs.

## Representation and semantics

A section holds 4,096 exact opaque u32 StateIds in x-fastest, then z, then y
order. No ID is interpreted as air or narrowed. A future registry adapter would
have to validate IDs; the current separate 72-state registry uses a checked
u8 newtype and is **not changed** or called by this experiment.

- Uniform: no backing array until the first different edit.
- Packed: 1/2/4/8-bit lanes (divisors of 64, never cross a word), local palette
  capped at 64 identities, exact occurrence counts; extinct entries are reused.
  Width changes allocate explicitly; the 65th live state switches to dense.
- Dense: direct 4,096 × 32-bit IDs. An explicit hot pin followed by one
  dense_cells_mut borrow permits a direct batch without per-cell enum dispatch.
  Same-value direct stores can physically occur without a logical change;
  integration must implement world dirty/revision hooks before use.
- Explicit cold-boundary compaction only, ≤16 states and ≥25% backing-capacity
  reduction, so frequent edits don't keep promoting/demoting. Packed decode
  uses one loop over words; ≥7/8 dominant values take an exact fill + differing
  lanes path. Caller owns a dense decode buffer.
- No disk/network serialization is added. Logical-copy/reconstruct parity is
  tested, not advertised as VXL1 or Anvil compatibility.

## Memory

Numbers are Rust-owned backing capacities in bytes, **not RSS**, GPU memory,
allocator block sizes, stack, page residency, registry memory or full process
memory. Both simultaneously owned old/new backing arrays are accounted for
during a transition before the old one is dropped. Object fields and caller's
16,384-byte dense decode buffer are separate; cold compaction uses another
fixed 16 KiB stack array and a 512-byte palette plan (plus metadata). Creation
also uses a stack palette plan. A hot pin temporarily needs both representations.

| Case | Equal-width dense u32 | Adaptive packed/uniform | Current subset dense u8 |
| --- | ---: | ---: | ---: |
| Uniform | 16384 | 0 | 4096 |
| Sparse 3 states | 16384 | 1056 | 4096 |
| 16 states | 16384 | 2176 | 4096 |
| 64 states | 16384 | 4608 | 4096 |
| 65+ states | 16384 | 16384 | 4096, only when IDs fit u8 |

3-state saving is 93.55% against an equal **u32** representation but only
74.22% against the actual fixed-u8 subset. 64-state capacity is 12.5% **larger**
than narrow u8; dense fallback is 4× that subset. Uniform backing 0 does not mean
the whole object has zero size. Promotion 64→65 states observed 20,992 B
(4,608 old +16,384 new), then 16,384 B retained.

## Correctness and host evidence

Seven tests: all 4,096 entries compared to a dense oracle after 9,800 mixed
mutation steps, exact widths and dense promotion, extinct-slot churn 10,000
times, cross-word/all-grid coordinate ordering, u32 extremes, copy/reconstruct,
direct pinned mutation, dominant nonzero-index and cold hysteresis. ARM64
Android target compiles to an ELF AArch64 relocatable object; **not run on ARM**.

host-final.csv has 162 host samples across 9 cases, 18 paired A/B/C groups per
case, 6 balanced permutations ×3. All full final arrays and operation digests
agree. Rust 1.97.0, optimized, codegen-units=1, Linux x86_64 CPU4 (Intel Xeon
Platinum 8573C), thread CPU and wall clocks measured. Construction and explicit
pin outside timed hot operations; C pin CPU reported separately. Cold case
includes compaction; burst includes real promotions. Copy workloads include
1,024 whole materializations (black-box output); get 262,144 precomputed
positions; two set cases 65,536 writes; edit+scan 512 full materializations;
burst/cold 4,096 writes. No measurement of frame time or energy. Very short or
noisy cloud samples, especially promotions/P95, are diagnostics only.

A = equal-width u32 dense; B = adaptive; C = explicitly pinned dense, one
borrow for batch. Median paired changes, **positive slower**:

| Case | B vs A | C vs A |
| --- | ---: | ---: |
| Uniform copy | +59.8% | +13.7% |
| Sparse3 copy | +190.6% | -17.1% |
| Sparse3 random get | +21.0% | +8.8% |
| Sparse3 edit+copy | +669.1% | -0.7% |
| Random16 writes | +642.7% | +6.8% |
| Random64 writes | +3780.1% | +9.7% |
| Dense4096 get | +1.0% | -4.8% |
| Promotion burst | +1136.0% | +2.5% |
| Cold recompact | +555.5% | +346.2% |

The sparse fast path shortened decoding relative to exploratory implementation
but B remains slower than dense in hot work; C does not pass the strict universal
non-regression gate either. Median C preparation was ~0.9–1.3 µs for sparse3 in
this host experiment (one short operation, noisy). No recommendation to use B
for rendering or simulation loops. The limited conclusion is **cold section
memory representation merits further work only if materialized once at
working-set boundaries**, with explicit budgets and no implicit policy change.

host-u8.csv is an additional **72-state-subset only** A/B on the synthetic
three-state input (IDs 0,1,2; same semantics). Both arms return u32 values or
materialize the same u32 output; dense-u8 expands bytes whereas Packed outputs
already use u32. 18 alternating AB/BA pairs. Materialize to u32 median paired
-56.9% (packed wins 10/18, large outliers), random get +27.8% (wins 5/18).
No claim of speedup for the existing direct-u8 renderer: its native copy to u8
is not measured, and it does not require expansion. Dense-u8 4,096 B vs packed
1,056 B here. Bench uses an equivalent narrow array, not actual registry code.
Both representations allocated outside timing for this separate narrow
probe; reported capacity is the selected arm, not combined process memory.

Run from this directory:

    RUSTC=/absolute/path/to/rustc CPU=4 ./run.sh
    RUSTC=/absolute/path/to/rustc
    "$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 narrow_probe.rs -o /tmp/section-u8
    taskset -c 4 /tmp/section-u8

Use python3 summarize.py host-final.csv for medians, paired deltas, wins and
diagnostic p95. No private fixture required; all synthetic.

## Primary references and limitations

- [Minestom Palette API](https://javadoc.minestom.net/net.minestom.server/net/minestom/server/instance/palette/Palette.html):
  distinguishes single value, indirect palette, and direct storage. This
  independent implementation follows that design principle, not its code.
- [Museth, VDB: High-resolution sparse volumes with dynamic topology (2013)](https://ken.museth.org/Publications_files/Museth_TOG13.pdf):
  sparse hierarchical storage with cache-friendly leaf access. Our experiment
  is a fixed mutable leaf only, not VDB or an octree.
- [Android memory locality guidance](https://developer.android.com/topic/performance/memory/guide/locality):
  sequential memory access and measurement of cache costs motivate separate
  hot scan and random read experiments. The x86 results are not Android results.

No third-party code, game assets, actual saved section, proprietary binaries,
or externally fetched inputs are included.

Independent external reference check (separate implementation/oracle):
`rustc --edition=2024 -Awarnings -Copt-level=3 -Coverflow-checks=yes independent_oracle.rs -o /tmp/section-storage-independent`;
`/tmp/section-storage-independent` verified 411,525,120 exact copy/index/xyz
cell checks, including dominant-slot transitions, threshold edge cases,
extinct palette slot churn, randomized mutations and explicit hot/cold
transition invariants. Root reran it and all seven unit tests against the frozen
source. This checks storage, not gameplay or persistence.
