# Read-only exact Anvil typed import (evaluation)

An isolated source-only bridge from validated
[Anvil NBT](../anvil-nbt) to a section-local identity representation. It is
**not** an MCS2/gameplay import, mod port, texture/mesh translation, world
mutation, or live engine format. It does not change the existing v2 registry,
its manifest policy, its IDs or any APK. No game client/assets or raw saved
world content is included.

## Identity and bounds

- Input is an already fully validated modern NBT chunk view. Checked
  chunk x/z ×16 and signed section Y ×16 establish an aligned block origin;
  each full 16³ extent must fit ±30,000,000 (stricter than merely checking the
  aligned origin). Missing section and missing block payload are distinct
  errors, not air. All 4,096 indices are checked again during construction.
- Each exact typed identity is an owned length-framed byte key: big-endian
  u16 resource-name length + original ASCII name, u16 property count, then
  u16 key length/key and u16 value length/value for each lexicographically
  sorted property. NBT validation already rejected duplicate properties, bad
  encoding/length/shape. No TSV conversion of untrusted data, no lossy strings,
  no implicit defaults. Unknown printable ASCII properties are preserved.
- Sort all original state keys lexicographically by their **framed bytes**,
  with source ordinal as tie break, deduplicate exact identical keys and remap
  every source index. Distinct unused keys are retained. This deterministic
  local palette has 1..4,096 entries; its ordinals are not registry IDs.
  Distinct state identity is not discarded when unknown. Compact packed
  local indices use min(ceil(log2(distinct)), 12) bits, low-first bitstream,
  x fastest then z/y. The uniform singleton uses zero bytes. No writes or
  persistent codec in this import type.
- Builtins are a shared fixed table derived solely from the existing
  builtin-only [registry v2](../state-registry-v2). Each of its 115 IDs
  must roundtrip parse/canonical exactly and agree with decode_builtin.
  The table then matches complete length-framed exact identity bytes.
  Unsupported means explicitly unsupported. Unknown minecraft namespace,
  unknown mod namespace and known names with other/missing/extra property
  values retain their real canonical identity and are **never mapped to air,
  a default state, an invented extension, or a renderable block**. The
  fixed builtin mapping is storage identity only (not gameplay support).
- Deterministic SHA-256 palette fingerprint domain ASCII
  OpenCore-anvil-import-palette-v1 + NUL, u16BE local count then each sorted
  key's u32BE length/key. Section fingerprint domain ASCII
  OpenCore-anvil-import-section-v1 + NUL, origin 3×i32BE,
  palette fingerprint, u8 width, u32BE packed-byte count and bytes.
  Registry v2 builtin fingerprint is separate. Exact duplicate/reordered
  source palettes producing the same local identities/cells have the same
  fingerprint. Unused distinct entries intentionally influence identity.
  These are identity/corruption comparisons, not authentication.

## Storage and allocation

Production construction is one section at a time. A borrowed sizing pass
preallocates canonical bytes fallibly, bounded by 8 MiB; source descriptors and
sort ordinals each capped at 4,096. Canonical arena compacts duplicates;
if duplicate bytes were removed, a new exact compact capacity is fallibly
allocated before releasing the old allocation (peak accounts for both).
Retained backing capacity is canonical arena + local descriptor Vec +
packed index Vec. Temporary source descriptors + sorting indices and peak
logical capacities are reported separately. Shared fixed builtin lookup table
backing is reported once. Counts exclude source NBT/region, allocator
metadata/transient allocator internals, fixed structs/stack and shared-table
construction scratch. No claimed RSS, process-memory, CPU, FPS, battery or
physical ARM performance number.

The Linux x86-64 closed-file QA CLI uses the existing bounded nofollow/
nonblock guarded region reader, validates all region framing, compressed
stream, NBT and complete imports before starting the private output.
It intentionally collects all selected chunk's imported sections solely to
make QA emission fail closed. The ATI1 private pipe contains origin, palette,
mapping (u16 65535 sentinel only for unsupported in **this QA frame**), packed
indices, identity fingerprints, and capacities. Never publish raw frames.
The production API never exposes the sentinel as a StateId.

## Reproduce

```sh
cargo test --offline
cargo build --offline --release
python3 -B qa/test_typed_import.py --binary target/release/anvil-typed-import-probe
target/release/anvil-typed-import-link-probe
```

For the existing authorized 1.21.8 pinned actual closed
[normal-world fixture](../mc-headless/qa/NORMAL-WORLD-WORKLOAD.md):

```sh
python3 -B qa/compare_actual.py \
  --binary target/release/anvil-typed-import-probe \
  --closed-world-dir /private/closed/smoke-world \
  --normal-workload-report /private/aggregate.json
```

The QA oracle uses the earlier independent generic NBT parser and strict
Anvil parser, independent published builtin registry mapping, and Python
stdlib hashlib. Expands all packed source and candidate cells and checks
canonical key equality **for every cell**, not just occupancy or a digest.
Only aggregate counts are emitted, no raw actual names/props/coords/indices/
digests.

## Verified actual and synthetic results (x86-64 cloud)

- Rust **9/9** tests (four new import tests plus five inherited registry/
  SHA tests), Python **4/4** differential groups. All 115 exact mappings;
  unsupported same-name variants, mod/vanilla unknowns, printable delimiter
  ambiguities, property ordering, exact duplicate dedup, unused entries,
  fingerprints stable under reordering and duplicate removal, origin changes
  alter section fingerprint. All local widths 0–12, 4,096-entry maximum,
  uniform duplicate compact ownership, missing block payload, origin extent
  extremes/overflows, malformed/truncated/trailing NBT, last-cell invalid
  source index, and mutated candidate mapping/fingerprint/indices rejected.
- **9/9 closed real selected chunks**, 4 region files, **216/216 section
  identities**, **884,736/884,736** exact canonical cell matches vs independent
  Python. Both SHA fingerprints match for all 216 sections. Prior closed
  workload counts exact. Source/local palette entries 1,176, no duplicate
  entries in this selection (synthetic duplicate tests separate).
- **702,586 exact v2 builtin cells** (401 local palette entries counted
  over sections), **182,150 explicitly unsupported cells** (775 entries).
  135 entirely-mapped sections, 65 mixed, 16 entirely unsupported.
  This is identity coverage of this bounded fixture, not compatibility with
  Minecraft, mods, gameplay, rendering, other worlds or editions.
- Local widths: 135 uniform sections (0-bit), 25 3-bit, 34 4-bit, 21 5-bit,
  one 6-bit. Packed indices alone 164,864 B vs original stored padded
  long bytes 181,568 B (16,704 B fewer; representations differ).
  Retained owned capacities across all 216 independent sections:
  canonical arena 39,911 B + descriptors 14,112 B + packed indices
  164,864 B = **218,887 B**; shared builtin table 10,032 B once.
  Maximum per section retained 4,807 B and logical build peak 5,297 B.
  Dense u16 cell backing alone for the same count would be 1,769,472 B,
  but would not preserve unsupported canonical identities by itself;
  neither this comparison nor raw NBT size is a whole-process-memory figure.
- Authored synthetic full region → zlib decode → NBT → typed import
  host link probe runs. Rust 1.97 + NDK r27c API29 ARM64 fully cross-linked
  with libz.so dynamic imports and 4 PT_LOAD segments aligned 0x4000.
  No ARM64 execution or physical mobile result.

See [ATIS v1 bounded read-only exchange codec](CODEC.md) for deterministic persistence/exchange evaluation.

See [shared canonical identity pool](INTERN.md) for the bounded cold-memory experiment and explicit hot-local fallback.
