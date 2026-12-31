# ATIS v1 — deterministic bounded read-only section exchange

Additive to [exact Anvil typed import](README.md), not a new game save format,
not MCS2, not a user-world writer. It can reconstruct an owned, read-only
ImportedSection from bounded generic caller-supplied bytes without access to
official NBT. No gameplay compatibility, native action/render, world write,
client/resource delivery or APK change.

## Format

All numeric fields big-endian. CRC-32/ISO-HDLC (same polynomial as prior
registry codec), trailer u32 BE over every preceding byte. CRC is corruption
detection, **not authentication**; syntactically valid changed identity with
new checksum is a different legitimate section.

| Offset | Bytes | Meaning |
| --- | ---: | --- |
| 0 | 4 | ASCII ATIS |
| 4 | 1 | version 1 |
| 5 | 1 | flags 0 lean, 1 optional mapping claims; other bits rejected |
| 6 | 1 | exact local index width, 0–12 |
| 7 | 1 | reserved zero |
| 8 | 32 | fixed builtin registry v2 fingerprint |
| 40 | 12 | origin x,y,z as signed i32; aligned, whole 16³ within ±30,000,000 |
| 52 | 2 | local palette count 1–4,096 |
| 54 | 2 | reserved zero |
| 56 | 4 | sum of canonical key byte lengths ≤8 MiB |
| 60 | 4 | exact packed index bytes = 512 × width |
| 64 | variable | each strictly ascending, unique framed key: u32 length, exact bytes; optional u16 claimed mapping if flag 1 |
| after palette | variable | low-first packed indices, all 4,096 bounds checked |
| end | 4 | CRC |

Canonical key itself is u16 name length + canonical resource name bytes,
u16 property count (≤64), then for each lexicographically sorted unique
property u16 key length + key bytes + u16 value length + value bytes. All
interpreted fields bounded to 256 bytes; canonical resource grammar;
printable ASCII property keys/values, nonempty keys, exact length framing.
No lossy conversion, implicit default, TSV delimiter reinterpretation,
extension registration or unknown→air. A generic aligned Y origin may be
outside an actual Anvil i8 section coordinate; the full extent bound still
applies. The distinct key set includes unused source identities on purpose.
Original source palette order/count (including duplicates) is diagnostic
provenance, not canonical identity: absent from ATIS; decoded
source_palette_len equals distinct local count.

Total exact length = 64 + count×(4 + 2×claims) + canonical bytes + packed bytes
+ 4. Hard maximum **8,419,396 bytes** (8 MiB canonical bytes, 4096 entries,
12-bit indices and claims). No read of unknown version/flags or different
registry fingerprint. Even with repaired CRC, any malformed key, duplicate
or noncanonical order, bad origin, claimed code mismatch, malformed length,
out-of-range packed index or trailing bytes rejects. Claim 65535 represents
explicit unsupported in this wire profile only; the decoder always derives
mapping by the fixed exact builtin table and verifies claims if present.
Claims never grant a mapping. Lean (flags 0) omits claims; exact known and
unsupported classification is still recomputed, with pinned fingerprint.
Lean is the smaller recommended default; claim profile is optional auditing.

## Allocation and identities

The complete framing, caps, CRC, sorted unique key identities, every claimed
code and all cell indices are verified before the decoder allocates its owned
state. A fixed 512-byte known-mapping bitmap computes cell coverage before
allocation; second immutable key pass recomputes actual builtin codes and
copies exact unique keys into one fallibly reserved arena. Fallible exact
capacity descriptors and packed indices; zero index allocation on uniform
section. No per-cell heap, no NBT required. Decode recomputes palette and
section SHA-256 fingerprints from verified semantics; registry fingerprint is
separately pinned. Exact duplicate/reordered source palettes with the same
canonical content/cells encode identically. Both profiles individually
decode→encode byte-exact. Source object remains immutable and is not replaced.

