# Narrow, explicit Java crafting JSON → original native recipe port

This is a source-only import/validation study toward **ported native data
packs**, not Java mod execution or general Minecraft compatibility. It
converts a caller's original/authorized small JSON recipe declarations to a
candidate NRECIPE1 document for a separately assembled native NMOD1 Pack.
The actual existing Rust `native-mod-recipes` registry is the final
authority for names, direct dependency, stack bounds, ambiguities, cycles,
pack fingerprint, immutable lookup and atomic inventory mutation. No
executable foreign code, JAR extraction, network, resources/assets, world
mutation, automatic package install, app, or production default is added.

## Narrow 1.21.8 shape

Official [Minecraft Java 1.21.2 release notes](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-21-2)
describe the simplified exact item-string ingredient syntax; later
[1.21.5 release notes](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-21-5)
document additional recipe and component changes. This bridge accepts
only the following intentional subset; acceptance of a JSON shape is
not a demonstration of vanilla mechanics compatibility.

- Explicit, injective exact source item ID → native namespaced target item
  mapping tied to the exact assembled native Pack fingerprint and explicit
  native owner. No raw numeric cast, automatic namespace mapping, or source
  package fetching. The mapping explicitly declares
  `plain_exact_items_no_remainder_or_components`: the operator must have
  verified that the chosen item semantics are appropriate for this native
  port. The tool cannot infer Java item remainders, custom behavior or
  components from an ID string. It never claims to preserve such behavior.
- Exactly `minecraft:crafting_shaped` and `minecraft:crafting_shapeless`;
  exact modern item-string ingredients, plain result `{"id":...,"count":...}`
  (default count1). No tags, lists of alternatives, old item/tag objects,
  components, tools, durability, container remainders, unlock/advancement
  behavior, smelting, custom recipe type or plugin code. Unknown fields or
  unsupported data refuse the entire import.
- Shaped tight rectangular1..3 geometry, including inner empty cells;
  no silent trim or rotation. The mapping chooses allowed target 2×2/3×3
  grids and whether to horizontally reflect. This is an explicit native
  port policy, not an independently proven vanilla shape match. Translate
  to each fitting grid position and deduplicate identical variants within
  one logical rule, exact surrounding empties. Expanded rows have
  deterministic owner-prefixed identities. Shapeless repeated exact item
  strings aggregate quantity. The actual native registry rejects every
  old/new geometry/bag ambiguity or cycle rather than selecting a winner.
- Optional category/group/show_notification are recipe-book UI metadata
  only. They are accepted under explicit mapping policy
  `omit_recipe_book_ui_only` but not carried into the native registry.
  No arbitrary extra metadata or silent gameplay component loss.
- Input bounds: 16 KiB/recipe JSON, 64 KiB map, at most128 input recipes,
  1,024 explicit item mapping entries, 512 B/expanded line, ≤1,023 generated
  rows/64 KiB document. Strict duplicate/UTF8/type checks, regular files
  only with symlink/FIFO refusal; no archive extraction or path guessing.

## Reproduction and actual evidence

Two authored fixture recipes use vanilla item names as data. Their
patterns and outputs are original test declarations, not copies of a
third-party recipe or claim that the original vanilla recipes were changed.
The native test Pack declares six original plain items; explicit mapping
remaps the authored names. Run the test with trusted already-installed
Rust (no downloads):

```sh
RUSTC=/path/to/verified/rustc CARGO=/path/to/verified/cargo \
  OUT=/private/new-recipe-port-build ./run.sh
# Add ARM=1 NDK=/path/to/verified/ndk for compile-only ARM64 API29.
```

The importer produces [candidate NRECIPE1](results/candidate.nrecipe).
Actual native registry validation yields 11 exact rows. The independent
grid oracle enumerates all 19,764 exact combinations of empty/paper/stick
across2×2/3×3; 10 translated/reflected matches and no extra match.
Actual native inventory apply consumes exact authored ingredients, inserts
the exact output, and insufficient ingredient leaves slots and revision
unchanged. Four test groups include malformed/unmapped/unsafe/duplicate/
unsupported JSON, deterministic mapping, actual native wrong-fingerprint/
unknown-item/duplicate/shape-bag ambiguity/cycle refusal. ARM64 API29
validator cross-linked but not run on Android.

The actual already-authorized local pinned vanilla 1.21.8 server loaded the
two *same original JSON files* in a fresh private GameTest pack: 1,407
baseline recipes → 1,409 loaded recipes, exact positive adjacent GameTest
exit0 and clean shutdown. See [aggregate result](results/vanilla.json).
This is independent loader evidence, **not vanilla crafting-result parity**:
no Minecraft player or crafting GUI was driven. The Rust inventory tests
exercise only the explicit native port semantics. The executable/world/XML/
logs are private and not included. To reproduce explicitly using your
already-authorized exact local vanilla server and after accepting its EULA:

```sh
python -B run-vanilla.py --server /private/pinned/server.jar \
  --work /private/new-recipe-gametest --accept-eula
```

The runner requires the exact local pinned server SHA-1/size, makes a fresh
mode-0700 directory and never overwrites a universe; no server download.
The official GameTest wrapper proves positive control and loader count;
no network isolation or game/client performance claim. A future import
workflow should return supported/unsupported recipe declarations with
explicit migration and item mapping, not advertise native compatibility
for arbitrary modpacks or behavior-bearing mods.
