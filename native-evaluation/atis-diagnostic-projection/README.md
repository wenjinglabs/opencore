# Exact ATIS Minecraft-name diagnostic cube projection

**Isolated source-only diagnostic. Not activated as gameplay or integrated
into 0.17.** Existing original streaming/game policy remains unchanged.
This is not Minecraft rendering, collision, texture/lighting, mod support,
world import/playability or a promise to run a Java modpack. No game assets,
Minecraft binaries or world files are included. The only policy is this
explicit, separately named diagnostic projection of three exact canonical
literals from validated ATIS identities:

- minecraft:air with verified empty property list = known air.
- minecraft:stone and minecraft:dirt with verified empty property lists =
  diagnostic opaque unit-cube geometry in neutral original colors.
- **Every other exact identity is unsupported**: cave/void air, grass even
  with a valid stored property, nonempty properties on the three approved
  names, fluids/partial/transparent/mod states, original gameplay names.
  Storage builtin mapping or numeric raw ID does not grant projection
  permission. No property default fill, conversion or coercion.

Immutable ImportedSection views classify each distinct local palette entry
once (one byte per entry), retain only that derived class array and borrow
exact packed indices. Provided face neighbors (+X,-X,+Y,-Y,+Z,-Z) must
have exact signed aligned origin and registry fingerprint. Missing or
unsupported neighbor is **not** air: only a known diagnostic solid facing
known literal air emits a face; known solid hides the directed face;
missing and unsupported separately defer it. Unsupported center cells are
counted but emit no geometry, without claiming they are empty, solid or
walkable. No changes to borrowed sections/identities, no Game/session
activation or write API. Local positions 0..16 are exact integer positions;
no distant global f32 math. Face order y,z,x, axis order as above, two CCW
triangles per face, original neutral RGB stone [0.62,0.64,0.65], dirt
[0.54,0.43,0.32], six arbitrary diagnostic shade multipliers. No actual
Minecraft colors/texture/light reproduction.

Each emitted vertex is 4B (xyz u8 + material/face tag0..11); checked
on-demand float RGB expansion is available. No float mesh retained by
this library. Hard maximum 4096×6×6=147,456 vertices (589,824B packed
payload/scratch capacity); caller can lower limit. Fallible bounded
geometric reserve, errors clear output and do not return partial geometry.
If caller supplies a previously allocated oversized Vec for a valid lower
limit, release it and reject, no silent truncation. No unsafe code in
projection library. Unknown boundaries are not assigned a sky/collision
interpretation.

## Reproduce

Use verified Rust/Cargo1.97, existing local path-only dependencies and
offline Cargo. Set CARGO_TARGET_DIR to a scratch directory (not repository).
```sh
export CARGO_TARGET_DIR=/tmp/atis-projection-build
cargo test --offline
cargo build --offline --release
"$CARGO_TARGET_DIR/release/atis-diagnostic-probe" authored
"$CARGO_TARGET_DIR/release/atis-diagnostic-review"
CPU=6 # select an available pinned host CPU
taskset -c "$CPU" "$CARGO_TARGET_DIR/release/atis-diagnostic-probe" bench > /tmp/bench6.csv
# repeat on another available affinity
python3 summarize.py
```
The actual-data command is **only for the earlier explicitly authorized
local closed 1.21.8 normal-world fixture** (DataVersion4440, exact nine
selected chunks, same closed files as prior ATIS audit). No fetching,
server invocation, writes, screenshot or private raw data output.
```sh
"$CARGO_TARGET_DIR/release/atis-diagnostic-probe" actual /authorized/closed/smoke-world
```
Reads strict bounded Anvil via nofollow/nonblock checked regular closed
region metadata, existing bounded inflate/NBT parsers, actual import,
lean canonical ATIS encode/decode. Every identity/mapping/fingerprint
compared against original import in memory before geometry. Aggregate
only after all216 sections/884736 exact cells checked; no actual raw
identities, positions, fingerprints, arrays, ATIS payloads or rendered
images written/printed. The runner retains at most216 decoded sections,
16MiB payload/class-cap guard, existing region/inflate limits; separate
temporary encoded/import, raw region/NBT, descriptors/headers/allocator
and QA oracle storage are not inferred from retained payload metrics.
This is host-only closed-file QA, not a live-world race-safe reader.

