# Original native content-pack version migration preflight

Isolated source-only dry-run of **actual immutable original NMOD1 Pack,
registry, NMIN inventory and MCS2 section APIs**; authored synthetic old/new
packages only. No Java/JAR execution, real mod or save conversion, gameplay,
recipe behavior compatibility, storage write/fsync, user files, network,
APK or production default. Goal: prevent old pack numeric IDs being silently
reinterpreted after version changes; map only identical canonical storage
identity and compatible defined semantics. Existing Pack/registry/crafting
sources unchanged. Caller must explicitly inspect/authorize any future real
data migration outside this experiment.

## Exact scopes, complete explicit mapping

`MigrationPlan::new(&old,&new, Index::{Sorted,Direct})` borrows both immutable
validated Pack values. Plan checks exact actual item rows≤1024, state rows
≤builtins115+extensions4096=4211, original recipe count≤1024, old source rows
strictly canonical contiguous item IDs (from FIRST_ITEM_ID256) or builtin
state IDs0..114 followed by actual contiguous extension state IDs from256;
reserved state holes reject. Each independently selected target raw ID unique
within item or state kind, reject conflict; no externally supplied raw-ID
mapping plan. Source Pack and registry already checked by actual manifest
(parser, package IDs/exact version/dependency constraints/state linking),
not reinterpreted. No global numeric authority.

For every old item, compare **exact canonical name**, target item must exist,
**exact stack maximum**, and same `ItemKind::Plain` or `BlockState` with exact
canonical linked state line and verified state target mapping. Explicit
`Unmapped::Missing`, `StackChanged`, `KindChanged`, `LinkChanged` (deterministic
stack-first precedence when multiple changes); a smaller/larger max stack is
not implicitly accepted just because some old counts fit. Exact canonical
state line includes properties and all values. For states, resolve actual new
registry from the old canonical line and compare returned canonical text
byte-for-byte: `Missing` if no exact parsed target, `CanonicalChanged` if
parser would normalize into a different canonical identity. Only identical
canonical identity maps; explicit unmapped remainder, no substitution with
other block, AIR, old numeric ID, default state, coercion or wildcard. Each
kind has separate table and counts; typed lookup rejects unknown old raw
and wrong old scope independently of target unmapped status.

`identity()` carries both old/new **Pack fingerprints** and both exact
**registry fingerprints**, canonical declared recipe-definition SHA256 on
both packs (names/output/ingredient names/counts, not numeric IDs), and
representation-independent migration-plan SHA256. Hash domain
`OpenCore-native-storage-migration-v1\0` includes old/new Pack, registry and
recipe-declaration fp, exact row counts, sorted old raw/status code/target
raw records (unmapped target field0 with explicit status). Both index
representations same identity. SHA not authentication, approval or global
object identity. Declared recipe digest changes when actual canonical
shapeless recipe rows differ despite raw reordering, but equal declaration
digest does **not** prove broader crafting semantics (e.g. item limits may
change and game behavior not represented). Pack fp change separate. A same
name/item/link/stack can still map as narrowly authorized storage identity
even if recipe definitions/dependency versions changed; no inference of
identical mod behavior. `pack_changed`, `registry_changed`,
`declared_recipes_changed` explicit. `rows`/`canonical_rows` expose **all** old
rows including unmapped reasons, source canonical names/state lines, mapped
target raw and exact canonical identity. No raw mapping into real save.
`results/example.tsv` complete **synthetic** small-plan named report and
both scopes/recipe-defs/plan fingerprints; state tab escaped, not actual
user data or a migration file to replay.

- `lookup_item_raw(old_pack_fp,raw)`; `lookup_state_raw(old_pack_fp,
  old_registry_fp,raw)`. Reject wrong scope, no assumption number uniquely
  identifies an item/state across packages. `Mapped(u16)` or explicit
  `Unmapped(reason)` only for known old source. Unknown raw => error.
- Sorted uses actual 6-byte rows, binary search old raw; Direct uses checked
  old-contiguous item index or builtin/extension state index (holes checked),
  4-byte typed status+target (zero is not a generic missing value; builtin
  air raw0 valid). Both derive exact canonical mapping first, same hash,
  no implicit default. Direct construction separately converts validated
  sorted rows to dense value table; transient old+new coexist.
