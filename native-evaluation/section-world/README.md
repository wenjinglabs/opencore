# Bounded multi-section sparse world (isolated typed-state storage experiment)

**Not an APK integration or Minecraft game-world implementation.** Following
the E2 rejection of packed hot storage, this module uses the real
MCSR v1 registry (72 checked one-byte state IDs) directly from the neighboring
mc-headless Rust adapter, not a duplicate registry or opaque arbitrary u32 IDs.
It preserves data, not block behaviors, lighting, terrain generation, mods,
redstone, rendering, multiplayer or world compatibility beyond the defined
MCSR subset.

## Design

- 16³ sections, coordinates signed i32; origins are multiples of 16 in
  [-30,000,000, +30,000,000], matching MCSR v1. Thus the largest accessible
  block coordinate is +30,000,015. Negative coordinates use Euclidean
  division/remainder; X contiguous, then Z, then Y. Extremes outside the
  domain are explicit errors (no wrap alias).
- Sorted Vec of section metadata, binary search, deterministic record order.
  Each resident section is Uniform(StateId) without a backing array or a
  Dense8 array of 4,096 bytes. The first differing edit allocates dense data.
  Reversion to uniform does not automatically scan or reduce; call explicit
  cold compact_uniform to free the payload. Loaded uniform Air and missing
  sections are different states: get returns Ok(None) for absent sections.
- Two explicit limits: resident section count (hard maximum 4,096) and
  dense-section count (≤section limit). 0 is a valid empty budget.
  There is no implicit load, world generation, eviction, replacement,
  mutation of neighboring blocks, or arbitrary discard. Missing edits,
  duplicates (including identical imported bytes), invalid coordinate/origin,
  exhausted limits and invalid input return errors. No-op set succeeds without
  allocation or revision changes. Successful logical changes increment local
  revision; compact_uniform does not. No API to silently discard a section.
- Actual source-coupled MCSR v1 import/export uses StateSection's canonical
  validation and serialization. Each sidecar is 4,120 bytes; the tested
  exported sidecar is byte-identical to imported input absent edits.
  No actual world data is required or included, no MCSR files written by this
  experiment. Import parses one bounded sidecar before section/dense cap
  check; a duplicate never overwrites, even if contents match.
- No locking or concurrency contract: caller owns this Rust object. This
  module does not modify the APK or existing game World.

## MCSW v1 snapshot

An isolated in-memory binary format, not an existing game format:

- Header 12 bytes: ASCII MCSW, format=1, registry=1, two reserved zero bytes,
  u32 LE section count.
- Sorted lexicographic aligned origin records, each 3 i32 LE (x,y,z), 1 byte
  tag: 0 => 1 byte state, 1 => 4,096 checked StateIds in x,z,y order.
- CRC-32/ISO-HDLC LE trailer over preceding bytes (corruption detection only).
  A logically uniform dense section saves canonically as a uniform record;
  same logical world / different insertion order or representation produces
  identical bytes. Recreating a world resets process-local revision.
- Parser rejects wrong versions, lengths, unknown IDs, unaligned/out-of-domain
  origins, duplicate/out-of-order sections, unknown tags, dense records which
  are actually uniform (noncanonical), CRC mismatches, excess counts/dense
  budget/trailing bytes. The full first pass validates all records before
  allocating world storage; load returns a new World only, never modifies the
  existing instance on error. No file I/O; real caller must implement atomic
  save/rename and crash recovery and validate any future versions.

## Capacity and limits

512 sections, 384 uniform and 128 mixed: equally wide u8 dense-reference A has
2,097,152 B payload and 12,288 B allocated metadata slots; sparse B has 524,288
B payload and 16,384 B metadata slots (actual Rust Vec capacity × element
size). Combined backing 2,109,440 → 540,672 B, **-74.37%**. After promoting
all 384 uniform sections, B owns 2,097,152 +16,384 =2,113,536 B,
slightly above A's 2,109,440 B; actual all-mixed worlds do not save payload.

A 4,096-section hard cap bounds dense cell payload to 16 MiB; uniform-only
residency retains all section metadata and uniform values. Memory stats report
logical resident backing after completed operations and the recorded high-water
of that backing only. They **do not** represent RSS, allocator rounding/object
sizes/fragmentation, stack, memory pages, OS/GPU allocations, or transition
scratch. Specifically:

- Vec metadata growth may temporarily coexist with its previous allocation;
  the resident post-operation accounting is not an allocator peak measurement.
