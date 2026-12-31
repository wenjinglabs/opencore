# Bounded borrowed Anvil NBT metadata (evaluation)

Source-only continuation of [region framing](../anvil-container) and
[bounded inflate](../anvil-inflate). No game client, assets, network, registry
mapping, native world mutation, gameplay, rendering or physical-phone result.

## Contract and implementation

- Big-endian named TAG_Compound root; exactly one complete input. All 12
  non-End NBT tag types structurally checked, including unknown nested fields,
  signed list/array counts, unsigned 16-bit string lengths, checked length
  multiplication and bounded slices. Unknown types and nonempty End lists
  fail. Array elements are raw bytes bounded by the 8 MiB input cap; every
  list entry (even fixed primitive values) consumes the same node budget as
  a named field. Root depth 0, maximum child depth 64, maximum 200,000 value
  nodes, maximum 128 declared sections, 4,096 validated cells per block
  section. No arbitrary string/path use.
- Java modified UTF-8 is deliberately **opaque bytes** for the root name,
  ignored field names and ignored string values (including encoded NUL and
  surrogate pairs). Framing does not claim UTF validation; structural skip
  needs only the bounded byte length. Only interpreted state resource names
  are canonical namespace:path lowercase ASCII; interpreted property keys and
  values must be printable ASCII, each at most 256 bytes, keys nonempty,
  up to 64 unique keys per entry. Unknown ASCII property names/values remain
  exact. No lossy conversion or Unicode decoding. Duplicate interpreted
  fields or section Y or property keys fail; unknown duplicate fields remain
  unexamined, duplicate palette entries retain their distinct original index.
- Borrowed metadata for expected chunk xPos/zPos, optional typed DataVersion,
  explicit section Y and presence/absence of block_states. Modern padded
  long-array shape checked regardless of field order. 1..4,096 palette entries,
  bits max(4, ceil_log2(palette_count)). Absent/empty words allowed only for
  singleton palette. Otherwise exact long count ceil(4096/floor(64/bits)),
  all 4,096 cell indices verified, unused padding bits not interpreted.
  Present empty raw array and absence are distinct. A light/biome-only section
  is not converted to air.
- Framing validation uses no heap allocation; chunk metadata retains one
  bounded fallible Vec of up to 128 borrowed section descriptors (requested
  capacity only, no measured allocator overhead). No per-tag AST/string/
  palette/long-array copy. Palette visitor replays already validated borrowed
  entries in stored index order, bounded stack property scratch sorted by
  byte key. No visitor or partial successful chunk escapes before complete
  validation. This is shape validation, not universal DataVersion/edition
  support, semantic state mapping, lighting, biome or entity validation.

## Reproduce

Build and run source-only Rust and Python tests on a local Linux x86-64 host:
```sh
cargo test --offline
cargo build --offline --release
python3 -B qa/test_nbt_oracle.py --binary target/release/anvil-nbt-probe
target/release/anvil-nbt-link-probe
```

The host CLI accepts only a closed local regular region basename matching the
requested region and bounded size; nofollow/nonblock + before/after file
metadata checks, not a race-safe live-world exporter. It validates region,
codec stream and NBT before any private metadata output. The binary
`metadata` frame is **private local pipe only**: NBF1 magic, big-endian x/z
and optional version, section count with signed Y/presence flags, ordered
palette raw ASCII and sorted properties (16-bit lengths/counts), explicit
long-data presence then 32-bit byte length and exact long bytes. QA compares
the whole frame and each SHA-256 locally without publishing raw coordinates,
palette content, words or digests. `framing` emits only a node count.

For the already authorized pinned normal-world closed fixture from
[normal-world workload](../mc-headless/qa/NORMAL-WORLD-WORKLOAD.md):

```sh
python3 -B qa/compare_actual.py --binary target/release/anvil-nbt-probe \
  --closed-world-dir /private/closed/smoke-world \
  --normal-workload-report /private/aggregate.json
```

## Verified results

- Five Rust test groups and four Python differential groups pass. Whole
  framing all tags, opaque MUTF, empty list types, exact 64-level/200k-node/
  8 MiB boundaries, unknown/negative/huge/truncated lengths, invalid root/
  trailing bytes, repeated/interpreted fields, missing block data, section and
  palette/prop caps, source order, all padded bit widths 4–12, corrupt last
  cell and nonzero unused padding tested. Every prefix of a small typed or
  all-tag fixture rejected when incomplete; malformed private CLI attempts
  produce no successful stdout. Borrowed references verified within the source
  byte allocation. Synthetic data only.
- Actual private independent tree decoder plus earlier closed Python Anvil
  parser agree with native output: **9/9 selected chunks**, 4 region files,
  401,853 decoded NBT bytes, 5,840 charged value nodes, DataVersion 4440 ×9,
  **216/216** complete section Y/presence and palette fingerprints, **1,176**
  exact typed palette entries, **81/81** present long arrays with exact
  length/SHA-256 (181,568 bytes), 135 absent long arrays explicitly kept
  absent, all 884,736 cell indices checked. Prior independent final closed
  normal-world storage/palette aggregate exact. No world/asset/coordinate/
  palette/raw sample or private digest is committed.
- ARM64 Android API29 NDK r27c / Rust 1.97 cross-linked authored synthetic
  region -> zlib -> NBT probe; libz.so with inflateInit2_/inflate/inflateEnd
  unresolved dynamic imports, 4 ELF PT_LOAD segments aligned 0x4000. Linux
  x86-64 host probe runs; ARM64 cross-link is not device execution. No FPS,
  battery, gameplay or FCL comparison and no measured speedup claimed.
