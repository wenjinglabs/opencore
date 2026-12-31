# Original flexible shaped-pattern compiler / normalized lookup study

Native declarative portability experiment for exact authored data only.
Generated ordinary **NRECIPE1** recipe registry records are validated by the
existing original immutable registry, not a new permissive crafting path.
No Java/JAR execution, real mod/vanilla compatibility, tags, wildcard
ingredients, arbitrary rotations, scripting/callbacks, world/game/UI, APK,
file writes from runtime or production changes. Existing manifest,
NRECIPE1 and actual bounded inventory transaction untouched. All package
contents and timing fixtures are synthetic declarations, not external mods.

## Typed explicit geometry and identity

`FlexibleDocument{owner, pack_fingerprint, recipes}` one flexible declaration
doc per owner, exact **assembled Pack fingerprint**, including canonical
package names, exact versions/dependencies, registries, items and previous
recipes. Existing exact overlays passed separately as ordinary NRECIPE1.
`FlexibleRecipe{name,output:Ingredient{name,count},width,height,cells,grids,
trim,reflect}`. Rectangle dimensions each1..3, input slice exactly w×h in
row-major geometry, `Option<Ingredient>` empty or exact namespaced item and
per-cell count (no wildcard/tag); output exact owner item/count. `grids`
explicit bit mask `FLEX_GRID2=1`, `FLEX_GRID3=2`, either or both; reject zero,
other bits, dimensions or requested grid too small. **trim=false** rejects
any empty outer row/column, so declared rectangle tight; **trim=true**
explicitly permits removing outer empty rows/columns, never internal gaps;
all-empty rejects. **reflect=true** only explicit horizontal mirror;
false no mirror, no vertical/rotation/symmetry beyond identical normalized
geometry. The allowed rule translates its tight rectangle to every position
within each explicitly selected grid; require exact surrounding empty cells
and exact every occupied item/count. Grid width must be the actual 2/3 from
query. Shapeless input never matches a flexible shape. No inventory-based
guess or recipe-by-name bypass.

Input names and counts resolved through actual NRECIPE1 validator (`resolve`,
`validate_bound`), exact Pack raw identity, stack limits, owner namespace and
**direct** declared dependencies. Outputs must be owned by document owner;
unknown/foreign undeclared dependencies including transitive-only refuse.
No global numeric item coercion: `BoundItem` remains scoped by original Pack
fingerprint. Counts per shape cell checked independently, repeated IDs
aggregate only exact validated input bag as actual registry and inventory
transaction expects. A cycle involving new recipe output/input is rejected
by unchanged actual registry; no reversible crafting shortcut.

## Bounded expansion and authoritative validation

`compile_flexible(pack,exact_overlays,docs,policy)` is source-only study
returning `FlexibleCompilation{expanded,compact,documents}` for parity.
`compile_expanded` and `compile_compact` explicitly retain only selected
candidate; unused registry and generated documents dropped before return.
Both perform full expanded validation, no compile-time memory-saving claim.

1. Actual `register` first validates original Pack+exact overlays (including
   old recipes), retains their exact authority and conflict rules.
2. Validate typed flex declarations; duplicate flexible docs per owner,
   duplicate logical names even if generated names differ, malformed rules,
   wrong fingerprint/direct dependency/owner/item/count reject. Trim if
   explicit, sorted deterministic tight pattern key. Generate translation
   keys for selected grids, optional horizontal mirror. Sort and dedup exact
   full geometry within a rule; e.g. 1×1 both grids=4+9=13 variants even if
   reflect true; asym2×1 both grids mirrored=16. At most **26 bounded temporary
   variants** per rule (2 orientations×(4+9) placements, true max16); checked
   **combined Pack+exact+expanded live recipe count ≤1024** before generating
   merged textual docs. Each exact key unique across different rules; same
   key conflict rejects even identical output. Existing shapeless bag conflicts
   with any expanded geometry reject; different shaped geometries same bag
   permitted absent shapeless. No override. Repeated mirrored appearance
   within same rule dedups only there.
3. Reserve original/exact/logical names first; deterministic generated name
   `logical/__flex_v1_NN` using sorted exact keys' zero-based ordinal
   (2-digit). Reject collisions with any exact, logical, other generated
   name; validate length/namespace. All rules sorted by name; merge ordinary
   exact overlay rows and generated rows for each owner (same exact Pack fp),
   sorted lex rows, deterministic document order by owner. Per-line512 bytes,
   per-doc64KiB/max1024 lines, max32 docs plus **combined** recipe limit.
   Preflight geometry/count/conflicts, checked row/document sizes before
   publishing registry. No partial success/hidden substitution, no
   external effects on failure. Temporary validation allocations bounded by
   counts/line/document constraints; no global heap byte cap or OOM guarantee.
