# Typed state registry v2 — isolated wider storage/manifest experiment

**Storage only, source-only, not integrated into v1 core, gameplay or APK.**
No silent changes to existing registry IDs, MCSR v1, engine saves, models,
physics, redstone, water behavior, lighting, mod logic or rendering. Built-in
v2 subset reflects the earlier independently tested closed-world water-channel,
straight redstone and lamp reference scopes; not arbitrary Minecraft states.
No real world file or private fixture is needed or included.

## Immutable meanings and explicit extension schema

u16 StateId is an opaque registry-scoped code. 2 bytes/cell, unlike v1's
1-byte code. Today's 115 built-in states still fit u8; widening is solely
an explicit future extension experiment, not required or faster for current
v1. u16 comfortably covers our deliberately bounded 4,096 additional declared
states; u32 would double direct bytes again without helping this bound.
No automatic v1 replacement.

| v2 IDs | Exact storage states |
| --- | --- |
| 0–71 | Existing v1 mapping unchanged, source-coupled from v1 parser |
| 72–79 | water, level=0..7 |
| 80–95 | flat east/west straight redstone_wire, power=0..15 |
| 96–111 | flat north/south straight redstone_wire, power=0..15 |
| 112–113 | redstone_lamp, lit=false/true |
| 114 | redstone_block, no properties |
| 115–255 | reserved/invalid |
| 256–4351 | up to 4,096 explicitly declared extension states, never implicit |

Exact properties are not inferred. For wire the four direction keys plus power
are required; E/W has east/west=side north/south=none, N/S vice versa.
No up/slope/corner/cross/dot/junction shape. Falling water levels 8–15 not
included. No missing/extra/duplicate keys, leading-zero/negative/out-of-range
numeric values, invalid bool, or other vanilla names accepted. Canonical key
order preserved; parsing key permutation accepted when values match exactly.
The separate water-reference observed closed horizontal channel supports 0–7;
redstone-reference explicitly flat E/W, N/S is an added typed shape for
storage only, not claimed tested gameplay. Lamp timing and redstone block
are storage data, not new simulation. No Minecraft proprietary source/assets.

Optional declarations are a caller-supplied finite list of canonical exact
block-state TSV rows (bounded 4,096 rows, 512 bytes/row, 16 properties,
key≤64 bytes, value≤128; ASCII resource ID syntax). Only non-minecraft
namespace permitted. Keys sorted, duplicate canonical states rejected;
extensions sort by complete canonical name+properties and get IDs from 256.
No implicit states, wildcard or cross-product. Parsing unknown/undeclared
names/values rejects. Manifest identity covers mapping, not behavior or
trust. Does not load plugins, Java bytecode, manifests from network, execute
extension behaviors, or certify content. A new declaration set changes its
fingerprint and can renumber extension IDs; migration between registry
fingerprints is deliberately absent and loading fails closed. Builtins never
renumber. Raw extension ID is not meaningful outside its registry identity.

## MCS2 versioned section codec (proposed, not live game format)

Fixed 8,248 bytes, one 16³ section. Header 52 bytes:
ASCII MCS2, format=1, registry=2, width=2, reserved=0 (8 total);
32-byte registry fingerprint; 3 little-endian i32 aligned origins.
Payload 8,192 bytes: 4,096 checked u16LE codes, x-fastest then z then y.
CRC-32/ISO-HDLC little-endian trailer over header+payload.
Origin restriction exactly v1 ±30,000,000 aligned origins.