ARM64 API29 cross-link of actual authored Anvil→ATIS→projection path
requires explicit verified NDK C compiler and archiver (the inflate
dependency refuses host C objects in cross-builds):
```sh
export NDK_LLVM=/path/to/ndk/r27c/toolchains/llvm/prebuilt/linux-x86_64/bin
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$NDK_LLVM/aarch64-linux-android29-clang"
export CC_aarch64_linux_android="$NDK_LLVM/aarch64-linux-android29-clang"
export AR_aarch64_linux_android="$NDK_LLVM/llvm-ar"
export RUSTFLAGS="-Clink-arg=-Wl,-z,max-page-size=16384 -Clink-arg=-Wl,-z,common-page-size=16384"
cargo build --offline --release --target aarch64-linux-android --bin atis-diagnostic-link
"$NDK_LLVM/llvm-readelf" -h -l -d "$CARGO_TARGET_DIR/aarch64-linux-android/release/atis-diagnostic-link"
```
Actual AArch64 executable links libz, four 16KiB PT_LOAD alignments;
compile/link only, no ARM runtime/device.

## Exact correctness

Five unit tests passed; authored regions encoded through actual
Anvil/NBT/import/ATIS validation. Own 96 neighborhood projections /
393,216 cells /984,222 ordered vertices exact against separate direct
identity/Euclidean edge/tangent oracle, RGB bit equality, both triangle
winding, direct-vs-cached output capacity equality. Empty/full stone/dirt,
all unknown, sparse/checker/mixed/layered, every axis and missing side,
negative/positive signed full-section extent, wrong-neighbor and tiny
cap. Independent separately authored ATIS byte/CRC review ported as
src/bin/review.rs:90 distinct 7-neighbor cases/1,244,580 exact ordered
vertices,45 bounded cap refusals and90 wrong-origin refusals, RGB/winding.
No original policy changes.

Actual authorized closed data (source cells and independent raw NBT
aggregate and geometry oracle agree exactly):

| Diagnostic-only class or face | Count |
|---|---:|
| Exact literal empty-prop air | 594,663 |
| Exact literal empty-prop stone | 88,139 |
| Exact literal empty-prop dirt | 6,737 |
| Unsupported exact identities | 195,197 |
| Known emitted directed faces | 4,609 |
| Hidden supported-directed faces | 506,128 |
| Deferred missing-neighbor faces | 8,323 |
| Deferred unsupported-neighbor faces | 50,196 |
| Emitted ordered packed vertices | 27,654 |
| Sections with any projected geometry | 35 /216 |

Every directed face of the 94,876 diagnostic solid cells classified
exactly once: 569,256 total dispositions. Actual geometry intentionally
partial; a section with no emitted vertices may contain hidden or
unsupported states, not proof of empty playable space. Maximum projected
section4,530 vertices; reusable candidate scratch cap8,192×4=32,768B.
All216 exact compact imported payload backings218,887B, per-local-entry
classification backing1,176B; max single imported payload4,807B. Lean
ATIS encoded total224,167B. QA also holds separate reference scratch to
compare; capacities exclude whole-process RSS/allocator/other data.
No real world changed, no gameplay activated. Independent raw NumPy/NBT
audit kept in private scratch only; aggregate output in results.

## Repeated diagnostic CPU benchmark

Direct A intentionally reads exact canonical name/properties for every
center/neighbor access; cached B uses **same identities/geometry**, one
immutable local-entry class table, no bit reinterpretation or shape
simplification. Same warmed output capacity and bit-exact digest/stats.
View setup is one-time outside timed repeated mesh builds (class backing
16–112B in authored views), so not end-to-end import/one-off latency.
16 alternating AB/BA pairs ×7 authored cases ×2 affinities=224 pairs.
Each sample64 or128 builds; measure caller thread CPU and wall separately.
Raw times and absolute microseconds/build in results; host x86_64 shared VM,
not phone FPS, battery, GPU or sustained frame-time results.

| Case | CPU6 direct→cached µs/build | CPU6 paired change | CPU7 direct→cached µs/build | CPU7 paired change |
|---|---:|---:|---:|---:|
| Sparse | 275.82→34.02 | -87.4% | 437.35→47.46 | -89.3% |
| Full known-neighbor | 1831.06→237.43 | -87.8% | 2593.42→357.95 | -87.3% |
| Full unsupported-neighbor | 2146.57→304.06 | -87.7% | 1846.48→243.45 | -87.5% |
| Full missing-neighbor | 1707.41→226.09 | -87.2% | 1990.71→230.95 | -86.8% |
| Checker | 1232.25→288.87 | -76.5% | 1535.22→384.83 | -74.9% |
| Mixed | 426.97→61.87 | -86.3% | 436.18→61.58 | -86.1% |
| Empty | 262.49→27.91 | -89.8% | 349.56→23.96 | -92.8% |

All224 paired caller-CPU wins, same mesh capacity and ordered geometry.
Sparse1,620 vertices/cap2,048 (8,192B); full known9,216/cap16,384
(65,536B); full missing/unsupported zero geometry and allocation; checker
69,396/cap131,072 (524,288B). Do not infer Minecraft/launcher whole-game
speedup from caching exact diagnostic classification. No production enablement.
