# Collision-aware derived anchor index and single-bound lookup

Optional original cold index experiment atop the frozen **explicit native
item tag/alternative** compiler. No change to approved parent implementation,
actual NMOD/NRECIPE authority, exact pack/dependency/stack/geometry semantics,
logical identities or inventory transaction. No actual Java/Minecraft
tag semantics, mods/behavior, game files, user inventory/save, production,
APK or default. All fixtures synthetic.

## Candidate and bounds

**A** existing compact minimum-cardinality anchor + double partition bounds.
**B** same exact min-cardinality index + one-bound lookup.
**C** new collision-aware anchor selection + same old double-bound probe.
**D** collision-aware selection + one-bound lookup.
**E** actual expanded authoritative NRECIPE1 indexed registry comparator.
All five match exact same logical output/name/count/consumed or exact miss.
The earlier tag recipe source is unchanged. The study's generator pins
actual parent extension/test/workload/generator, then invokes that original
generator (it in turn pins all NMOD/NRECIPE, inventory, registry dependencies)
and appends this narrow extension. The parent workload is unchanged
except one explicitly added adversarial authored case.

`compile_collision_aware(pack, exact, documents)` first calls actual
`compile_compact_alternatives(...,IndexPolicy::Indexed)`:
all explicit tag members, complete Cartesian expansion limits, original
exact shape/bag conflicts, cycles, pack scope and stock semantics verified
by original actual immutable registry. Only after complete successful
authority validation/release of expanded temporary does it rebuild compact's
derived anchor index. No supplied arbitrary index table. Exact pack and
logical fingerprints are inherited unchanged; a differently chosen anchor
is never a content/recipe/scope change.

For each rule, enumerate every possible **anchor key** of every nonempty
atom: exact kind (bag vs shaped2/3), slot (0 for bag, exact position for
shape), raw ID and count. Existing compiler requires disjoint member sets
within shapeless rule, and shape key includes position; therefore one rule
contributes at most once to a given potential key. Sort all 8-byte
potential keys. Count full **potential incidence** frequency by exact key
lower/upper bounds. This is a conservative candidate collision opportunity
across all atoms, not selected frequency, profiling of real queries,
semantic priority or runtime online learning.

Choose one atom per rule by lexicographic score: smallest maximum incidence
among allowed member keys, then minimum mean incidence (sum/count compared
with bounded exact integer cross products), then smallest member count,
then earliest canonical atom position. If everything is equally
discriminative, choose original minimum-cardinality index. Insert all
members of selected anchor as exact 8-byte key + rule entries, sort by
exact key and rule ID, check no duplicate. Existing full match always
checks complete original rule; anchor never means recipe alone.
One anchor per rule plus unique bag words and exact shape slots ensure a
query visits that rule at most once. Same complete original exact base
registry lookup remains included before checking derived candidates;
defensive ambiguity refusal unchanged. Optional single-bound lookup uses
one `partition_point(key < query)` then reads contiguous equal keys up
to first unequal key, avoiding second bound; no hot heap allocation or
mutable cache. `craft_single_bound` uses actual `query`,
same input/foreign identity validation and original checked
`Inventory::apply_registry_recipe` exact bag/output; failure preserves
slots and revision. Ordinary double-bound APIs still valid on new index.

Cold allocation/accounting: every occupied atom member count ≤ its rule's
validated Cartesian product, max9 atoms per rule. Across rules potential
keys ≤9 × exact alternative variant count ≤9216 (8 bytes/key); one
selected position byte per logical alternative rule, selected anchor
entries ≤ expanded alternative variant count ≤1024 (8 bytes each).
Exact checked reserve and integer bound, sorted potential frequency
per key ≤1024 rules, no score overflow. Old index held until all new
allocation and validation complete; no fallible work after replacement.
No production change or automatic selection, silent payload/recipe
mutation, or claim of physical process memory/OOM recoverability.
`CollisionBuild` reports potential incidences, changed selected anchors,
and actual original/new selected key profiles `(entries, buckets,
largest_bucket, squared_bucket_entries)` independent of timings.

## Correctness and benchmark

20 Rust tests (17 parent +3 extension) PASS. Known shared singleton anchor
two rules becomes 4 distinct member anchors; report exact old/new counts,
bucket and score proof, same immutable content identities, 144 exact match
comparison outcomes across min/collision, single/double and expanded/scan,
foreign/invalid/index-unavailable and ambiguous authority rejection, both
shape positions, empty index, actual checked transfer and insufficient-stock
rollback. Pinned tag tests also exercise true1024 variants, legal repeated
shape tags and old exact input, cycles and malformed data. Each timed
query checks independently authored logical result/output/count/consumed
or exact miss; baseline and all five paths produce the same digest.
Prior five case results' exact work, logical/authority fingerprints, old
min and expanded retained backing checked against previous frozen raw
study (not just assumed same). Raw timing includes newly added
**overlap_wide**: 48 shapeless rules, per-owner common singleton anchor
and disjoint 16-member tag, 768 variants +2 existing exact recipes.

Complete x86_64 Dot cloud Rust1.97 benchmark `-O -C overflow-checks=yes`,
CPU affinity5/8, thread CPU and wall time. Six cases, local and mixed
8192 requests, ten 5-way balanced rotating/reverse groups (each of five
paths twice in each position); 1200 lookup rows. Complete three-way build
(A/C/E constructors, all six orders twice) 432 rows. 1632 timed rows,
384 matched groups, 384 CPU/wall stats, 18 actual allocator rows.
P95 nearest rank = maximum with 10 or12 samples, full max paired tails,
wins/ties and CPU/wall raw in results. Allocation probe separately verifies
no lookup heap alloc/realloc; old and replacement index and scratch all
charged during cold peak (source declarations/pack/input already held).
ARM64 Android compiled **only**, no physical ARM speed.