4. Call actual `register(pack, merged_NRECIPE1, policy)` final authority for
   complete exact shape/bag ambiguities, owner names/deps/counts, immutable
   recipe DAG incl old+new, sort, fingerprint and index. Generated docs can
   be passed to unchanged exact registry manually; actual exact variant names
   are present. `ExpandedRegistry` maps actual matched variant names back to
   original logical recipe identity; unchanged registry matches/crafts by
   exact geometry and validated bag. Mapping aligned to actual name-sorted
   recipe records via binary search (lookup includes name mapping cost).

**Identity scopes distinct:** both candidate wrappers' `fingerprint()` is
exact **expanded NRECIPE1 authority** fingerprint; paired expanded/compact
assert equal. A hand-authored ordinary exact doc containing identical
variant names and records can have same expanded authority bytes but no
logical presentation mapping. Therefore `logical_fingerprint()` explicitly
hashes domain `OpenCore-flex-logical-v1\0`, expanded authority SHA256,
count and sorted generated variant name→logical name length-prefixed pairs
using actual pinned SHA256. Both wrappers have same separate logical mapping
fingerprint; hand-authored equivalent exact docs with no flex mapping have
same authority fp, different logical fp (tested). Preserve exact Pack
fingerprint and use appropriate authority/mapping identity independently,
not global raw IDs or cryptographic authentication. Equivalent explicit
trim/reflection producing same logical exact geometry and name map can
share this semantic identity; typed flags not an executable policy binding.

## Compact candidate, no translated lookup duplication retained

Only after successful actual full expanded registry validation create
`CompactRegistry`: retains actual original exact base registry (old+exact),
one tight normalized orientation pattern per logical flex rule, explicit
allowed grid mask/mirror flag, exact output; optional index stores only
(grid, normalized orientation key, rule id), up to4 per rule (2 grids×2
unique orientations), not translated variants. At matching time actual
`query` validates all bound item counts and grid shape/aggregated bag once;
actual exact base search, then trim actual query shape to nonempty bounds,
compare tight key with real declared pattern or its explicit horizontal
mirror and permitted grid width. No implicit wildcard: a filled extra
outer or inner cell changes key or invalidates shape. Distinct exact
matches cannot conflict (compiler expanded validation), defensive runtime
ambiguity refusal still present. Compact exact and normalized index
consistent when selected. `IndexPolicy::ScanOnly`/`Indexed` explicit; for
`Adaptive`, expanded uses unchanged variant-count threshold32; compact
uses logical total threshold32 (may choose different preferred path, both
exact). No automatic production default. Normalized key is tight w/h and
fixed exact u32 item/count cells, not string wildcards, rotation or hash-only.

Same actual `Inventory.apply_registry_recipe` transaction for compact
candidate as expanded actual registry: verify Pack fingerprint, exact
bound query, select exactly one validated original logical recipe, consume
aggregate bag from fixed slot scratch, insert exact output into scratch,
one commit only if all succeed. NoRoom/Insufficient/foreign/miss/no match
rollback preserved; no grid inventory authority coupling or real Minecraft
container code. No partial consumption on failure, same original revision
semantics. Actual `craft(input,path)` not recipe-by-name bypass.

Compiler staging deliberately builds both candidate structures and all
expanded docs for validated equivalence. It may require higher transient
requested memory than either final registry; not a cheap startup shortcut.
`compile_compact` drops expanded and docs, `compile_expanded` drops compact
and docs. Compact rule Vec explicitly requests shrink-to-fit after moving
from wider `PlanRule` records, normalized index shrunk; actual capacity
measured (not assume physical RSS). No expanded name/geometry/map retained
in compact except compact mapping fingerprint/expanded count inline; exact
base remains actual immutable registry. Explicit caller choice only.

## Validation