- Requested allocation bounded by actual known row cap, fallible exact Vec
  reserve; registry parser/BTreeSet/other existing codecs allocate normally,
  process OOM not guaranteed preventable. No user-wide byte cap, physical
  RSS/PSS or device proof. `Memory` tracks actual retained table capacities.

## Actual NMIN and MCS2 dry-run

`prepare_inventory(&Inventory)` borrows old object immutably, first checks
old Pack fingerprint. Capture actual canonical NMIN source bytes and current
revision, visit every live slot through actual `get_slot(old)`, map item
strictly, bind target item to exact new Pack, preserve count and **slot
positions** including empty slots. Any used unmapped/unknown slot rejects
entire preparation, no partial target. Unused unmapped rows remain explicit
in complete plan (not silently removed from source). Actual
`Inventory::from_slots(new,...)`, canonical save, actual new `Inventory::load`
roundtrip checked identical slots/new identity. Receipt includes full plan
identity, source revision, source/target SHA256 (evidence, not signatures),
slot and occupied counts, changed numeric IDs, items and exact byte sizes.
`prepare_inventory_bytes` uses actual old NMIN load/check fingerprint/CRC/
length/slot encodings/stack count, then exact canonical re-save comparison;
NMIN doesn't serialize revision, loaded owner revision1, not a claim to
recover a live object's revision. Old bytes and old object never mutated by
preflight. `target()` and `target_bytes()` are caller-owned dry-run result;
no filesystem action or implicit approval.

Optional `PreparedInventory::commit(self, &mut current)` is **explicit
in-memory only** replacement: verify current old Pack fingerprint, exact
source revision and exact canonical old snapshot bytes immediately before
one assignment. No mutation on mismatch/stale or preflight refusal; no
postpublication allocation/IO. Same Pack+identical bytes returns false
(no-op preserving revision). Changed pack produces new target scope,
constructor revision1 (not arbitrary migration of old revision). Exact
same-state clone (same scope/revision/bytes) is intentionally acceptable;
this is not object-instance or unforgeable token identity, disk durability,
transaction across another owner or group world save. Reverted old content
with changed revision rejects. Caller chooses explicit action; no binding
or cancellation behavior across unrelated objects.

`migrate_section(old_pack_fp,source_MCS2_bytes)` optional original storage
section dry-run. MCS2 stores **registry fp, not Pack fp**, so old Pack
identity is caller explicit scope declaration, cannot authenticate actual
file origin. Actual old Section::load verifies registry fingerprint,
checked origin/CRC/length/valid raw cells. Map every4096 old state exactly,
require target canonical line equal source line; any missing target rejects
whole section (including late slot), no AIR substitution or partial import.
Construct target through actual `Section::from_lines` with canonical new
registry names, verify every target raw equals the prevalidated mapping,
same exact aligned origin, canonical save and actual new Section::load
roundtrip exact. Receipt both scopes/recipe-defs/plan fp, origin, changed
numeric IDs count, source/target hash/output bytes. No old object change,
no section overwrite, no file/disk/user sample. Canonical string construction
cost measured separately; future low-memory raw checked path would require
its own codec proof, not bypass existing validation. MCS2 preserves origin
only according to pinned codec bounds, not arbitrary real game world limits.

## Validation

**11 tests pass** (5 new+6 inherited registry/hash). Directed actual synthetic
item/linked state raw reorder, missing/stack/kind/link reasons, full named
report, both scope/fingerprint identity, reserved gaps and unknown raw,
duplicate Pack rejection, recipe declarations changed, same Pack no-op,
source snapshot CRC/truncated/foreign, live unmapped and late slot no partial,
actual inventory target roundtrip, stale reverted bytes with changed revision,
wrong Pack exact assignment refusal/success new revision1, signed MCS2
origin and all4096 canonical cells, missing state late index/CRC. Max actual
synthetic1024 items+4211 states, two representations exact mapping, 400
randomized inventories against independent canonical metadata oracle.
Independent reviewer on frozen source55508117… PASS 262,144 exhaustive
lookup checks across both u16 domains & two representations incl holes,
4,000 actual inventories (2,723 exact target/commit and1,277 unchanged
unmapped refusal), 128 extreme signed MCS2 sections (348,160 exact canonical
cells and43 unmapped late refusals), recipe-declaration hash same across raw
reordering. Exact content scope/revision not object-instance identity
explicitly confirmed. No actual user saves. Independent raw review recomputed all 1,008 timing
rows/504 pairs,108 CPU/wall statistic sets with exact plan identity, work
and result digests,18 actual requested allocation records; approved.