Actual derived index profiles and retained requested backing:

| Case | Max bucket A→C | Entries A→C | Min A | Collision C | Expanded E |
|---|---:|---:|---:|---:|---:|
| Small | 1→1 | 2→2 | 520 B | 520 B | 734 B |
| Shared product | 1→1 | 48→48 | 4,680 B | 4,680 B | 93,632 B |
| Wide max 1024 | 1→1 | 64→64 | 2,384 B | 2,384 B | 98,544 B |
| Overlap anchor (prior) | 16→1 | 64→256 | 9,788 B | 11,324 B | 44,960 B |
| Exact-ish singleton | 1→1 | 64→64 | 9,404 B | 9,404 B | 12,704 B |
| Overlap wide (new) | 24→1 | 48→768 | 8,572 B | 14,332 B | 93,632 B |

Non-overlap cases select identical anchors, no memory change; still pay
cold analysis. Old overlap retains +15.69%; wide overlap +67.20% vs compact
baseline, still **84.69% less** than expanded registry. Extra cold scratch
and replacement actual requested peaks: new wide overlap reindex 21,292 B
= 8,572 retained old +816×8 potential +48 chosen-position bytes +768×8
new anchors; original full validation peak323,936 B dominates both.
Prior overlap reindex14,460B vs full133,200B. All six candidate full
compile peaks exactly same as complete original compiler's measured peak
(analysis comes after expanded release). New index build adds exactly3
successful allocation calls and no realloc, all backing released on drop,
no lookup allocation. Not physical heap RSS, GPU or process memory.

**Paired median CPU percent change**, negative faster, vs existing A
(min,double):

| Case, mode | B (min,single) CPU5/8 | C (collision,double) CPU5/8 | D (collision,single) CPU5/8 |
|---|---:|---:|---:|
| Shared product mixed | −45.4 / −30.8 | −14.4 / +9.0 | −35.0 / −26.6 |
| Wide max mixed | −37.8 / −34.8 | −31.6 / −3.9 | −23.5 / +18.1 |
| Prior overlap local | −2.4 / −29.4 | −25.3 / −40.9 | −42.8 / −31.1 |
| Prior overlap mixed | −11.4 / +1.4 | −26.8 / −36.8 | −53.8 / −34.7 |
| New wide overlap local | −8.7 / −2.3 | −47.9 / −37.7 | −44.5 / −53.7 |
| New wide overlap mixed | −8.5 / −14.0 | −38.3 / −44.9 | **−59.6 / −56.7** |

New wide overlap D mixed all20 groups faster than A; worst paired
changes −25.10% / −22.30%. C itself local all20 wins, demonstrating
selection useful independently of lookup-loop change. D vs actual
expanded E on wide overlap mixed −49.20/−35.83% (18/20 wins, tails
+46.48/+1.73%). Prior overlap D vs E mixed −11.59/+6.51%, tails +22.81/
+85.03%; no assertion compact faster than expanded universally.
A/C identical index on nonoverlap controls, yet CPU variation noticeable
(e.g. wide max no-change +1127.15% individual pair), so do not interpret
every apparent speed gain/regression as algorithmic. Single-bound can
save binary bounds but residual comparisons and code/layout can regress:
small mixed B +6.89% CPU8 with 1/10 wins; wide max D +18.06% CPU8; many
individual noisy outliers. Cold full build reindex times vary and wide
overlap +16.28/+31.33% median vs min. All negative data retained.

**Conclusion:** collision-aware selection is a bounded, promising explicit
option for known shared-anchor workloads where additional derived index
bytes fit. No universal performance claim or automatic runtime threshold.
Retain old baseline, optional single-bound and expanded fallback; physical
phone, full gameplay, frame time, battery and storage not measured.
Do not extrapolate host microbench gains to Java mods or actual game.

## Reproduce

From this directory, new scratch build dir:

```sh
python3 prepare.py /tmp/native-anchor-study
B=/tmp/native-anchor-study
RUSTC=rustc
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --test "$B/lib.rs" -o "$B/tests"
"$B/tests" --test-threads=1
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --crate-name tag_recipes --crate-type rlib "$B/lib.rs" -o "$B/libtag_recipes.rlib"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --extern tag_recipes="$B/libtag_recipes.rlib" "$B/probe.rs" -o "$B/probe"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --extern tag_recipes="$B/libtag_recipes.rlib" "$B/alloc_probe.rs" -o "$B/alloc_probe"
taskset -c 5 "$B/probe" lookup > "$B/lookup5.csv"
taskset -c 8 "$B/probe" lookup > "$B/lookup8.csv"
taskset -c 5 "$B/probe" build > "$B/build5.csv"
taskset -c 8 "$B/probe" build > "$B/build8.csv"
taskset -c 5 "$B/alloc_probe" > "$B/alloc.csv"
# compile-only with installed Android ARM64 target std:
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --target aarch64-linux-android --crate-name tag_recipes --crate-type rlib --emit=link,obj "$B/lib.rs" --out-dir "$B/arm64"
```

`python3 summarize.py` independently checks frozen paths/work/identity,
order/paired timings, exact previous five work records, retained and
coexisting old+new/scratch requested bytes. Host affinity varies, don't
treat other machine timing as same evidence. Source hashes in
`results/source-inputs.sha256`.