Hash-pinned generator reuses exact existing NRECIPE1 source705618b5…,
manifest, inventory transaction/source (only inner `//!` converted as
original build.rs), registry and hashes, fixture. No edits to parent source.
**17 tests pass** (5 added+12 pinned): independent exhaustive 19,764
ternary 2×2/3×3 full grids for asymmetric horizontal mirrored flex, every
match/miss and orientation, exact counts/items/name and both lookup
policies; explicit trim/reflect/masks, symmetric mirror dedup, order
independent docs and both fingerprints, hand-authored exact docs same
authority/different logical fingerprint, actual original registry accepts
generated docs; exact old shapeless overlay preservation and foreign bound;
exact combined bound1024 success + one refusal across two owners, long line
and doc-size refusal, duplicate owner/logical/generated/exact shape and bag
ambiguity, malformed/all empty/dimension mask, unknown count/name/tag,
undeclared transitive dependency/cycle; actual inventory success (consumes
exact3/output2), insufficient/no room/foreign unchanged. Existing 12 tests
cover original actual registry/inventory independent oracle and bounds too.

Independent review verified 1,739,232 dual-path geometry checks, 776 exact
hits, 28 invalid documents across rectangle dims including internal holes,
trim/grid/symmetry; separate 20,000 actual inventory randomized translated/
mirrored requests independent slot pull/merge/insert oracle: 11,994 exact
commits (all slots/output/revision) and8,006 atomic save+revision unchanged
refusals, swapped scan/index both candidates. Final source3a5c932e… independently regenerated and reran all geometry/
transaction tests, verified distinct logical fingerprint domain and cold
shrink equivalence. Raw independent review recomputed all 1,152 timing rows/
576 AB pairs,96 CPU/wall statistic sets incl worst/P95/wins,12 allocator
exact sums and full compile peaks. Lookup allocator/reallocator and after
drop all zero. Approved isolated study; no claim external mod compatibility
or actual Minecraft execution.

## Host lookup benchmark + compile memory

Six authored synthetic fixture packages (a/b), one unique input name per
flex rule, exact old overlay shapeless counts per used owner. Distinct
pattern shapes and grid masks; no shared IDs across Pack scopes. Query
population constructed by independent explicit placements and mirrors,
with local repeated hits and mixed generated hit/valid missing-item or
exact original shapeless queries. Same exact logical `Match{name,output,
output_count,consumed}` asserted for every query; hit count and digest
recorded; authority and logical scope fingerprints recorded per raw row.
No crafting, recipe parsing/io, compiler, query construction or Pack setup
in lookup timing. Scan4096 queries per sample, indexed20000 queries per
sample; compare same path/mode/queries within pair. Indexed original exact
registry binary search + logical variant name mapping vs compact exact+
normalized index; not direct original variant-name API benchmark.

Linux x86_64 Intel Xeon Platinum 8573C shared host, Rust1.97.0 LLVM22.1.6,
`-O -C overflow-checks=yes`, no frequency isolation, CPU5+8 logical
pinning. **1152 timing rows /576 AB pairs**, each case/path/mode/CPU
12 matched samples6 AB6 BA. Thread CPU and wall separate. Nearest rank
P95=max12, paired median percentage (not ratio of medians), wins/ties,
absolute medians/worst paired ratios in `summary.json`. Final runs exact
source3a5c932e… after cold retained shrink and logical mapping identity;
exploratory source variants not used for final results. ARM64 library and
probe object cross-compiled only, no target execution. Actual modpack,
game FPS, launch/render/power/thermal time not measured.

### Memory (requested heap backing only)

Actual allocator accounting separately tracks chosen constructor from
start with Pack and typed authored inputs outside tracking. Compiler peak
includes complete expanded authority verification, both candidate registry
structures, merged docs, temporary conflict/name/index maps and transient
buffers. Both chosen constructors same full compiler peak; compact retains
only chosen compact after dropping full expanded and docs (verified actual
live requested equals retained `FlexMemory` sum). Map bytes/strings/Vec
capacities all counted in `alloc.csv`, **zero lookup allocation/realloc**, all
net tracked bytes freed after drop. Inline fingerprints, Stack/Key scratch,
Pack/source fixtures, allocator reuse/internal overlap and RSS/PSS excluded.
Bounded by recipe/document counts, not a global byte cap.

| Case (logical flex→expanded total, incl exact) | Expanded retained B | Compact retained B | Change | Both compile peak B |
|---|---:|---:|---:|---:|
|single1 (1→14)|1492|463|−68.97%|9909|
|asym8 (8→130)|21638|2338|−89.19%|70594|
|single64 (64→834)|94806|10930|−88.47%|407610|
|asym48 (48→770)|92854|12498|−86.54%|376250|
|mixed36 (36→314)|45142|6810|−84.91%|182594|
|exact3x3_48 (48→50)|7174|6162|−14.11%|85946|

