# MCC1 immutable cold section codec (isolated experiment)

**Retain for measured cold-residency tradeoff, not production default.**
No hot packed writes, implicit promotion/demotion, generic game-save change,
APK edits, actual world distribution or Java/MC compatibility/behavior claim.
The existing MCSR/MCS2 codecs and mutable typed u16 storage are untouched.
Use only at an explicit cold boundary, activate once into caller-owned dense
u16, then run existing hot code directly.

## Format and exactness

One fixed 16³ section, x fastest, then z, then y. Canonical MCC1 v1:
header56 little-endian: magic MCC1/version1/registry2/width/reserved=0;
registry fingerprint32B; aligned signed i32 origins3 (same +/-30,000,000
v2 bounds); palette count u16; two reserved zero bytes. Payload sorted
increasing unique u16LE full IDs (palette) then low-to-high lanes per byte.
Width is dictated by true cardinality: uniform1=>0 bits (one ID, no lanes),
2=>1,3–4=>2,5–16=>4,17–256=>8; >256=>16 direct u16LE, no palette.
CRC32/ISO-HDLC over header+payload, 4B trailer. Since exactly 4096 cells
and widths divide 8, no trailing unused padding; extra bytes/reserved fields
always reject. Width and palette count exact; every referenced index in
range, every declared palette ID used, every raw ID validated against the
exact supplied Registry-v2, dense requires >256 actual distinct codes.
Unknown states, shifted foreign registry IDs, malformed coordinates,
noncanonical widths, unused/unsorted/duplicate entries and repaired-CRC
invalid codes fail closed. CRC is accidental corruption detection, not
authenticity. Immutable boxed encoded bytes allocated only after complete
external-input validation. No per-cell unknown-value substitution.
Registry identity must be supplied explicitly to encode raw source cells
or via the checked Section bridge. Decode rejects mismatched fingerprint
before touching caller output.

Encoding uses a fixed 544B full-domain seen bitset and 4,352B raw-to-local
index scratch, stable ascending palette, no quadratic linear palette search.
Original measured baseline below used a read-only 1,024B standard CRC table.
Subsequent [CRC study](crc-study/README.md) selected fixed 4,096B portable
slicing-by-four and guarded AArch64 IEEE hardware path; wire checksum
polynomial/bytes unchanged. No additional per-section data.
Decode into `[u16;4096]` already supplied by caller; no heap allocation.
Uniform is fill; dense little-endian direct loop. For packed widths use:
- scalar reference,
- small nibble table 128B (1-bit) or 64B (2-bit) or straight 4/8-bit lanes,
- adaptive: fill+patch only if a repeated single-ID lane byte covers
  >=7/8 packed bytes AND >=7/8 entire 8-byte words. Scan skip equal words;
  patch only differing bytes, including nonzero dominant palette indexes.
  Otherwise identical table route. Canonical bytes independent of path.
The decoder rebuilds a fixed 512B stack palette, avoiding hidden large
persistent decode tables or unsafe unchecked indexing. Dominance detection
bounded 512B counters and single word scan. Adaptive classification metadata
not serialized, rebuilt on parse. No per-cell dispatch classification.

## Memory

Equal semantic raw u16 dense cells = 8192 B (v1 u8 subset only 4096 B);
MCC1 bytes below include *all* header, palette, lane, CRC bytes.
Dense encoded fallback 8252 B is 60B MORE than direct resident, so keep
dense-only data directly resident if no codec boundary needed.

| Cardinality | Cold bytes |
|---:|---:|
| 1 | 62 |
| 2 | 576 |
| 3 | 1090 |
| 13 | 2134 |
| 35 | 4226 |
| 256 | 4668 |
| 257+ | 8252 |

Data-driven **synthetic shape only**: independent authorized aggregate
natural histogram of 216 complete sections, 135 uniform, 59 mixed with
cardinality5..16, 22 mixed 17..35; exact initial cardinalities in bench.rs.
No true IDs, positions, per-section values, data extraction or proprietary
world files included. Injected arbitrary state codes and random/sparse
patterns; cardinality distribution only matches the initial aggregate.
Measured natural packed-long totals are not directly comparable to this
full serialized format. Restart had same width buckets but slightly
changed palette/occupancy values; no real-world byte equality inferred.
Synthetic 216 sections: dense u16 backing 1,769,472 B → cold full bytes
226,248 B (**87.21% smaller**). Equal narrow u8 capacity would be 884,736 B
only if all actual identities fit that subset; our synthetic full-width
IDs do not, so don't claim actual v1 memory reduction. Cold object has
Box+derived option metadata (24B on this host layout), allocator slack,
registry strings and handles additional. Sizes are logical owned bytes,
not RSS/process/GPU. Benchmark holds both old/new arms, reports each selected
representation separately.