- MCSR import uses a validated 4 KiB temporary StateSection and may allocate
  another 4 KiB dense backing during copy. Export uses a 4 KiB temporary and a
  4,120-byte sidecar buffer.
- Snapshot output itself occupies memory (16 B header+CRC plus 14 B/known
  uniform or 4,109 B/mixed section); load source bytes and resulting resident
  data coexist. If caller retains an old World while loading, both worlds
  coexist. Those external allocations are not included in resident stats.
- Metadata reservation on an operation which then fails an allocation can
  alter backing capacity and high-water, but leaves logical cells, section
  membership and revision unmodified. Small registry-side Vec allocations
  use existing registry API, which does not guarantee recoverability from
  allocator/OS OOM. No hard process memory or OOM-safety claim.

## Tests and host CPU measurements

Ten source-coupled tests passed (7 world + 3 actual registry): signed
boundaries including i32 extremes, missing vs loaded air, two caps, no-op
revision correctness, hard 4,096-section cap, exact MCSR all-state sidecar
export/import, canonical snapshot insertion-history invariance, full malformed
record/CRC/version/limit rejection, 100,000 cross-section operations against
an independent BTreeMap and 20 complete snapshot reloads; every resident cell
checked in each reload checkpoint. Separate independent review passed 106,859
signed/extreme-coordinate checks, 1,667,072 full typed cell comparisons, and
52,268 dense-budget refusals with unchanged semantic revision, memory stats
and serialized bytes; independently rebuilt MCSW/MCSR bytes and CRC and
rejected malformed/canonical errors. ARM64 Android target cross-compiles as ELF object; not executed on ARM.

host.csv: Linux x86_64 Intel Xeon Platinum 8573C CPU4, rustc 1.97.0
opt-level=3 codegen-units=1. Sorted-Vec dense-u8 reference A uses the same
lookup/coordinates; B = real SparseWorld. 18 alternating AB/BA pairs per
case, full cell oracle of all 512 sections per workload; timed samples verify
operation digest and all touched final locations. Setup outside timing.
Lookups and regular edit cases each 262,144 operations; promotion 512 edits
with the formerly uniform 384 sections transitioning to dense. Thread CPU and
wall logged; no frame, thermal, energy, mobile or end-to-end game claims.

| Case | A median ms | B median ms | Median paired change B/A | B wins /18 |
| --- | ---: | ---: | ---: | ---: |
| Uniform lookup | 18.788 | 19.224 | -2.7% | 11 |
| Dense lookup | 14.004 | 14.517 | +0.5% | 9 |
| Mixed lookup incl 12.5% absent | 18.964 | 19.053 | -3.2% | 10 |
| Uniform noop edit | 19.129 | 19.152 | -0.6% | 10 |
| Dense edit | 14.138 | 14.597 | +1.5% | 8 |
| Uniform promotion batch | 0.023 | 0.052 | +128.1% | 0 |

Positive means slower. Host is shared/noisy (uniform lookup p95 regression
121.6%, dense lookup 18.4%, promotion 208.8%); no CPU no-regression claim.
Median promotion overhead is about 29 µs in this small host batch, not a
phone result, and memory eventually equals dense. Retain as **isolated memory
candidate**, not a production default. Future phone benchmark must exercise
real section distribution, hot edits/load spikes, selected state behaviors,
same FPS/quality and peak/steady process memory. No eviction without verified
persistence/reload.

Run from this directory:

    RUSTC=/absolute/path/to/rustc CPU=4 ./run.sh
    python3 summarize.py host.csv

Primary context: [Minestom's single-value/indirect/direct storage models](https://javadoc.minestom.net/net.minestom.server/net/minestom/server/instance/palette/Palette.html);
[Android memory-locality guidance](https://developer.android.com/topic/performance/memory/guide/locality).
This independent implementation imports only our own registry; no third-party
source or real Minecraft content.

Independent source oracle: compile `independent_oracle.rs` with Rust 2024,
`-O -C overflow-checks=yes`, then run. It validates signed/extreme coordinates,
full typed state cells, budget refusals without state/revision changes, and
MCSR/MCSW canonical bytes using independent CRC logic.
Root reproduced 106,859 signed coordinates, 1,667,072 exact cells and
52,064 rejected edits (independent review run counted 52,268; hash iteration
order can change the random test sequence). All invariants passed.
