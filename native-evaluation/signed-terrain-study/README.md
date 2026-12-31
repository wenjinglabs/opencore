# Original deterministic signed terrain generator (isolated, not integrated)

One **original** low-hill/path terrain source for the existing bounded
signed-section owner/controller. This study does not reproduce Minecraft
world generation, assets, mobs, lighting, save import, Java mods or seed
semantics. No automatic world creation, loading, teleport, persistent
write, production APK/source or default changes. Fixed generation
version is this experiment's source pin; a future durable procedural
world would need a versioned generator ID + seed plus checked edits, not
regenerate user-modified sections.

## Exact generation contract

- One supported **Y layer 0** of 16×16×16 cells per section; other layers
  fail explicitly. Section X/Z keys within ±1,875,000, matching existing
  owner origins ±30,000,000. Last maximum positive section includes
  local offsets 0..15 (origin policy as existing codec). Checked origin
  multiplication, signed Euclidean `div_euclid/rem_euclid`, no global
  f32, wrapping hash only for explicit seed/lattice mixing. Pure
  height/path coordinate helpers are safe for all i32 X/Z.
- 32-block lattice, fixed integer 64-bit mixer returns corner heights
  0..5. Exact nonnegative bilinear interpolation with floor yields top
  block Y=2..7. Interpolated real slope in either horizontal axis is at
  most 5/32 per block; adjacent floored heights differ ≤1, including
  lattice/section/negative-coordinate seams. Air above top, green
  surface or path pale grit, two brown fill layers beneath top, gray
  rock beneath those. All through exact original registry bindings.
- Seeded periodic three-block-wide gently winding path strips at global
  Z period64. Triangle phase in global X yields center offsets 0..8,
  changing by at most one block each adjacent X; consecutive strips
  overlap at least two cells. Path changes only top material (does not
  flatten or add obstacles), topology is small hills requiring jump in
  places. This is not automatic route planning, universal spawn or
  traversal proof for arbitrary modified worlds.
- All eight existing approved original state lines validated by
  canonical exact registry and fingerprint. Generated subset five
  (air, green, fill, rock, grit); no assumed raw numbering, no unknown
  state coerced into any material. Shifted registry IDs tested via extra
  unrelated state; foreign policy or missing original declarations
  rejected, invalid key/layer leaves caller buffer untouched.
- Four dense generation variants into same caller-provided
  `[u16;4096]` (8,192 B): naive per-cell exact reference, per-column
  reuse, per-row precomputed descriptor array, and **v2 tiled-column
  reuse**. Since aligned16 block section never crosses 32-grid tile,
  compute exactly four corner lattice values once per section and path
  center once per X column. Store immediate strided cells, no new
  heap backing or descriptor array. Row alternative uses 512 B
  descriptors and 64 B path-center scratch but was slower.
- Direct MCC1 candidate builds exact used-only sorted palette from
  generated column descriptors, minimal 2-bit (3–4 states) or 4-bit
  (5 states) canonical width, exact little endian header/registry
  fingerprint/origin and CRC32/IEEE existing codec. Final existing
  strict `ColdSection::parse` validates every byte/index and allocates
  owned exact snapshot; no unchecked codec constructor or format
  alteration. V2 elides only **provably generated all-air planes**
  above maximum top ≤7, filling exact air packed lane bytes.
  Dense reference+existing encode equals direct byte-for-byte. This
  specialized encoder accepts no external raw cells and cannot
  replace the general checked codec.

## Correctness and memory

384 sections, 1,572,864 independently checked cell IDs per path
(naive, columns, rows, tile-columns), full scalar/table/adaptive direct
decode exact. Separate expanded signed interpolation oracle and
surface/path formula. 4,096 adjacent seam edge pairs and all interior
adjacent height checks, 256 overlapping path strips, near/far and
signed negative lattice boundaries, shifted registry, every exact
output generated again in reverse order. MCC1 used-only cardinalities
3:1, 4:203, 5:180, sizes 1,090..2,118 B. Input-policy/invalid layer/key
refusals preserve output. No world/source data from protected game.

Actual existing `Session<true>` and **same controller** load two
explicit generated test windows: near negative and near ±30M. Two
48-step held-jump/forward controlled routes cross a section seam;
global X movement +19.760/+21.600 blocks, all 96 steps clear body.
This is controller integration proof with generated sections, not a
new engine, automatic pathfinding or rendered gameplay FPS.

Exact logical backing per section (not whole process/allocator RSS):
- All dense paths require caller 8,192 B output; tiled columns add no
  heap/descriptor array, just four 32-bit lattice values + scalars.
  Rows/direct calculate fixed 256×2B descriptors and 16×4B temporary
  road centers. Original codec retains exact 1,090–2,118 B output
  on these fixtures. Dense+one output = 9,282–10,310 B if simultaneous.
