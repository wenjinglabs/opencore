# Native mod manifest NMOD1 — declarative foundation (isolated experiment)

**Source-only storage/recipe metadata, not a mod execution engine, Minecraft
modpack converter or gameplay implementation.** The format links the
existing isolated registry-v2 explicit state manifest and fingerprint.
It never executes executable foreign code, Java/JARs, scripts, native
plugins, callbacks, assets, network requests, filesystem paths, or game
actions. Only the caller's supplied bounded text is parsed. No APK or
default registry/storage/inventory changes.

## Format 1

ASCII tab-separated lines, first line required; no comments, blank lines,
CR, implicit defaults, trailing fields or unrecognized records.
A final LF is optional. Keys and names are symbolic data, not paths
(even if they contain slash/dot). This module performs no file I/O
or path resolution. Namespace lower-case ASCII with digits, underscore,
dot or hyphen; resource paths also slash. Package ID is its namespace;
minecraft and opencore namespaces reserved, no built-in override. Version
is exact canonical three decimal u16 components (no leading zero).

Each record (spaces below mean TAB):

    NMOD1  package_namespace  1.0.0
    depends  dependency_namespace  2.1.0
    block  own:block_name  storage_only
    state  own:block_name  property1=value1  property2=value2
    item  own:material  64  plain
    item  own:block_item  32  block_state  own:block_name  property1=value1  property2=value2
    recipe  own:recipe_name  shapeless  own:block_item  1  own:material=2  dependency:grain=1

- Only storage_only block declarations; every block must have at least one
  complete declared state, every state names a real own declared block.
  Registry-v2 validates exact sorted properties (no generated variants or
  arbitrary Java state IDs). Empty property lists allowed. Duplicate
  normalized states or keys reject. No model/shape/translucency/lighting
  behavior implemented or silently assumed.
- Plain items or explicit metadata link to one exact declared block state;
  stack limit 1..64 inclusive. Link does not make an item placeable yet.
  PackItemId is a separate u16 registry scoped to this pack identity, codes
  start at 256, sorted by complete item name. **Do not cast these to
  existing inventory-reference ItemId or registry StateId**; later explicit
  semantic registry mapping required. BoundItem has private id+fingerprint;
  read-only id accessor. Rebinding raw code requires exact pack fingerprint.
  This prevents accidental cross-pack alias, not malicious code authentication.
- Each shapeless recipe has a unique own recipe ID, own output and one to
  nine distinct exact ingredient item names and positive counts. Every
  input/output count ≤ that item's declared stack limit and ≤64. Inputs
  may reference own package or a directly declared dependency, never
  an unknown/transitively implicit package. Output cannot replace another
  package's item. Normalize ingredient order; repeated ingredients reject.
  Two recipes with identical normalized ingredient multiset reject even if
  outputs equal. Match only an exact one-craft multiset, not extra input,
  partial matches or inventory mutation.
- Package id/version conflicts, duplicate declarations, missing references,
  unsupported state/behavior/recipe kind, version mismatch and dependency
  cycles reject entire assembly. Topological dependency order chooses
  lexicographically smallest ready package. The minimal recipe graph also
  rejects all cycles including self-consumption/reversible conversions:
  deliberate conservative limitation pending explicit semantics for
  reversible crafting. No recipe execution or automatic crafting.
- All-or-nothing Pack creation, no mutable registry/world/inventory side
  effect if validation fails. Missing dependencies never auto-fetched.
  No manifest trust/signing or malicious-native-code sandbox implied:
  this implementation accepts declarations only.

## Bounds

1..32 packages, max 64 KiB per text, 1,024 lines including header per package,
512 bytes/line, namespace≤48 bytes / complete item or block name≤96 bytes,
31 dependencies/package, 512 blocks, 4,096 states total, 1,024 items,
1,024 recipes, 9 ingredients/recipe. State props follow registry-v2 bounds
(≤16 keys, key≤64 bytes/value≤128); exact canonical state line≤512.
Item count/stack as above. No unbounded recursion, content fetching, implicit
state Cartesian products, graph loops, or allocation based on a claimed
input length. Bounded logical inputs do not imply hard process RSS or
recoverability from allocator/OS OOM.