## Synthetic host benchmarks

Three actual assembled immutable old/new fixture pairs, names/versions and
IDs changed, same declarative schema. Small1 package×32 items/32 extension
states; medium4×64 items/256 extension states; max8×128 items/512 extension
states (=1024 items,4096 extensions+115 builtins). Old version1→new2, per
package new item i000 and removed last old item, shifts raw IDs; new state
s512 etc and removed old s000; selected stack/kind/link changes and exact
remaining canonical links. Declared recipe counts also change (same canonical
name, different input qty). Synthetic only, no real mods. Exact selected
loaded mapping, unchanged/missing status via independent canonical name
oracle; build actual old/new Pack outside measurement. Output raw includes
plan fingerprint across all phases. Actual compile/lookup memory tracked
separately. Linux x86_64 Xeon Platinum8573C shared Dot cloud, Rust1.97.0
LLVM22.1.6, `-O -C overflow-checks=yes`, pinned CPU5/8 logical affinity.
12 balanced alternating AB/BA per case/phase/CPU. **1008 timing rows /504
paired groups**, 18 allocator records. Thread CPU and wall separately.
Raw rows exact matched scopes/count/digests; percent is paired median,
nearest-rank P95=max12, worst pairs and wins/ties in `summary.json`.
Host timing noise/negative results retained, no actual ARM performance;
Android ARM64 library/probe object compile-only. Do not claim FPS or power.

### Scoped raw mapping lookup

Same100k queries per sample verified against separately precomputed exact
canonical oracle, checked scope every query; local present items, random
items/states/mixed with explicitly valid old mapped/unmapped and injected
unknown raw/gap/foreign scope. Actual plan constructed outside timed lookup;
returned result type/reason, hits/digest matched. CPU change direct vs sorted
(negative less, CPU5 / CPU8):

| Case (item,state rows) | local items | random items | random states | mixed |
|---|---:|---:|---:|---:|
|small (32,147)|−57.83% / −34.18%|−50.15% / −33.14%|−11.62% / −23.85%|−30.61% / −46.58%|
|medium (256,1139)|−66.63% / −57.10%|−65.71% / −51.84%|−58.18% / −61.08%|−59.14% / −56.74%|
|max (1024,4211)|−65.82% / −64.62%|−63.24% / −69.91%|−49.91% / −71.02%|−64.22% / −68.25%|

Max mixed 12/12 wins each affinity; actual medians44.10 /16.13 ns per
checked query direct vs136.64 /54.66 ns sorted; paired worst −15.03/−15.94%.
Max random state10/12 and12/12 wins, adverse worst +12.15% CPU5.
Small random state7/12 each and noisy tails up to +53%, and local item
CPU8 worst +180.86%; don't treat all shapes as universally faster.

### Cold build / inventory / section actual paths (not just lookup)

Plan build actual canonical resolver/validation/hash/index construction;
independent expected rows and source Pack construction outside measured.
Inventory128 actual 64-slot dry-run+in-memory replacement transactions per
sample, mapped fixtures only; exact source copy unchanged before commit,
exact independently constructed target slots/new fingerprint/output bytes
and revision checked. Prepare/commit measured separately; input creation
outside. MCS2 eight actual full sections (32768 cells total) conversion
per sample with synthetic mixture canonical common states, exact old/new
expected bytes/origin/mapped count, no actual file writes. CPU total direct
vs sorted:

| Case | plan build | inventory prepare+commit | MCS2 conversion |
|---|---:|---:|---:|
|small|−8.74% / +0.70%|+22.04% / −40.04%|−16.87% / −1.27%|
|medium|−3.07% / −13.63%|+79.93% / −18.72%|−14.27% / −3.98%|
|max|+20.77% / +2.79%|+4.46% / +30.17%|−19.40% / −17.70%|