Fingerprint domain is ASCII OpenCore-state-registry-v2 plus NUL, followed
by u32LE mapping count; each mapping in ascending ID order is u16LE ID,
u16LE canonical byte length, then exact canonical bytes (no terminator).
SHA-256 digest of this stream. Builtin-only hash:
e9922a8e06931b7e276fd3fe055e050b01e07068735365e539900f1a97205cf6.
Adding m:x q=1 and m:x q=2 (tab-separated keys) yields:
c7c87635594e3d8515d4d47125f997f580f98656a1ccf7b81dfe44e86889bdcd.
SHA is an identity/corruption check, not signature, authorization or secret
protection. Original small implementation follows [FIPS 180-4](https://csrc.nist.gov/pubs/fips/180-4/upd1/final)
with fixed known test vectors across 1..70 byte update fragment sizes and an
independent Python stdlib hashlib reconstruction of every built-in mapping.

Exact length, header/version/reserved/width/fingerprint, CRC, origin and all
codes checked before allocating section cells in load. No silent reinterpretation
of legacy or extension codes; failed load/replace/edit leaves prior semantic
state unchanged. No file I/O or crash-durable atomicity claim; caller must
implement safe persistence. Construction from canonical text or a validated
codec binds registry fingerprint; canonical_at, set_line, save and local
palette decode check same registry. Registry::from_raw/canonical are
explicit lookups *within that registry*, not cross-manifest conversions.

Explicit migration uses real v1 StateSection::load: each raw v1 ID 0–71 maps
to same u16 meaning. v2-to-v1 allowed only when all cells remain v1 states
and matching registry fingerprint, otherwise downgrade rejects, no data loss.
Byte-for-byte original MCSR restored after a v1→v2→v1 logical roundtrip.
MCS2 is not an MCSR variant accepted by old readers; no reinterpretation.

## Memory and hot/cold storage (not a default)

Direct u16 section cell backing = 8,192 B; V1 u8 = 4,096 B for its bounded
subset. Read-only local palette candidate contains a 4,096-byte u8 index
array and Vec of u16 values (same full identities). At ≤256 distinct
entries: 3 = 4,102 B; 13 = 4,122 B; 115 = 4,326 B; 256 = 4,608 B, all
actual owned backing capacities. Versus direct u16 roughly 44–50% savings,
but even 3-state local exceeds v1 dense u8. 257 distinct rejects before
truncation, direct remains available. No local-palette writes; explicit
materialize into direct for hot work. The direct and local payloads coexist
during transition (12,294 to 12,800 B for measured fixtures). Excludes
registry strings, objects, allocator metadata/relocation transient, caller
buffers, stack, OS/GPU memory and whole-process RSS. Encoder uses a bounded
linear palette lookup (documented time counterexample), not a hot index.
Local palette is not a serialized codec or automatically selected.

## Tests and host results

11 tests PASS (7 v2, 1 SHA, 3 actual v1 registry). Every builtin roundtrips
including legacy exact canonical, strict property errors and ID-rejection,
extension order invariance/mismatch/namespace/duplicate/cap, known SHA
vectors, exact MCSR migration, all cells and coordinate order, malformed
MCS2 length/header/CRC/invalid-code and rollback, palette ≤256/257 limits
and exact decode. Python independent SHA-256 oracle passes. Separate review:
131,072 all-u16 checks, independent enumeration of all 115 builtins and
full 4,096-declaration sorted manifest (4,211 total), hashlib fingerprints,
independent MCS2 parse/CRC/all 4,096 cells, exact v1 migration and atomic
failure, local 256/257 check passed. ARM64 Android relocation object compiles
only; not executed on ARM.

host.csv: Linux x86_64 Xeon Platinum 8573C CPU4, rustc 1.97.0 opt-level=3
codegen-units=1, 9 synthetic workloads × 18 alternating AB/BA pairs. A =
equal semantics direct u16, B = local u8 index + u16 palette. Input setup
outside timing; all output cells exact. Copy=1,024 full scans, get=262,144
precomputed indices, cold decode=512 fresh direct outputs and drop,
cold encode=128 builds and drop vs direct clone. No private data.

| Case | A median ms | B median ms | Median paired B/A |
| --- | ---: | ---: | ---: |
| Sparse3 copy | 0.052 | 1.601 | +3056.3% |
| Sparse3 random get | 0.349 | 0.384 | +11.1% |
| 13-state copy | 0.051 | 1.686 | +3149.2% |
| 115-state random get | 0.325 | 0.318 | +0.2% |
| 256-state copy | 0.051 | 1.745 | +3125.9% |
| Sparse3 cold decode | 0.044 | 1.346 | +2790.5% |
| 256-state cold decode | 0.038 | 1.773 | +4585.5% |
| Sparse3 cold encode | 0.011 | 0.585 | +4886.7% |
| 256-state cold encode | 0.012 | 39.901 | +331574.7% |

Positive slower; shared cloud samples and near-zero clone costs noisy. Cold
decode ~2.6–3.5 µs/section in this host run; 256-state local encoding ~312
µs/section due linear search vs memcpy clone. Hot scan is unequivocal
regression. Random get 115-state 8/18 wins, no robust advantage.
**Do not enable local palette as default or per-frame storage.** A cold-only
memory experiment merits further design with bounded construction cost and
one-time materialization, not a proven optimization. v1 direct-u8 remains
unchanged. No Android runtime, process memory, FPS, energy, behavior or mod
performance claims.

Run:

    RUSTC=/absolute/path/to/rustc CPU=4 ./run.sh
    python3 summarize.py host.csv

Reference context: [Minestom Palette API](https://javadoc.minestom.net/net.minestom.server/net/minestom/server/instance/palette/Palette.html)
describes indirect/local vs direct data storage. Independent implementation;
no third-party source, protected game content or private section data copied.

Independent `independent_oracle.rs` (Rust 2024, `-O -C overflow-checks=yes`)
verifies all u16 codes for both registry sizes, 115 builtin mappings, 4,096
sorted declarations, exact MCS2/MCSR and invalid/atomic cases. It prints
synthetic canonical mappings and optionally writes a synthetic MCS2 to a
caller-supplied path; root redirected the table to a temporary file and
independently recomputed both SHA-256 fingerprints with Python hashlib.
No generated section is included in the repository.