Activation one section with both old/new backing retained: encoded bytes +
8,192 B output (uniform 8,254; sparse3 9,282; thirteen-state 10,326;
35-state 12,418; dense fallback 16,444), plus <=640B palette/table named
stack scratch and metadata. Keeping all 216 cold blobs and one activated
section =234,440 B bytes, vs retaining all cold and all dense concurrently
1,995,720 B. Caller may drop cold after activation if safe; any world
working-set policy separate. Encoder named stack arrays <=5,408B
(bitset+map+dominance counters, conservative nonoverlap sum); from_section
bridge additional 8192B raw array. Parse borrows original serialized bytes
then allocates retained boxed copy; old+new may coexist, at most 2x encoded
length, plus validation scratch. No hard allocator/OOM guarantee.

## Performance (x86 cloud only)

Rust 1.97 optimized, codegen-units=1, Linux x86_64 CPU4. 13 shapes ×24
all balanced ABCD permutations, ~2048 whole section materializations/sample
(aggregate216 ×9 =1944), full-array exact oracle each arm/pair.
A resident u16 copy; B scalar; C table; D adaptive. Setup both arms outside
timing; thread CPU and wall separately, no filesystem latency.
Median ns per section (rounded) and median paired D vs C change:

| Shape | Copy A | Scalar B | Table C | Adaptive D | D vs C |
|---|---:|---:|---:|---:|---:|
| Uniform | 56 | 90 | 89 | 92 | +0.2% |
| Sparse3 low dominant | 67 | 2694 | 595 | 235 | -62.3% |
| Sparse3 high dominant | 64 | 2856 | 721 | 260 | -65.5% |
| Random2 | 67 | 2367 | 384 | 325 | +1.6% |
| Random3 | 68 | 3046 | 863 | 775 | -6.1% |
| Random13 | 52 | 2167 | 980 | 964 | -3.3% |
| Sparse13 | 54 | 3016 | 1061 | 363 | -68.6% |
| Random35 | 55 | 2837 | 891 | 903 | +2.0% |
| Sparse35 | 55 | 2760 | 978 | 580 | -37.8% |
| Random256 | 58 | 3057 | 972 | 1109 | -0.9% |
| Dense257 | 55 | 117 | 103 | 102 | +0.4% |
| Dense4096 | 77 | 181 | 177 | 168 | -7.8% |
| Synthetic aggregate216 | 132 | 1007 | 441 | 342 | -19.4% |

Median paired adaptive/copy aggregate **+168.4% CPU** (wins 1/24),
adaptive/table -19.4% (23/24 wins). Table improvement over scalar strong;
word skip helps sparse3/13/35, random routes essentially same
algorithm and noisy samples ±small changes. No claim universal CPU win.
Separate 12 alternating pairs of actual encode allocate/validate/CRC and
external parse+allocate+validate+decode transactions, all sections in each
fixture including all 216 aggregate; average median per section aggregate
15.7us encode, 8.2us parse+decode. No direct-copy comparison for these
different operations; prior hot packed failures remain decisive. Dense
fallback codec provides no residency benefit over resident raw u16.
This is a cold memory/activation tradeoff only; measure real working-set
evictions/load frequency, CPU, P99 and ARM device before policy changes.

## Verification

Original baseline 10/10 host tests (6 new, 4 inherited registry/SHA), all 65,536 raw code
checks against max registry; exact widths including 256/257, 4096 full
distinct IDs, 2,048 seeded whole sections ×3 decoder oracle, sparse
nonzero-dominant and exact 7/8 threshold, wrong identity output unchanged,
strict repaired-CRC header/index/palette/dense/unknown code rejects, exact
MCS2 Section bridge. ARM64 Android ELF relocatable object crosscompile
passed, no physical ARM execution. No gameplay, FPS/power/temperature claim.

Run `RUSTC=<rustc> CPU=4 ARM64=1 ./run.sh`. Current checksum paths add
one selected CRC oracle test; see CRC study for measured full cold transaction
comparison and safety/ARM verification. The host.csv/cold_ops.csv figures
above are the frozen original CRC baseline, not updated metrics.
