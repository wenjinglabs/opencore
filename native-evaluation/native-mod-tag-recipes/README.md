# Explicit native item tags / finite ingredient alternative compiler

Original declarative **data-only** experiment for authored pack portability.
No implicit Minecraft tag catalog or tag compatibility, Java/JAR execution,
scripts, hooks, loading foreign mods, arbitrary wildcard, state behavior,
recipe/game equivalence, user inventory/world files, production or APK
changes. Actual NMOD1 and NRECIPE1 original files remain untouched.
A tag here is **only a finite, explicit list of exact immutable pack item
identities**. It is not the full Minecraft ingredient or crafting system.
All declarations, items, recipes and measurements below are synthetic.

## API and bounded semantics

Each typed `AlternativeDocument{owner,pack_fingerprint,tags,recipes}` is
bound to the **exact assembled immutable NMOD1 Pack**, including declared
versions/dependencies, item/state registries and original native recipes.
At most one alternative document per owner; optional ordinary exact
NRECIPE1 overlays already supported by the actual registry. Completely
empty alternative documents reject. Declarations use:
- `ItemTag{name,members:&[&str]}`: namespaced under document owner, at most
  128 tags total and 1..16 exact item names per tag. No aliases, nested
  tags, implicit enumeration, or foreign tag imports. Every member is
  validated even in an unused tag; must be an actual item in owner or
  directly declared dependency (**not** transitive only). Repeated member
  or duplicate declaration rejects; different tags may share members.
- `AlternativeIngredient{choice: IngredientChoice::{Item(name),Tag(name)},count}`:
  strictly explicit exact count >0 and ≤ actual max stack of **every**
  member, never discard incompatible members. Tag refs only same-owner
  declared tag. A member name always means an exact item, not a tag.
- `AlternativeRecipe{name,output,output_count,input}`: name and output
  owned by document owner; actual checked exact item and count, no cross
  package output. Input is fixed exact `Shapeless(&[...])` of 1..9 atoms,
  or `Grid{width:2|3,cells:&[Option<AlternativeIngredient>]}` of exact
  dimensions, nonempty and exact empty slots. No implicit rotations,
  translations, trimming or mirroring (separate earlier flexible study,
  no combination with it here).

The compiler validates all declared tags, builds fixed-size rules and
preflights checked Cartesian counts/product and **combined existing
NMOD + exact + all alternative variants ≤1024 before expanding any
alternative**. Shapeless members must be **pairwise disjoint across atoms
within each rule** (even different counts): if any possible assignment
would repeat an item raw ID, reject entire rule; no silent count aggregation,
deleting conflicting variants or greedy assignment. Actual NRECIPE1
shapeless tokens are unique raw IDs. Shaped positions may use overlapping
or repeated tags: they are distinct positions and consume the aggregated
bag of the exact chosen cells, as the original registry. Distinct exact
shaped geometries with the same bag are allowed only absent any competing
shapeless recipe. A shaped query can also match an originally authorized
shapeless recipe via the actual aggregate-bag semantics. No duplicate
matching choice across logical recipes, even same output.

Canonical exact variant keys are sorted, unique, named deterministically
`logical-name/__alt_v1_NNNN` (0-based index after exact Key order).
Every logical name first reserved, reject collisions with old/exact or
generated names; merged owner documents include existing exact overlay rows.
Check canonical key shape/output/ingredients, max line 512 bytes, max
1024 lines incl header, 64 KiB document bytes, allowed document count,
output ownership and dependencies. Limits bound generated work; no unbounded
Cartesian enumeration. Final merged documents run through original
`register` for exact authoritative name/key collisions, shape↔bag
ambiguity, stack/domain/dependency checks and **complete conservative
acyclic recipe graph** including original NMOD declarations + overlays.
Any one invalid combination rejects whole compile; no partial registry
publication. Self-cycle or cycle through one tag member rejects.

Chosen registry is immutable thereafter. `fingerprint()` is actual exact
expanded NRECIPE1 authority (pack scope and all sorted variants). Separate
`logical_fingerprint()` is domain-separated and length-framed over that
authority, all sorted declared tag identities and members (including
unused tags), all canonical rule atom references/counts/geometry/outputs
and sorted generated-to-logical mapping. A logical name or tag alias change
can change logical fingerprint even with equivalent exact authority.
Document/member/tag/recipe order and shapeless atom permutation do not
change the canonical identities. Not a claim that equivalent authoring
schemas or different registry versions are gameplay-identical.

## Expanded vs compact candidate

`compile_alternatives(pack, exact_overlays, documents, IndexPolicy)`
builds both exact expanded authority and compact candidate, returns merged
ordinary NRECIPE1 docs for inspection. Explicit
`compile_expanded_alternatives` retains only actual registry + logical
variant-to-rule mapping/names, dropping compact and docs.
`compile_compact_alternatives` retains only actual exact base registry
+ fixed-size alternative rules + sorted shared tag member lists + optional
single-anchor index, **after complete actual expanded registry validation**
and releases expanded authority backing + generated docs. No claim of lower
compile peak or faster compile: both constructors perform same proof.

