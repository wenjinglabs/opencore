# Original exact native recipe registry (isolated evaluation)

Data-only extension experiment over the actual original
[NMOD1 manifest](../native-mod-manifest) and
[atomic fixed inventory](../native-mod-crafting). Not actual Minecraft,
Java/JAR/plugin/script execution, Minecraft modpack compatibility, world or
gameplay hooks, tools/durability/containers, rendering, assets, network,
production 0.16, streaming, APK or user-world files.

## Bounded NRECIPE1 declarations

Exact ASCII tab-separated sidecar for an already assembled immutable Pack.
No comments, blank lines, CR, trailing empty fields or arbitrary file paths.
One unique owner document per existing package, at most32 documents,
64 KiB/document, 1024 lines including header, 512 bytes/line and 1024
combined recipes including **all** existing NMOD1 shapeless recipes.
Header ties the document to the exact canonical existing pack fingerprint,
64 lowercase hex digits. No implicit package or dependency acquisition.

    NRECIPE1    native_demo    <exact pack SHA-256 hex>
    recipe    native_demo:panel_recipe    shaped2    native_demo:panel    1    native_demo:slate_chunk=1    -    native_demo:amber_tile=1    -

Spaces in the example denote TAB. Authored executable test fixtures define
all relevant items in their original synthetic NMOD1 pack. Grammar:

- Recipe ID and output item must belong to the document's actual existing
  package namespace. Name grammar matches original canonical resource
  tokens (lowercase ASCII, ≤96 complete bytes, symbolic slash/dot).
  All input/output item names resolved through the actual immutable Pack
  item registry; input namespaces only own or **direct** declared
  dependencies (not transitively implied). Exact version/dependency/state
  identity already validated by existing Pack. No global ID cast, unknown
  item, reserved package or builtin override. Counts canonical decimal
  positive 1..64, no leading zero, additionally each item stack limit.
- Shapeless rows: 1..9 distinct exact item=count tokens, normalize order;
  repeated ingredient IDs reject. Shaped2/3 rows: exactly 4/9 row-major
  cells, each exact token or '-' empty, at least one nonempty. Geometry
  exact including empty positions and grid size; no mirroring, shifting,
  trimming, rotating, wildcard/tag/default substitutions. Same item may
  occur in multiple shaped cells, each count independently stack-checked;
  aggregate consumption up to 576 across 9 cells (u16).
- All old and new recipes resolved together. Duplicate recipe name (even
  old vs new), exact equal shape or bag key, or any shapeless key equal
  to the aggregate bag of a shaped recipe reject entire registry regardless
  of output equality. Different exact shapes with the same multiset are
  allowed when no shapeless overlap. Combined original+new item dependency
  DAG retains the conservative no-self-consumption/no-reversible-cycle
  policy of NMOD1. No priority, override, insertion-order winner or hidden
  choice on ambiguity.
- Query explicit grid has exact size/cells and aggregated bag; looks for
  both corresponding shaped and shapeless (registry ensured unambiguous).
  Exact shapeless token list lacks geometry, checks shapeless only;
  distinct tokens required. No extra/partial ingredient match, even if
  inventory happens to contain excess items. Input per-cell/token bound
  verified with actual pack-scoped BoundItem. The grid is a declarative
  one-craft request, not a physical held-item crafting container.

## Immutable lookup, identity and transaction

Canonical shallow key: 40-byte inline Rust struct, kind 0/2/3, length
(number of unique ingredients or full shape cells), zero reserved, nine
u32 words (raw pack item u16 high bits, count u16 low bits; zero empty/
unused). Bag insertion sorted exact raw item IDs; shapes preserve cell
order. Query stores bag and optional exact shape, 84 inline bytes on
measured x86-64 build, zero query heap. Scan checks all immutable recipes;
indexed path retains sorted **u16 recipe ordinals** only (2 B/recipe),
binary searches the same actual fixed keys, never duplicates keys or
uses hashes as equality. All ambiguity validation uses temporary ordinal
order in assembly (scan then drops it). Both match paths defensively
refuse any double result and produce identical bound outputs.