Normalized retains 128 orientation+grid records rather than832 translated
variants for single64 (2 grids, symmetric mirror dedup; +2 base exact
recipes), 192 normalized orientation+grid records for asym48 vs768 actual
variants (+2 exact). Last 3×3 case one orientation/placement each offers
little structural advantage; retained compact savings only modest after
cold capacity shrink. Compiler peak **407610 B** in largest case (not
10,930), important for mobile cold-stage budgeting. No implicit compact
startup win; user must provision full validation stage and explicitly choose
lookup representation. Exact old input authority costs shared.

### Host CPU lookup changes (compact vs expanded logical wrapper, CPU5 / CPU8)

| Case | scan local | scan mixed | indexed local | indexed mixed |
|---|---:|---:|---:|---:|
|single1|−29.91% / −74.62%|−41.10% / −72.61%|−3.79% / −30.90%|+3.68% / −1.33%|
|asym8|−87.82% / −96.46%|−87.53% / −91.17%|−47.73% / −38.89%|−27.16% / −35.59%|
|single64|−80.69% / −94.85%|−91.55% / −96.39%|−58.73% / −57.41%|−37.65% / −44.00%|
|asym48|−91.24% / −96.52%|−93.45% / −95.61%|−44.00% / −33.29%|−52.14% / −19.37%|
|mixed36|−91.25% / −96.37%|−93.79% / −96.43%|−56.93% / −51.16%|−27.84% / −31.86%|
|exact3x3_48|−63.56% / −64.46%|−67.39% / −61.73%|−23.73% / −11.38%|+2.05% / −8.24%|

Large translated workload substantially lower retained backing and scan
cost, also mostly reliable indexed benefits; single64 indexed mixed
12/12 and11/12 wins, median compact3.58/5.80 ms vs expanded6.16/10.09 ms
for20k queries. Asym48 indexed mixed11/12 and10/12 wins, median5.33/8.58
ms vs10.36/11.95 ms; mixed36 indexed mixed10/12 each. Scan large cases
12/12 each. Smaller & unexpanded shape cases remain mixed: single1 indexed
mixed5/12 and6/12 wins, worst paired +104.30/+57.46%; exact3x3_48 indexed
mixed6/12 and7/12, worst +40.44/+213.01%. Other adverse tails include
asym8 indexed mixed CPU5 +505.45% outlier, shared host noise retained.
Not a universal speed-optimal choice or production default. Existing exact
registry continues serving exact authored rules; explicit compact candidate
appropriate to tested **translation-heavy authored** workloads only after
actual target-device sizing/behavior evidence; no Java/vanilla/real mod
compatibility inference. Even when compact wins scan, benchmark includes
logical mapping overhead demanded from expanded wrapper; not claim raw
NRECIPE1 direct variant-name search speedup. Keep original architecture.

## Reproduce (from this directory)

Set `RUSTC` to Rust compiler with Android aarch64 std. Fresh generated dir;
source pins verified, no edits to approved source.

```sh
D=$(mktemp -d)
python3 prepare.py "$D/generated"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --test "$D/generated/lib.rs" -o "$D/test"
"$D/test"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --crate-name flex_recipes --crate-type rlib "$D/generated/lib.rs" -o "$D/libflex.rlib"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes "$D/generated/probe.rs" --extern flex_recipes="$D/libflex.rlib" -o "$D/probe"
taskset -c 5 "$D/probe" > results/host5.csv
taskset -c 8 "$D/probe" > results/host8.csv
"$RUSTC" --edition=2024 -O -C overflow-checks=yes "$D/generated/alloc_probe.rs" --extern flex_recipes="$D/libflex.rlib" -o "$D/alloc"
taskset -c 7 "$D/alloc" > results/alloc.csv
python3 summarize.py
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --target aarch64-linux-android --crate-name flex_recipes --crate-type rlib "$D/generated/lib.rs" -o "$D/libflex-arm.rlib"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --target aarch64-linux-android --emit=obj "$D/generated/probe.rs" --extern flex_recipes="$D/libflex-arm.rlib" -o "$D/probe-arm64.o"
sha256sum -c results/source-inputs.sha256
```

Environment and CPU affinity as available. Raw results and exact hashes
included; no compiled artifact, raw actual game/mod or credentials.
