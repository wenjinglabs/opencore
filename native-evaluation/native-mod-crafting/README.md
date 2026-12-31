# Native mod crafting — atomic pack-scoped inventory slice

**Isolated original Rust runtime foundation for the declarative NMOD1 pack.
Not in APK/default gameplay, not Java mod execution, not full Minecraft
crafting.** Imports the actual preceding native-mod-manifest source/Pack and
BoundItem, uses the original synthetic sample with two custom block-linked
items and one shapeless recipe. No other engine, global ID casting, scripts,
callbacks, copyrighted game or mod assets, network or world files.

## Exact state, bounded transactions

- At most 64 active slots (zero valid). Each private inline slot is 4 bytes:
  checked manifest-local raw u16 item code, u8 count, zero reserved byte;
  raw=0/count=0 empty, invalid raw/count combinations rejected. Inventory
  stores **one** 32-byte assembled pack fingerprint; fixed 256-byte slot array
  (even shorter active inventories reserve it), total Rust object 304 bytes
  measured on host, including revision/count/padding. No per-slot fingerprint.
- All item API calls validate the supplied Pack fingerprint and BoundItem
  identity using Pack::item; bind_raw explicitly resolves code in this exact
  pack. Raw codes from unrelated packs/inventory or registry IDs are not
  automatically coerced. Item max stack is declared 1..64; operation count
  positive ≤4,096 (64 slots ×64), never truncated. get_slot resolves its
  exact checked BoundItem. Constructor from_slots validates every slot.
- Insert fills compatible non-full stacks in ascending slot order, then
  empty slots ascending. Remove consumes matching stacks ascending, empties
  slots when count reaches zero. Transfer plans both source and destination
  in separate fixed stack arrays, commits both only on success and returns
  exact moved count. Source/dest cannot alias (exclusive Rust borrows).
  No partial transfer, silently dropped items, implicit overflow stacks or
  eviction. Unsuccessful count/space/fingerprint/ref errors keep both states
  and revisions unchanged.
- craft_exact checks the supplied one-craft shapeless multiset through the
  immutable manifest index (order-independent, no extras or duplicate keys).
  craft_named resolves only an existing declared recipe. Private execution
  consumes exact ingredient counts in canonical ID order, then tries exact
  output insertion on resulting **scratch** slot plan. A newly freed input
  slot may take output. If insufficient ingredients or output room (including
  per-item stack cap), whole operation rejects, including previously planned
  removals. Commit only after successful consumption AND output fit. Return
  exact declared output BoundItem/count and total consumed. Manifest already
  rejects output self-input/reversible recipe graph cycles/ambiguous recipe
  multisets; runtime defensively checks recipe shape/counts and output not
  among inputs. No shaped recipes, grids, auto-crafting, tools, durability,
  tag substitutions, crafting containers, player/world effects or behavior.
- Process-local revision increments only after real commit; wraps at u64 max.
  No logical mutation on failed operation. Scratch: one 256-byte plan array;
  transfer two plans 512 bytes. An optional explicit Indexed craft path
  builds up to nine u64 masks (72 extra bytes) once from initial plan and
  visits set bits in ascending index. Same exact recipe/input/output logic;
  Scan remains default.

## NMIN v1 checked snapshot (independent, no filesystem I/O)

Header 40 bytes: ASCII NMIN, version1, zero reserved byte, u8 active slot
count (0..64), zero reserved byte, 32-byte pack fingerprint.
Each active slot 4 bytes: raw u16LE, count u8, zero reserved byte.
Trailing CRC32/ISO-HDLC little-endian over header+slots. Exact total
44+4N bytes (44..300). Invalid version/length/slot bound/CRC/fingerprint,
unknown raw item, zero/nonzero inconsistencies, reserved bits or stack
overflow reject. All valid slot order and counts roundtrip, no implicit
sorting/repacking or item reinterpretation. Snapshot omits process revision,
new load starts at 1; explicit restore requires same pack and active slot
count, bumps revision only if logical slots changed. Bad restore unchanged.
No claim of on-disk crash atomicity; caller would implement safe file writes.
Fingerprint detects schema mismatch (not signature/trust).

## Validation and measured cost

12 unit tests pass (7 crafting tests + 3 source-coupled v1 registry +
2 SHA suites). Exact sample recipe and counts, order of removal/insertion,
full output rollback, partial input rollback, newly freed slot success,
cross-pack bound rejection and stale/raw errors, exact maximum 4,096 items,
same-output/cyclic recipes rejected by manifest, NMIN byte roundtrip and
malformed/CRC/limit/fingerprint restore rollback.
12,000 randomized nine-ingredient inventory layouts independently computed
using public slot values, compared full final slots, return status/counts
and revisions for reference/scan/index (error leaves old state untouched).

ARM64 Android object compiles, not executed on Android. Independent review
results documented separately once complete.

host.csv: synthetic fixtures using real immutable packs. Linux x86_64
Xeon Platinum 8573C CPU4, Rust 1.97.0 opt-level=3 codegen-units=1.
8 scenarios ×18 alternating AB/BA pairs, 4,096 transactions per sample;
each starts from cloned identical fixed-size inventory (clone cost included).
A = scan each ingredient, B = ephemeral ingredient-slot masks. Same public
recipe lookup, count validation, all-or-nothing commit and exact final slot
order/revision/result/digest. Independent oracle above, each sample final
outcome checked. All success output/consumed counts respectively 1/2 for
single recipe and 4/27 for nine-ingredient; failed output/partial consumes
none. Thread CPU and wall measured, no Android FPS/process RSS/energy claim.

| Case | Scan median ms | Index median ms | Paired index/scan CPU change |
| --- | ---: | ---: | ---: |
| Single ingredient early | 0.191 | 0.257 | +28.9% |
| Single ingredient late | 0.531 | 0.595 | +11.9% |
| Single ingredient no output room | 0.284 | 0.503 | +79.5% |
| Nine ingredients early | 0.667 | 3.542 | +191.6% |
| Nine ingredients spread | 1.488 | 1.774 | +17.7% |
| Nine ingredients split across slots | 1.613 | 1.645 | -1.1% |
| Nine ingredients incomplete | 1.183 | 1.440 | +29.8% |
| Nine ingredients no output room | 1.441 | 1.670 | +24.5% |

Positive means slower. Split only 10/18 index wins and P95 +14.9%;
worse P95/regressions in other nine-ingredient cases. **Reject index as
default.** Scan simple and fixed memory; extra 72-byte scratch masks have
no reliable overall benefit at ≤64 slots. No extrapolation to full game,
Android, large inventory or commercial use. Object/plan capacities are
exact Rust inline sizes, not total stack frames, process RSS, registry
allocation or physical memory; saved bytes and caller snapshots separate.

Run:

    RUSTC=/absolute/path/to/rustc CPU=4 ./run.sh
    python3 summarize.py host.csv

No private saved world required; sample and all benchmarks original/synthetic.

Independent source oracle `independent_oracle.rs` (Rust 2024,
`-O -C overflow-checks=yes`) covers 120,000 atomic operations, 47,681
no-change rejects, 62,620 exact revision commits, 19,011 exact successful
crafts and all 65,536 raw NMIN code possibilities, including independent
CRC/byte order and cross-pack rejection. Root repeated the oracle on the
frozen source. No native gameplay or disk mutation implied.
