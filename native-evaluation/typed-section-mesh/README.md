# Compact typed-section opaque-cube mesh experiment

**Original geometry, isolated source-only experiment. Not in the gameplay APK,
not a full Minecraft renderer or compatible mod engine.** The module consumes
the actual typed SectionView/Neighborhood and 72-state checked registry from
section-world/section-view. It does not change them. No Minecraft textures,
models, images, assets, audio, or private world data are included.

## Exact subset and seam policy

- Air/cave air/void air (0..2) produce no cube surfaces. Stone, dirt, sand,
  emerald block (3..6) are fully opaque cubes. X/Y/Z oak logs (9..11) are full
  cubes while preserving the exact typed variant and directional abstract
  material role: end face along the log axis (2), sides (1). Other supported
  full-cube abstract material role = 0. No texture selection or model/lighting
  claim. Grass variants, leaves, levers, snow, or any other registry states
  outside this explicit subset reject: no flattening shapes or pretending
  translucency is opaque.
- Preflight validates every center cell and all needed face-adjacent neighbor
  cells (a neighbor cell is needed when its own opposite center face is
  occupied). Unsupported center or relevant seam occluder returns a structured
  local error before touching the output. Unrelated neighbor interior is not
  sampled; unsupported neighbor beside an empty center cell is irrelevant to
  this section's geometry. No partial substitution.
- Only faces owned by this section are emitted; known opaque adjacent cells
  occlude. An absent/outside-world neighbor remains unknown, not air: set the
  exact deferred face bit in a six-face mask and do not emit that face. Caller
  would need a future neighbor-loaded invalidation and atomic mesh publication
  policy; this prototype does not implement one.
- Quad = 8 bytes: local u8 plane origin (x,y,z), width/height in in-plane
  u/v axes, face ordinal (+X,-X,+Y,-Y,+Z,-Z), full state byte and abstract
  material role. Plane coordinates span 0..16 inclusive. u/v axes X→z/y,
  Y→x/z, Z→x/y. Integer corners are CCW viewed from outside. The caller can
  derive triangles (0,1,2),(0,2,3); no actual GPU buffer/texture/shader.
- Face discovery, type checking, state/role merge key and exact deferred
  6×16×u16 mask shared by both reference (one compact unit quad per visible
  face) and greedy (width-first deterministic rectangle merge of equal
  state+direction; not promised globally minimal). Uniform known centers skip
  all internal planes in **both** paths. Uniform known-air full boundary can
  directly emit a single full quad in greedy; uniform unknown boundary sets
  all deferred bits. Dense path sweeps unit masks. Caller-owned reusable
  Mesh retains its Vec capacity between builds.

## Correctness and actual data (aggregate only)

8 tests passed: 5 mesh tests (all 7 supported cube IDs incl log orientation,
all 62 unsupported states reject transactionally, relevant vs irrelevant
unsupported seam cells, all-air vs known opaque vs unknown boundary, exact
checkerboard, mixed random center/neighbor views, sparse world save/reload)
and 3 source-coupled registry tests. Independent oracle enumerates per-cell
six directions, expands every quad back to individual owned unit faces,
checks material/state/normal, duplicate absence, triangle winding/area,
and exact deferred cell/face set. Both unit and merged paths must equal it.
Separate independent review passed 320 neighborhoods / 732,434 exact owned
and deferred faces in both paths, independent raw-8/CCW/material-role decode,
and 558 transactional unsupported-state refusals across center and all six
needed seam directions (unrelated interiors deliberately ignored).

The private supported-marker section from a successful saved MC 1.21.8
server run was supplied locally through private_probe.py/private_probe.rs
to the existing checked typed registry. No raw private section or raw derived
mesh is in this repository. Rust checked exact MCSR sidecar roundtrip and
both geometry paths against the same independent oracle. Aggregate result:

- 4,096 cells, 4,087 air, 8 stone, 1 dirt.
- 30 known oriented unit faces; 0 deferred (the blocks are interior, not
  because missing neighbor sections were treated as air).
- Reference 30 quads = 240 logical quad bytes; merged 14 quads = 112 logical
  quad bytes (-53.33%). The fixed deferred mask adds 192 bytes to either
  output. This proves exact limited geometry, **not** visual, mod, gameplay,
  redstone, lighting or arbitrary stored-state compatibility.