Fingerprint is SHA-256 of ASCII OpenCore-native-recipe-registry-v1 + NUL,
exact base Pack fingerprint (32 bytes), LE u32 total recipe count, for each
lexicographically sorted unique recipe name: LE u16 name length + name,
kind/length bytes, nine LE u32 exact canonical words, LE u16 output item ID,
u8 output count. Name/ingredient/doc order permutation has no effect,
changing pattern/geometry/count/content/base pack changes identity.
Index policy not included. Fingerprint is schema identity, not signature
or trust. Independent Python hashlib checks authored synthetic registry.

Explicit IndexPolicy::ScanOnly, Indexed, or opt-in Adaptive retaining
index for ≥32 recipes; smaller explicit adaptive instances use Scan.
This threshold is conservative synthetic host evidence below, not a
physical-device optimum or new production default. preferred_path,
match_preferred and craft_preferred follow selected storage. Requesting
indexed path on ScanOnly rejects explicitly.

Atomic apply reuses original Inventory implementation directly in isolated
build: build.rs copies existing crafting.rs into Cargo OUT_DIR, converting
only inner documentation comments to ordinary comments for include!.
No original source changes or additional runtime file writes. Private
new apply method uses original checked pack/item binding and exact
fixed-slot plan/pull/put/commit helpers. Original inventory remains a
64-slot cap with one pack fingerprint and 304 B measured object, 256 B
fixed slot-array scratch. No runtime heap, snapshot serialization or
arbitrary recipe-by-name bypass in this new registry layer. Legacy fixed
API remains original. Match exact query first; aggregate ingredient IDs
in canonical ascending order, consume from earliest matching slots,
insert output into available compatible stacks then earliest free slots,
respect actual declared stack limit. Only one commit/revision when all
consumption and output capacity succeed, including newly freed input slot
reuse. Insufficient input/output room, malformed/cross-pack/mismatch/
ambiguous/no recipe leave complete old slots and revision unchanged.
No real game/world mutation or saved inventory file operation.

## Reproduce and correctness

```sh
cargo test --offline -- --nocapture
cargo build --release --offline
target/release/native-recipes-probe synthetic
python3 -B qa/fingerprint_oracle.py --binary target/release/native-recipes-probe
target/release/native-recipes-link-probe
taskset -c 4 target/release/native-recipes-probe bench-raw > /tmp/recipes-cpu4.jsonl
taskset -c 5 target/release/native-recipes-probe bench-raw > /tmp/recipes-cpu5.jsonl
python3 -B qa/verify_bench.py /tmp/recipes-cpu4.jsonl /tmp/recipes-cpu5.jsonl
```

All input and benchmark data original/synthetic, no private or proprietary
content. Base representative package extends the original two-slate
shapeless declaration with five explicit shaped/shapeless recipes (six
combined). Compile includes actual preexisting original manifest/registry.
Test suite 12/12 (six new + six inherited): exact legacy match, shaped
position/width/property/count, cross-type ambiguity even old bag vs new
shape, duplicate/unknown/missing/transitive dependency, stack/namespace/
fingerprint/line/recipe graph conflicts, exact combined1024 recipe cap
and 1025 rejection, adaptive31/32/33 threshold identity/match parity.
Independent exact grid oracle enumerates all 4,096 2×2 cases over eight
cell possibilities plus 12,000 seeded 3×3 and two directed3×3 cases.
Independent public-slot oracle simulates 12,000 randomized atomic layouts:
7,229 successful transactions, 4,771 rejects; full slot content/status/
revision parity for Scan and Indexed. Directed max shaped576 consumes
nine full64 stacks for two exact outputs, one revision; output cap,
full no room, missing later ingredient rollback, cross-pack failure.
Independent Python canonical fingerprint/count/memory arithmetic passes.
Independent reviewer additionally checks 30,000 authored grid/bag cases,
17,816 exact matches, 9,217 exact atomic commits and 20,783 no-mutation
rejects against a separate direct slot/match oracle.