Logical owned backing capacities only (excludes fixed structs, stacks
including 512-byte bitmap, allocator internals, source NBT/region, shared
registry table construction and other sections). No claim of crash-durable
file semantics or whole-process RSS. The QA CLI uses private stdin/stdout
and validated closed region reader; no writing to user worlds. Private
ATQ1 roundtrip test collection keeps both encoded variants until every
section passes; not the production one-section API or memory trace. All
per-section coexistence totals below refer to isolated single-profile
original + encoded frame + decoded object, where re-encode allocation is
separately included in an additional column.

## Reproduce

```sh
cargo test --offline
cargo build --release --offline
python3 -B qa/test_import_codec.py --binary target/release/anvil-import-codec-probe
target/release/anvil-import-codec-link-probe
python3 -B qa/compare_codec_actual.py \
  --binary target/release/anvil-import-codec-probe \
  --closed-world-dir /private/closed/smoke-world \
  --normal-workload-report /private/aggregate.json
```

Actual check uses only the already authorized closed 1.21.8 fixture
([normal-world scope](../mc-headless/qa/NORMAL-WORLD-WORKLOAD.md)).
Native imports and checks every local state, every cell, coverage and
fingerprints; both profiles decode→encode byte-exact. Independent Python
structural decoder+stdlib CRC validates both frames, recalculates builtin
classification, compares every expanded canonical cell against both separate
NBT readers. Raw private frames/coordinates/keys/indices/checksums/identities
are not logged, saved as new world files or committed. Only aggregate result
emitted. Synthetic generic, duplicate/reorder, max-cap and malformed frames
are generated by source tests, not fixtures from a real world.

## Results

- Rust 12/12 crate tests (3 new codec, 4 existing import, 5 inherited
  registry/SHA), four new Python codec differential/mutation groups pass.
  All builtin and unknown identities, delimiter-safe keys, origin extrema,
  all bit widths 0–12, uniform, duplicate/reordered source canonical bytes,
  repaired CRC duplicate/unsorted key/property, invalid string/type/length/
  claims/registry/origin/index, bad/truncated CRC/extra bytes fail closed.
  Valid **exact maximum** frame with 4096 unique 2048-byte keys (8 MiB total),
  12-bit indices, optional claims and CRC accepted/re-encoded exactly; one
  extra byte or 8 MiB+1 declared key bytes rejected. Tests accept a valid
  syntactically changed repaired-checksum identity (CRC is not a signature).
- Actual 9 selected chunks, 4 closed regions, 216 sections; **884,736/884,736
  exact canonical cell roundtrips per profile**, 702,586 exact-builtin and
  182,150 unsupported preserved in each. 1,176 distinct local palette
  entries counted over all sections, 39,911 canonical bytes. No gameplay or
  complete-mod support implication. Prior closed coverage exact.

| Metric | Lean | Claims |
|---|---:|---:|
| Encoded size of all separately framed sections | 224,167 B | 226,519 B |
| Decoded owned backing across sections | 218,887 B | 218,887 B |
| Max decoded retained backing (single section) | 4,807 B | 4,807 B |
| Max isolated original + encode + decode coexistence | 14,209 B | 14,279 B |
| Max above + canonical re-encode allocation | 18,804 B | 18,944 B |

Original imported objects for those same sections sum 218,887 B retained;
max retained 4,807 B, max original logical build peak 5,297 B. Shared
builtin-table backing 10,032 B once. Claims cost exactly 2,352 B (2×1,176)
over lean, no extra decoded retained capacity. Encoded size versus old
object backing is not a compression ratio against the whole NBT/world.

- Authored synthetic full region → zlib → NBT → imported section → both
  ATIS profiles link probe runs on x86-64. NDK r27c/API29 ARM64/Rust 1.97
  fully cross-linked, libz dynamic imports, four 0x4000-aligned PT_LOAD
  segments. No physical ARM64 execution, measured CPU/RSS, FPS, power,
  FCL, rendering or gameplay result.