To reproduce the actual check privately, pass the authorized complete
section JSON to the script; it constructs bounded canonical state rows on
stdin, invokes the real registry parser and prints aggregate JSON only.

## Matched host diagnostics

host.csv: 7 synthetic scenes ×18 alternating AB/BA paired samples,
rustc 1.97.0, opt-level=3, codegen-units=1, Linux x86_64 Intel Xeon Platinum
8573C CPU4. A = unit quads, B = greedy. **Same expanded geometry**, exact
typed support, seam policy, mask discovery, uniform shortcut, 8-byte unit
packing for both. Each scene checked against independent oracle before
timing, final timed outputs checked exactly against the reference for its
partition. One warm build outside timing; capacity reused. Thread CPU and
wall logged. 4,096 rebuilds/sample for full uniform scenes, 512 for mixed
uniform seams, 64 for dense scenes. Scene-specific absolute times are
not directly comparable, and these are mesh builder tests not rendered
frames or phone results. Synthetic sparse scene does not contain private
positions/states.

| Fixture | Known unit faces / deferred | A→B quads | A→B backing bytes* | Median paired CPU B/A |
| --- | ---: | ---: | ---: | ---: |
| Uniform stone, known air | 1536 / 0 | 1536→6 | 16576→256 | -99.3% |
| Uniform log, unknown all | 0 / 1536 | 0→0 | 192→192 | -0.1% |
| Uniform log, mixed seam | 921 / 512 | 921→123 | 8384→1216 | -2.8% |
| Synthetic dense terrain | 528 / 115 | 528→74 | 8384→1216 | +13.3% |
| Sparse3 synthetic | 40 / 0 | 40→12 | 704→320 | +2.0% |
| Checkerboard | 12288 / 0 | 12288→12288 | 131264→131264 | +89.7% |
| Multi-material single layer | 576 / 0 | 576→576 | 8384→8384 | +11.1% |

* Reused owned quad Vec capacity ×8 + fixed 192-byte deferred mask, not
RSS, palette/section backing, allocation metadata, scratch stack (256-byte
dense mask), GPU memory, energy or whole-process usage. Logical quad bytes
are separate in raw CSV. Positive CPU difference is slower.

**Reject greedy as a universal default**. Uniform-known-air is a strong
CPU/output improvement (18/18 wins), but checkerboard never won, no
compression (P95 regression +168.6%), dense terrain +13.3% median despite
fewer quads (P95 +34.9%), and multi-material has no compression. Sparse3
P95 +12.7% and mixed seam benefit noisy. Further separate adaptive experiment
could use exact mask adjacency evidence to bypass merging planes where no
equal-material neighbors can merge; don't automatically switch before
measurement. Preserve reference as a correctness and worst-case fallback.
No actual frame/power or ARM performance evidence.

Run from this directory:

    RUSTC=/absolute/path/to/rustc CPU=4 ./run.sh
    python3 summarize.py host.csv
    RUSTC=/absolute/path/to/rustc
    "$RUSTC" --edition=2024 --crate-type=lib --emit=obj -Copt-level=3 --target=aarch64-linux-android arm.rs -o /tmp/typed-section-mesh-arm.o
    "$RUSTC" --edition=2024 -Copt-level=3 private_probe.rs -o /tmp/typed-section-mesh-private
    python3 private_probe.py --section /private/local/saved-section.json --mesh-bin /tmp/typed-section-mesh-private

Only the last command requires previously authorized local fixture data.
The ordinary host tests, measurement and ARM cross-compilation use no
actual game data. Primary context:
[original greedy meshing explanation](https://0fps.net/2012/06/30/meshing-in-a-minecraft-game/),
[bit-mask greedy meshing implementation](https://github.com/cgerikj/binary-greedy-meshing),
[original developer forum on retaining varying attributes](https://hub.jmonkeyengine.org/t/greedy-meshing-for-complex-voxel-data/28017).
No third-party code copied.

Independent source oracle: compile `independent_oracle.rs` with
`--edition=2024 -O -C overflow-checks=yes`; run to verify the independent
decoder, winding/axis role and exact owned/deferred face set, including
unsupported input transactional behavior. Root reproduced 320 diverse
neighborhoods, 732,434 exact faces and 558 unsupported refusals.