Host authored original full recipe registry→atomic inventory link probe
runs (max576). Rust1.97/NDK r27c API29 ARM64 link proof, four 0x4000
PT_LOAD segments and libc/libdl dynamic links; no phone execution, no
actual MC/modpack compatibility. Tested original source inputs SHA256
manifest.rs c49335bcef65e6b17fbeb86ff4dc73d093d96a2f442e92e771e2f58f6d62d5f1
and crafting.rs 24a242e4e29018d86d4e3f9c260208148aa3b10669c79d7581152d99e8c82938;
no production file edits.

## Memory and matched host lookup

Representative6 registry scan retained backing721 B, indexed733 B
(+12 B); Key40 B, Query84 B, Inventory304 B, transaction plan256 B
(measured inline/fixed scratch types, not total frame stack). At1024
recipes scan retained87,040 B, indexed89,088 B (+2,048 B, ≈2.35%).
Owned backing counts actual recipe Vec + name String capacities + retained
ordinal Vec; excludes shared base Pack, fixed inline registry object,
allocator/stack/RSS, temporary parser/DAG assembly allocation, caller test
data. Temporary ordinal capacity also explicitly measured.

Paired benchmark: 32,768 precomputed deterministic queries/sample, mixed
authored exact shapeless/shape2/shape3 hits and valid misses. Expected
authored recipe-name/miss verified for every test case and full result
equality before timing; repeated digest equality each batch. Two warmups,
16 alternating AB/BA CPU4/5 samples, Linux x86-64 thread CPU and wall.
Query validation, exact key construction, match and bound result included;
parse/index/fixture setup and actual inventory transaction excluded.
No phone FPS/power, whole-game or end-to-end crafting speed claim.

Final frozen raw samples, independent Python rational median/win recompute
192/192 AB/BA pairs exact (6 sizes × 2 pinned CPUs × 16 pairs). Per sample
16,364 hits / 16,404 misses; each authored case set contains one valid hit
and one valid miss per recipe. bench-raw emits bounded synthetic per-pair
thread CPU/wall/order/digests; ordinary bench mode emits only summaries.

| Recipes | CPU4 scan / indexed ns/op | CPU4 paired Δ / wins | CPU5 scan / indexed ns/op | CPU5 paired Δ / wins | Extra index |
|---:|---:|---:|---:|---:|---:|
| 1 | 47.450 / 41.419 | −11.82%, 13/16 | 96.924 / 93.988 | −11.74%, 9/16 | 2 B |
| 8 | 78.230 / 66.172 | −15.96%, 16/16 | 189.713 / 158.189 | −22.73%, 13/16 | 16 B |
| 32 | 149.194 / 77.423 | −48.65%, 16/16 | 349.327 / 218.111 | −42.66%, 15/16 | 64 B |
| 128 | 469.802 / 92.529 | −80.48%, 16/16 | 1041.849 / 249.995 | −75.01%, 16/16 | 256 B |
| 512 | 1688.057 / 117.557 | −93.26%, 16/16 | 2991.779 / 215.373 | −93.21%, 16/16 | 1024 B |
| 1024 | 3485.352 / 131.977 | −96.18%, 16/16 | 6155.835 / 290.300 | −95.09%, 16/16 | 2048 B |

Paired Δ is median of each pair's index/scan CPU ratio minus 1, not ratio
of aggregate medians. Negative is faster. Previous exploratory summary-only
trials had similar large-size wins but smaller-size variability (e.g. 8
recipes CPU5 −0.36% / 8 wins of 16). Use explicit Adaptive ≥32 as
conservative host candidate; small scans avoid extra retained bytes.
No phone/global-optimum claim and no production selection change.

Frozen synthetic raw paired samples: [CPU4](results/host4.jsonl), [CPU5](results/host5.jsonl).