Max mixed lookup strong but no robust cold build/whole inventory speedup;
max inventory direct CPU median6.48/2.97 ms vs6.78/2.08 ms sorted per128
transactions, paired worst +127.74/+130.05%. Medium inventory noisy adverse
+435.44% / +30.77%. Plan build adds row→direct table copy, max +20.77/2.79%
median; no direct cold startup claim. Whole MCS2 conversion direct CPU max
median45.98/32.77 ms vs64.78/33.73 ms for8 sections, paired 9/12 and10/12
wins but adverse +120.75/+47.03%, not general speed claim. Actual canonical
string parse, safe target construction, hashing and copies dominate vs
raw index timing. This is source-only validation path, not realtime save
streaming. Preserve these limitations and all raw results.

### Requested memory (separate allocator probe)

Input Packs/fixtures excluded; track actual table construction validation
and final retained capacity, then same scoped lookups (zero alloc/realloc).
Input/target scope refs and inline fingerprints excluded, allocator internal
rounding/realloc coexistence/OS RSS not captured. `Sorted` bytes6 per row;
`Direct` bytes4 per row. Direct build retains complete staged rows until
conversion, conservative counts validated; extra transient peak measured.

| Item+state rows | sorted retained B | direct retained B | sorted build peak B | direct build peak B |
|---:|---:|---:|---:|---:|
|32+147|1074|716|2754|3278|
|256+1139|8370|5580|20482|24526|
|1024+4211|31410|20940|77090|91886|

Max direct retained **−33.33%**, construction peak **+19.19%**; compact
index direct cannot imply lower all-stage peak. 18 allocator rows also
record additional actual inventory/section conversion (prebuilt plan and
Pack excluded): inventory source/target snapshots300+300 B retained while
prepared, exact old compare temporary third300 B => **900 B requested
peak**, 3 allocations, then zero after commit. Target Inventory fixed inline
not counted; source objects also inline. MCS2 new output8248 B retained,
full additional peak98,360 B incl existing Section vectors, canonical line
reference array, target validation/copy; max case8067 allocations+7984
reallocations from actual parser/construction. No raw bypass, but safe
checked canonical conversion could be future optimized against exact same
fingerprint/IDs/bytes oracle. Both representations same conversion backing;
all observed net heap after drop zero. No claim of zero allocations in
actual prepare/codec paths (only isolated lookup). `lookup_allocs` fields
apply plan operation; inventory/section explicit allocation counts shown.

Keep baseline sorted as explicit alternative and choose direct only for
bounded frequent raw lookup where construction peak allowed; no automatic
mode switch. Dry-run is strict, not automatic migration; plan complete named
unmapped report can guide explicit future decision. Actual whole-world
transaction, disk commit/recovery, external mod behavior and user data
safety require independent future validation/authorization.

## Reproduce (from this directory)

Use `RUSTC` compiler with Android aarch64 std. Verify exact pinned dependencies
before building. No new external deps, no generated assets or game files.

```sh
sha256sum -c results/source-inputs.sha256
D=$(mktemp -d)
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --test migration.rs -o "$D/test"
"$D/test"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --crate-name native_migration --crate-type rlib migration.rs -o "$D/libmigration.rlib"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes probe.rs --extern native_migration="$D/libmigration.rlib" -o "$D/probe"
for cpu in 5 8; do for mode in lookup build inventory section; do taskset -c "$cpu" "$D/probe" "$mode" > "results/${mode}${cpu}.csv"; done; done
"$RUSTC" --edition=2024 -O -C overflow-checks=yes alloc_probe.rs --extern native_migration="$D/libmigration.rlib" -o "$D/alloc"
taskset -c 7 "$D/alloc" > results/alloc.csv
"$RUSTC" --edition=2024 -O -C overflow-checks=yes example.rs --extern native_migration="$D/libmigration.rlib" -o "$D/example"
"$D/example" > results/example.tsv
python3 summarize.py
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --target aarch64-linux-android --crate-name native_migration --crate-type rlib migration.rs -o "$D/libmigration-arm.rlib"
"$RUSTC" --edition=2024 -O -C overflow-checks=yes --target aarch64-linux-android --emit=obj probe.rs --extern native_migration="$D/libmigration-arm.rlib" -o "$D/migration-arm64.o"
```

Affinities logical CPU IDs on shared host; adjust where unavailable. Exact
results and negative timing/peak tradeoffs preserved; no user credentials,
raw saves, proprietary game assets or deployment.