- Direct has **zero dense caller backing** in its timed arm. Building
  one encoded Vec and checked parse's owned Box may coexist;
  2×encoded =2,180–4,236 B logical maximum overlapping output
  backing, then one retained 1,090–2,118 B. No extra world/cache
  payload. Fixed descriptors512B, road64B, palette 5×16B tuple slots
  on 64-bit, used/local flags5B each, plus small scalar state.
  Existing codec parser uses up to 32B used-index bitset +512B
  dominant-count array. Compare original general encoder fixed seen
  bitset 544B +4352B raw-index map +512B dominant-count array and
  caller dense 8KiB. These are source-declared scratch/backing
  quantities and conservative coexistence, not measured stack
  high-water or malloc/PSS. Registry and final owned snapshot are
  common. No physical memory claim or generalized streaming I/O.
- Actual ARM64 API29 Rust + native link compile probe, 4 PT_LOAD
  alignment0x4000. Probe compares tiled-column+checked generic encode
  with direct bytes; not run on ARM/Android. See results/arm.txt.

## CPU experiments (host, not Minecraft/phone FPS)

Rust 1.97 optimized codegen-units=1, two independent logical pinned
CPU6/CPU7 x86_64 shared VM affinity runs. 18 alternating AB/BA pairs
per comparison per shape, 16 sections per pass, same deterministic
near/far/mixed keys and seed repeated, thread CPU and wall separately.
Warm setup, registry creation, complete cell+MCC1 parity oracle
outside timed paths. Output is black-boxed, dense buffers reused;
serialized output construction and validation included in end-to-end
encode tests.

First source v1: per-column reuse versus naive per-cell reference
-87.3% to -96.7% paired CPU across the six affinity/shape cases,
108/108 wins. v1 row descriptor fill regressed +148% to +225% vs
the faster columns (0/108 wins). Initial direct encode versus slower
rows+general encode mixed results, so **not** accepted as speed win.
Raw data and source preserved. Second v2 compares against faster
columns and tiled-column paths, not a strawman.

Median paired CPU deltas (v2; lower is faster):

| Workload | CPU6 near/far/mixed | CPU7 near/far/mixed |
|---|---|---|
| Tiled columns vs naive per-cell | -89.8/-94.3/-92.3% | -87.5/-92.6/-94.4% |
| Tiled columns vs simple columns | -10.0/-9.9/-0.4% | -21.2/-7.7/-12.2% |
| Direct MCC1 vs columns+general encode | -1.5/-15.6/-9.2% | -6.9/-5.2/-1.4% |
| Direct MCC1 vs tiled+general encode | -14.8/-16.6/-7.1% | -10.1/-7.6/-6.7% |

Tiled versus naive: **108/108 wins**, absolute median CPU per section
on CPU6 near 37.83→3.50 µs, far49.42→2.60µs; CPU7 far20.18→1.36µs.
Versus already-fast columns median gains small/noisy and some tails
regress (worst +158%): adopt nothing automatically. Direct vs the
faster tiled+general encode 80/108 wins, six median savings;
CPU6 near63.60→51.61µs, CPU7 near33.57→30.60µs. Some paired tails
remain +50.3%. Comparison against simple columns+encode also all
six median deltas negative but as low as -1.4%. No uniform tail,
FPS, physical device or thermal guarantee. Absolute timings across
v1/v2 and affinities vary with shared VM host contention.

**Decision**: retain exact tile-column generation and direct compact
known-terrain construction as isolated original-world candidates,
strong algorithmic win over naive generation, lower logical
construction backing; row-default rejected. No production switch
until independent review and explicit owner/API/lifecycle, real
ARM64 device and persisted-version compatibility gates. Existing
procedural flat synthetic fixtures, streaming wrapper and APK remain
unchanged; do not imply actual Minecraft world generation.

## Reproduce

```sh
export RUSTC=/path/to/verified/rustc
CPU=6 ./run.sh /tmp/terrain-v2-6
CPU=7 ./run.sh /tmp/terrain-v2-7
V1=1 CPU=6 ./run.sh /tmp/terrain-v1-6
V1=1 CPU=7 ./run.sh /tmp/terrain-v1-7
export NDK_LLVM=/path/to/ndk/r27c/toolchains/llvm/prebuilt/linux-x86_64/bin
./run-arm.sh /tmp/terrain-arm
python3 summarize.py results/v1/host-cpu*.csv results/host-cpu*.csv
```

All **864** balanced host pairs retained, 432 each stage. Source pins
in results/sources.txt, exact verification and ARM logs retained. No
binaries, user data, raw saves or Minecraft assets in this source study.
