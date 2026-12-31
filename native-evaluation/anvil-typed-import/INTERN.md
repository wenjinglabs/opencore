# Shared exact canonical identity pool (read-only cold storage evaluation)

Additive source-only experiment on fully validated imported sections; not a
gameplay/owner/world migration or ATIS codec change, not an APK, no file
writes or raw actual data publication. Explicit **cold-memory vs hot-local**
policy, no automatic engine configuration or default integration.

## Exact immutable identities and staged memory

- Source ImportedSection remains sealed read-only canonical identity + local
  sorted palette + compact packed cells. Intern over exact binary canonical
  key bytes, not a hash, registry ID, name-only, or inferred property defaults.
  Compact source references (section/local u16) sort lexicographically on
  exact bytes; duplicate key entries across sections share a single global
  record. Unknown Minecraft/mod/other canonical states are never mapped to
  air, extensions or approximate states. The pinned builtin mapping is
  independently recomputed per distinct key and all source claims compared
  before successful shared construction. No collisions based on hash or TSV
  delimiters. Original source palette count, local sorted palette order,
  origin, local packed indices, coverage and both semantic fingerprints
  preserved. Section order also preserved. Duplicate origins rejected.
- Global pool sorted unique canonical arena plus bounded descriptors,
  contiguous local→pool map arena, one per-section map offset/count. Global
  pool of one identity uses implicit map zero bytes; ≤256 identities one
  byte/local entry; >256 up to 65,536 uses two bytes/local entry. Ordinal
  65,535 is a valid pool position, distinct from the internal unsupported
  builtin-mapping code. Diagnostic global ordinals are pool-scoped; no
  public arbitrary/cross-pool ordinal-to-state conversion; resolve local
  identity via its immutable SharedView. No per-cell replacement of source
  local bits or per-section map allocation.
- Bounded limits: max512 unique-origin sections, 262,144 local references,
  65,536 global identities, 16 MiB unique canonical byte pool, 64 MiB
  logical retained capacity, 96 MiB logical stage capacity. All configurable
  downward. Exact distinct count/key bytes measured before candidate arena
  allocation. All new buffers fallible reserved with checked logical
  precharge, observed capacity checked again. Scratch just counted
  section-prefix offsets and compact references; exact sort uses no hash map
  or extra heap. Original collection never changed until full candidate
  comparison and every map key/code validated. Then **move original packed
  Vecs** into preallocated shared sections, no duplicated cell buffer or
  fallible work after selection. Local original returned intact on no gain,
  reference/global/pool/resource budget/allocation fallback; invalid input
  bounds/config/duplicate origins/registry/forged mapping/insufficient
  baseline budget fail with original collection returned, not silently
  dropped.
- Compare both payload backing and total logical retained capacity including
  outer per-section descriptor Vec. Choose shared only when both strictly
  smaller (ColdMemory experimental mode). Explicit HotLocal mode keeps
  original compact local encoding without sorting/allocating a candidate,
  subject to same collection/baseline gates; measured hot scan is slower
  with shared indirection as detailed below. No automatic promotion or
  demotion. All representations immutable for gameplay purposes.

Measured logical capacities include owned key/record/index/map Vec capacities,
outer section descriptor Vec, scratch Vec capacities, simultaneous original
+ candidate backing before moves. Exclude allocator metadata/rounding
internals, fixed outer inline objects, stack, shared Builtins table, source
NBT/regions and other process memory. Stored capacity checked after
reservation; not a hard whole-process RSS limit. Baseline proof/benchmark
loads an independent comparison collection **after** candidate staging,
outside reported stage peak. No raw world or frame written.

## Tests and reproduction

```sh
cargo test --offline
cargo build --release --offline
target/release/anvil-intern-link-probe
target/release/anvil-intern-probe actual /private/closed/smoke-world > /private/aggregate.json
python3 -B qa/compare_intern_actual.py \
  --binary target/release/anvil-intern-probe \
  --closed-world-dir /private/closed/smoke-world \
  --native-aggregate /private/aggregate.json
taskset -c 6 target/release/anvil-intern-probe bench /private/closed/smoke-world
taskset -c 7 target/release/anvil-intern-probe bench /private/closed/smoke-world
```