## Canonical pack identity

For identical declarations, input package order, record order, property
order and ingredient order do not change canonical content or identity.
Package docs sort by lexical package id; within each doc write canonical
header then sorted dependencies, blocks, states, items, recipes, always LF.
Registry-v2 sorts declared complete state lines and assigns deterministic
extension codes (IDs256+), retaining exact state mapping fingerprint.

Pack SHA-256 stream: domain ASCII OpenCore-native-modpack-v1 + NUL, 32 bytes
registry-v2 fingerprint, LE u32 canonical package count, then each canonical
document prefixed by LE u32 byte length. Identity binds version, dependencies,
state/property strings, items/stack limits/state links, recipes/counts and
registry mapping. It is **not** a signature or authorization. Changing
declarations changes identity; no cross-pack raw ID migration or built-in
inventory coercion implemented.

Original synthetic sample samples/native-demo.nmod: two fictional block
states (amber tile matte, slate chunk rough), their two block-linked items
and one shapeless trade recipe, consuming two slate chunks for one amber
tile. No copied mod or game assets. Independent Python stdlib SHA computed
these exact fixture hashes, pinned in Rust tests:

- state registry a63d3734c68f4c134175b3fc3809c35680bdf01b559a274183f15a76d99fedfd
- pack 09d92d4377e8432e875427b10da6f8d7948c867cddf69422a4fc772b137a5c27

## Validation and diagnostic host cost

11 tests pass (6 manifest + 3 v1 registry + 2 SHA known-vector suites):
sample state linkage, exact recipe lookup, canonical permutation identity,
cross-pack bound-ID rejection, dependency missing/version/conflict/cycle,
recipe cycle/multiset conflict, symbol/namespace/version grammar, unsupported
behavior, duplicate properties/state/item/recipe/block, unknown references,
stack/count and aggregate cap rejection. Independent reviewer passed
canonical reorder and dependency topo, exact state/item/multiset/mismatch,
25 adverse parser/cap/cycle/conflict/missing/undeclared cases incl hard
32 packages/1024 items; independent Python canonical documents, registry
SHA and pack SHA reproduced. Android ARM64 relocatable object compiles only,
not executed on phone.

host.csv: absolute host diagnostics, not a speed comparison to another
implementation. rustc 1.97.0 optimized codegen-units=1, Linux x86_64 Intel
Xeon Platinum 8573C CPU4, 18 batches each. Synthetic sample, medium
16 packages/512 recipe/1024 items, and max-state 8 packages/4096 declared
states. Full pack assembly includes parse/validation/graph/hash, exact
digest per sample. Preassembled lookup/match includes 65,536 precomputed
query positions with expected result digest; exact match uses metadata only.

| Workload | Median batch CPU | Operations/batch | Median CPU/op |
| --- | ---: | ---: | ---: |
| Original sample assembly | 10.848 ms | 128 | 84.8 µs |
| Medium 512-recipe assembly | 20.313 ms | 8 | 2.539 ms |
| Max-state assembly | 30.026 ms | 8 | 3.753 ms |
| Preassembled item name lookup | 5.625 ms | 65,536 | 85.8 ns |
| Preassembled exact one-recipe match | 4.081 ms | 65,536 | 62.3 ns |

CPU and wall clocks recorded; p95 in summarize.py is percentile of repeated
batch averages, not individual-operation tail. No memory/energy/FPS or
Android runtime claim; shared host noisy. No default integration or
comparison with Java modpacks. Safe future native adaptation must implement
a mechanics registry and explicit item mapping before gameplay use.

Run from this directory:

    RUSTC=/absolute/path/to/rustc CPU=4 ./run.sh
    python3 summarize.py host.csv

All inputs are synthetic and original, no private files or protected assets.

Independent source oracle: compile `independent_oracle.rs` with Rust 2024
`-O -C overflow-checks=yes`, optionally provide a temporary output directory
for canonical synthetic manifests. Root repeated deterministic identity,
package dependencies, bound item and recipe matching with 25 malformed/
limit cases; independent Python SHA-256 fixture check included.