Runtime expanded path uses actual NRECIPE1 matching, maps names back to
logical name. Compact path uses original exact input validation and actual
exact base registry. For shaped alternatives check exact dimensions/every
position/empty/count and binary search finite member list. For shapeless
require same number of distinct input words as atoms and match every atom
with exact count and allowed member. Compile-time disjoint sets and equal
cardinality guarantee a unique complete bijection, not an approximate
matching algorithm. Compact indexed option picks one fixed nonempty atom
per rule with smallest allowed set (tie first canonical position), builds
8-byte entries of exact kind/slot/raw/count and rule ID for each possible
anchor member; at most expansion count. Query probes each unique bag word
and each occupied exact shaped position; each rule considered at most
once via its chosen anchor. Verifies whole matched rule, rejects
multiple matching recipes defensively; no shortcut based only on anchor.
Adversarial shared anchors can legitimately require many full checks.
Scan option checks all compact rules. Both paths share actual pack-bound
`query`, actual `apply_registry_recipe` for exact chosen input bag
and emitted output. No recipe-name fabrication path, no substitution to
another member based on inventory stock. Existing checked fixed-slot
transaction handles insufficient items / no room / foreign identity and
revision atomically. On any failure all slots/revision unchanged. No actual
disk changes or user saves.

## Evidence

17 Rust tests PASS including original registry tests, exact independent
bag/grid membership, source order identity, strict tag/member/dependency
and count failures, cross-rule/shape-bag/old exact collision, recipe cycles,
invalid geometry, >1024 combinations, actual 1024 combinations across two
3×3 recipes (all 1024 actual inputs compared) and old exact extra row
combined1025 rejection, actual exact consumption/output/revision and
rollback across all four paths. Independent reviewer separately passed
48,384 match comparisons (680 matching input geometries/bags), 20,000
actual inventory histories (1,442 exact commits and 18,558 unchanged
refusals); additionally independently checked unused tag logical
identity behavior. See raw tests and reviewer-approved source.

Host evaluation: x86_64 Dot cloud, Rust1.97 `-O -C overflow-checks=yes`,
logical CPU affinities5 and8, 12 AB/BA balanced pairs per case per workload
and match path. 8192 checked queries per timed lookup group, same
independently authored expected logical name/output/count/consumption or
exact miss, local repeating and mixed random+old exact+miss workloads.
Mixed misses replace last occupied authored atom with known nonmember
(when possible preserve shared anchor), never insert invalid raw input.
Separate complete cold build probes and thread-local requested allocation
accounting. 1200 timed rows (960 lookup + 240 build) /600 pairs /100 CPU
and wall statistics /10 allocator rows. No allocations/reallocations in
timed lookup accounting; exact expected outputs/digests/work for all paths.
ARM64 Android rlib and object compiled, **no ARM runtime**.

Measured **retained requested heap**, same actual authority (excludes
already-held Pack/input declarations and stack, allocator overhead, RSS):

| Authored workload | Logical / exact expanded total | Expanded | Compact | Change |
|---|---:|---:|---:|---:|
| Small | 3 / 6 | 734 B | 520 B | −29.2% |
| Shared product (two shared tags + anchors) | 50 / 770 | 93,632 B | 4,680 B | −95.0% |
| Wide maximum (two tags16×8 per rule) | 8 / 1024 | 98,544 B | 2,384 B | −97.6% |
| Overlap anchor (64 rules, shared exact anchor) | 66 / 258 | 44,960 B | 9,788 B | −78.2% |
| Exact-ish control (single member, no expansion) | 66 / 66 | 12,704 B | 9,404 B | −26.0% |

Wide max compile peak **333,088 B in both** because both perform full
validation, and all measured cold builds share the same peak/alloc counts
per input; eventual compact retaining saves memory, not peak. All retained
allocations released on drop. Logical totals include original exact
overlays (two where present). Tag metadata/actual Vec capacities, shared
member storage, rule names, exact base registry, index and expanded mapping
all included in retained bytes. Actual allocator requested bytes not
physical heap residency/OOM or energy.

Complete **paired median CPU ratio** changes (negative faster), comparing
same expanded matching path to compact matching path. Pinned CPU5 / CPU8,
mixed lookup:

| Workload | Scan-to-scan | Indexed-to-indexed |
|---|---:|---:|
| Small | +2.1% / −79.3% (noisy) | −10.3% / +76.4% (noisy) |
| Shared product | −80.0% / −91.5% | +26.0% / −4.7% |
| Wide max | −96.4% / −98.3% | −22.3% / −16.7% |
| Overlap anchor | −70.1% / −79.6% | +46.6% / +5.9% |
| Exact-ish | −48.1% / −73.3% | +11.3% / −3.0% |

Scan huge gains primarily avoiding full expanded scan: don't compare scan
benefit to already efficient expanded indexed default. Wide max indexed
pair wins 10/12 and 7/12, worst +19.4/+164.7%; not a uniformly lower
latency result. Overlap anchor indexed local +47.4/+89.1% despite memory
gain, worst +818.4%. Small samples especially noisy; retain all adverse
pairs in raw file. Compact candidate's indexing work per anchor and possible
candidate collisions can cost more than exact binary lookup. Full compile
often slower/noisy despite identical requested peak. **No universal
implementation selection or production default.** Compact is an explicit
memory-pressure option with opt-in matching path; existing actual expanded
registry and direct indexed lookup remain valid baselines. Do not
extrapolate to modpack/game FPS, battery, or device memory.

## Reproduce

From this directory, only new scratch build dir, pin original SHA-256:

```sh
python3 prepare.py /tmp/native-alt-study
B=/tmp/native-alt-study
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
# with installed ARM64 Android standard library (compile-only):
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --target aarch64-linux-android --crate-name tag_recipes --crate-type rlib --emit=link,obj "$B/lib.rs" --out-dir "$B/arm64"
```

Choose available affinities on another host (not necessarily equivalent
physical cores). Source pins in `results/source-inputs.sha256`. Original
benchmark raw frozen, `python3 summarize.py` checks paired identities,
digests, counts, exact requested bytes and writes full medians/tails.