Actual source is previously authorized closed 1.21.8 9-chunk
[normal-world fixture](../mc-headless/qa/NORMAL-WORLD-WORKLOAD.md).
Earlier independent ATIS proof already verified exact original canonical
typed cells. This native probe checks every source and candidate canonical
key, mapping, local index and semantic fingerprint; additional independent
Python compares every candidate cell/section to both earlier NBT parsers,
verifies global exact-key uniqueness and sorted ordinal, all local→global
mapping and section fingerprints; only aggregate counts returned. The
IWP1 private wire is for the local Python subprocess only, not a persistence
format: never publish raw keys/origins/indices/frame/digest. No source writes.

- Crate Rust tests 16/16 (4 new intern, 12 previous); independent Python
  actual wire proof. Synthetic identical keys including unsupported same
  name with distinct delimiter properties, weak same-sum collision keys,
  long common prefixes, exact mapping, every canonical cell and original
  packed buffer address; uniform/8-bit/16-bit map cases incl 256→257, true
  65,536 global identities and valid last ordinal 65,535, 65,537 global
  fallback; duplicate origins and forged mapping/fingerprint rejected with
  originals returned. Exact stage budget and one-byte-less fallback,
  partial scratch limit, pool/reference/global/baseline/config caps,
  no-gain disjoint/local and explicit HotLocal fallback. No proprietary
  source or raw fixture committed.
- Authored source-only synthetic full region→inflate→NBT→exact import→shared
  pool link probe runs on x86-64. ARM64 Android API29/Rust1.97/NDK r27c
  fully cross-linked (libz and four 0x4000-aligned PT_LOAD). This does not
  execute on ARM64 or demonstrate phone performance.

## Actual retained bytes and canonical coverage

9 closed chunks, **216 sections; 884,736/884,736 exact canonical cells**,
702,586 exact builtin and 182,150 explicit unsupported (not gameplay
coverage). 1,176 local entries → **94** distinct exact global identities,
4,747 canonical global key bytes. One-byte map width, 1,176 B maps.
Independent Python exact 216 palette and section fingerprints plus all
canonical indices/identity mappings and memory arithmetic.

| Logical owned capacity | Original compact local | Shared cold candidate |
|---|---:|---:|
| Canonical key arena(s) | 39,911 B | 4,747 B |
| Palette/pool descriptors | 14,112 B | 1,128 B |
| Local→pool maps | 0 B | 1,176 B |
| Packed cell bytes (same moved buffers) | 164,864 B | 164,864 B |
| Payload total | **218,887 B** | **171,915 B** |
| Outer section descriptor backing | 60,480 B | 31,104 B |
| Total logical retained | **279,367 B** | **203,019 B** |

Payload saves 46,972 B (**21.46%**); total including corresponding outer
descriptor backing saves 76,348 B (**27.33%**). Logical staged peak
323,094 B = old 279,367 + scratch 5,572 + genuinely new candidate 38,155.
No packed buffer duplicated (actual pointer identity verified on all sections).
Construction can temporarily increase memory, therefore fails back to
unchanged local if configured peak budget cannot coexist.

## Representative host read-only timings

Paired benchmark on the identical already validated private fixture,
no I/O/parse/intern setup in timed loop: full canonical state resolution
scan 884,736 cells per sample, deterministic precomputed random section/cell
lookup 262,144 per sample. Direct local vs direct shared views, normalized
same key length/first/last byte and mapping digest (full exact semantic
parity separately checked on every cell). Two warmups and 16 alternating
AB/BA pairs per case and pinned CPU; monotonic wall-clock in shared x86-64
cloud, noisy, not thread CPU or physical ARM. Digest parity every sample.

Final frozen build:

| Case | CPU | Local median ns/op | Shared median ns/op | Median paired delta | Shared wins |
|---|---:|---:|---:|---:|---:|
| Full canonical scan | 6 | 39.675 | 45.970 | +10.83% | 4/16 |
| Full canonical scan | 7 | 38.625 | 41.932 | +9.72% | 5/16 |
| Random canonical lookup | 6 | 93.571 | 92.264 | −14.14% | 13/16 |
| Random canonical lookup | 7 | 78.107 | 74.250 | +7.37% | 6/16 |

Absolute wall timings varied materially under shared-cloud load. Two earlier
runs of the same scan/lookup implementation on CPU6/7 yielded scan paired
regressions +25.58/+17.86% and +15.60/+17.95%; random results −0.82/+6.16%
and −2.02/+4.68%. They are evidence of repeatable scan regression direction,
not precise universal percentages. Random lookup mixed, no robust speed
benefit. **Keep compact local for hot scans/default; only consider shared
interning in explicit cold or memory-constrained storage.** No production
selection, FPS, battery, physical-device or gameplay-performance claim.
