# MCC1 CRC path study (after original b44b203 baseline)

Retain slicing-by-four as the portable checksum for this isolated cold codec:
**wire bytes, validation and decode semantics unchanged**. Do not change
MCC1 into CRC32C; existing game saves/typed registry CRC paths are unchanged.
Reject slice-by-eight as default: another 4 KiB static table for relatively
little extra full encode/reopen improvement on actual aggregate shape.
The user prioritizes bounded memory. AArch64 CRC route is locally runtime
gated and crossbuilt/disassembled only; no physical ARM throughput claim.
Still experimental cold codec, no APK or hot gameplay integration.

## Methods and static bytes

Original IEEE reflected polynomial 0xEDB88320, initial !0, final complement.
Baseline byte table 256 u32 (1,024 B). Slicing-by-four precomputes four
successive byte contributions (4,096 B total, +3,072 B), combines 4-byte
little-endian chunks, then scalar tail from row0. Slice-by-eight analogous
8,192 B (+7,168 B vs baseline). All actual array dimensions fixed, no input
allocation or per-section table. The selected module crc.rs contains ONE
4 KiB table, not all three. The study harness references all three candidates
in its separate comparison binary; the selected codec does not.

Isolated AArch64 size probes with a black-box 64-byte input: readelf local
OBJECT symbols exactly 1024/4096/8192 B; fixed-input text probe sizes
92/864/872 B respectively (specialization/unrolling diagnostic, not whole
engine linked text). Selected ARM guarded probe exactly 4096B table, 228B
local hardware routine, 344B caller including inlined portable fallback;
additional relocation/debug/panic/detection code not included. ROM/static
data cost is global, not multiplied by cold section count. Full synthetic
216 cold bytes still 226,248 B unchanged; add 3,072 B portable table over
old implementation (about 1.36% of this fixture's cold backing, not RSS).
No new decode heap/stack table per section.

AArch64 route uses plain CRC32X/W/H/B (not CRC32CX/CW/CH/CB). Integer reads
are bounded chunks/tail with explicit from_le_bytes for unaligned inputs;
only target-feature("crc") private, noninline function. The std runtime
feature detector gate precedes call; portable fallback otherwise. Android
target default feature is NEON only; no `-C target-feature=+crc`. Cross
object disassembly in arm-disassembly.txt shows hardware instructions in
separate target-feature symbol, guarded cache check/test and call to
std_detect cache initializer on cold path then feature-tested branch to
hardware. Readelf confirms only 4096B selected table. No actual ARM CPU or
feature-absent CPU run. The target-gated unit test also compares selected
and portable routes against bitwise on a physical AArch64 build when later
run; host selected route is portable only. Do not infer battery/device
speed from assembly or x86 results.

Primary documentation:
- Rust [is_aarch64_feature_detected](https://doc.rust-lang.org/stable/std/arch/macro.is_aarch64_feature_detected.html)
  lists `"crc"` and runtime feature behavior.
- Arm [ACLE CRC32 intrinsics](https://arm-software.github.io/acle/main/acle.html#crc32-intrinsics)
  defines distinct CRC-32 and CRC-32C instruction families.
- [Rust std::arch](https://doc.rust-lang.org/std/arch/) documents local
  target-feature attributes and runtime feature checks.
No third-party implementation copied.

## Host paired full-transaction evidence

Rust 1.97.0 optimized codegen-units=1, x86_64 Linux pin CPU4. Seven
synthetic fixtures, each 18 pairs across all six balanced A/B/C permutations
three times, same actual MCC1 source generated into temp with only checksum
body varied. A old byte table, B portable slice4, C slice8. Same full exact
wire bytes and full 4,096-state output oracle on each candidate and pair.
Each sample ~512 sections (216 shape ×2 =432); setup registry/source/wire
outside timing. CRC-only measured separately; **encode includes distinct
scan, validation, palette/build/allocation/CRC**, checked reopen includes
CRC, all registry/palette validation, allocation and full adaptive decode.
Full cold transaction comparisons, not hot memcpy or extrapolated FPS.
CPU and wall clocks in host.csv (378 rows); order 3 digit e.g. 012.
Actual cardinality histogram only from authorized aggregate; unrelated
synthetic IDs, values and positions, no original world bytes.

Median microseconds per section (A/B/C) and median paired B CPU change:

| Shape | CRC only | Full encode | Full checked reopen+decode | Encode B/A | Reopen B/A |
|---|---:|---:|---:|---:|---:|
| Uniform | .084/.027/.019 | 9.74/10.32/10.01 | .268/.170/.155 | +2.2% | -36.0% |
| Sparse3 | 2.72/.94/.63 | 19.42/18.77/15.94 | 15.42/13.20/12.86 | -3.5% | -13.0% |
| Random13 | 5.20/1.96/1.26 | 21.84/17.68/16.15 | 17.30/13.65/13.20 | -16.6% | -21.2% |
| Random35 | 10.97/3.79/2.56 | 27.55/20.89/20.01 | 22.41/16.39/14.93 | -24.5% | -28.1% |
| Random256 | 11.68/4.45/2.81 | 24.76/16.35/15.11 | 19.44/11.58/9.72 | -33.5% | -40.5% |
| Dense4096 | 20.09/7.43/4.85 | 30.75/17.70/15.33 | 29.11/15.67/13.49 | -42.1% | -45.5% |
| Aggregate216 | 2.43/.91/.58 | 14.83/13.42/12.65 | 7.32/5.72/5.43 | **-8.0%** | **-21.8%** |

For aggregate B vs A paired CRC -63.5%, 18/18 wins; full encode -8.0%
17/18 wins, checked reopen -21.8% 18/18 wins. C vs A full aggregate
encode -12.0%, reopen -25.6%; C vs B extra -6.3/-5.4% paired time, table
doubles. B uniform encode +2.2% (7/18 wins) likely dominated by full cell
scan and noise; no universal non-regression guarantee. Sparse3 encode
small/noisy. Cold decode itself unchanged. Timings limited to this synthetic
host workload. CRC-only fraction from separate timed run indicative:
aggregate A ≈2.43us vs 7.32us full reopen; remaining validation/copy/
materialization still dominates after CRC reduction. Full hostile checksum
validation retained.

## Verification / reproduction

Study tests 2/2: known IEEE vector, residue, every length 0..8252
×8 offsets =66,024 exact cases per variant, bitwise oracle, uniform
patterns and tails. All three generated codec paths compare exact full
wire bytes, checked reopened states on every benchmark pair. Selected
codec suite 11/11 (existing malformed-length/CRC repaired palette/index/
raw/fp/origin rejection + all scalar/table/adaptive correctness +
selected CRC all lengths/alignments/fallback bitwise). Existing baseline
CSV/README conclusions preserved. ARM64 full codec+selected probe
relocatable crossbuild; no physical execution.

Run `RUSTC=<rustc> CPU=4 ARM64=1 OBJDUMP=<llvm-objdump> ./run.sh`.
The script replaces checksum plumbing only in generated temp copies of
current codec body, keeping all validation byte-for-byte source-equal.
For actual selected codec tests, run parent ../run.sh; its generated
benchmark output uses distinct filenames, preserving baseline host.csv.
Size probe via rustc --crate-type=lib --emit=obj --target=aarch64-linux-android
size_probe.rs (optional --cfg crc4/--cfg crc8) and readelf -sW.
