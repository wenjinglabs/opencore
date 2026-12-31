# Bounded Rust Anvil region container parser (evaluation)

This is the **container-framing foundation only** for a future direct typed
world importer. It reads a caller-provided immutable, bounded closed `.mca`
region byte slice, validates its location table and framing, and returns a
borrowed opaque record payload. No decompression, NBT, block-state import,
world-generation/rendering parity, game/client execution, GPU or Android
performance claim. No raw region records, worlds or proprietary assets in
this directory.

## Contract and safety boundary

- No dependencies or unsafe Rust. Minimum complete 8 KiB (location and
  timestamp sectors); file size must be a multiple of 4,096 bytes. Explicit
  evaluation size limit 512 MiB; larger regions fail rather than permit
  unbounded parse. Input memory belongs to the caller; the host probe reads
  it into a bounded buffer, whereas an eventual importer may use immutable
  mappings or another bounded I/O policy.
- Check all 1,024 location entries. A zero entry is absent; nonzero entries
  require a nonzero sector count, start beyond both reserved header sectors,
  and entire extent within actual bytes. Sort a fixed temporary stack index
  of occupied extents and reject both duplicates and overlaps. Timestamp
  sector contents are deliberately ignored, not treated as locations.
- Validate length prefix and codec for **every occupied record**, including
  records not requested. Length includes one compression byte and payload,
  excludes padding; internal payload must be nonempty and fit its allocated
  sectors. Accept framing codes gzip=1, zlib=2, uncompressed=3 only. External
  high-bit chunks (including length-one external stubs), zero/unknown codecs
  and code4/LZ4 are explicit failure. No unsupported occupied record is
  silently skipped. This is intentionally stricter whole-region validation
  than the older selected-record Python reader.
- `region_coordinates(cx, cz)` and `location_slot(cx, cz)` use Euclidean
  division/remainder by 32, including negative and extreme representable
  chunk coordinates. `Region::chunk` rejects foreign-region and absent
  slots. Region coordinates are supplied by the caller (no NBT coordinates
  parsed). The Linux x86-64 host probe also requires matching region basename.
- `ChunkRecord<'a>::payload` is exactly the slice after the codec byte;
  **no copy**, no padding, borrowed from original immutable region lifetime.
  The retained `Region` is a byte borrow plus small scalar metadata; the
  sorted temporary extent array is not retained or heap-allocated. A lookup
  re-reads the validated header entry and checked framing. A compressed
  stream may itself be invalid; this parser deliberately does not claim
  decompression/NBT validation.
- The private Linux x86-64 file probe rejects final-component symlinks and nonregular
  input, opens with `O_NOFOLLOW|O_NONBLOCK`, compares lstat/fstat device/inode
  and size, bounds read and compares descriptor size/mtime/ctime afterward.
  Python QA uses equivalent final-component open checks. This is **not a
  snapshot or race-free live-world read API**: users must supply closed
  immutable files; no guarantees against concurrent writers/ancestor path
  substitution. Library itself accepts an immutable slice, not a filename.

## Actual closed-world comparison (private input only)

Used the already authorized, cleanly stopped normal-world 1.21.8 generated
region files from the previous workload fixture. Rust validates all occupied
record framing in four distinct region files (841 occupied records). The
nine selected workload records were compared against an **independently
implemented Python framing oracle**, including negative region coordinates.
Opaque Rust payload bytes went only through a local private process pipe
into SHA-256; no raw record or individual digest is committed or published.

| Check | Actual result |
| --- | ---: |
| Selected workload chunks | 9 |
| Distinct regions | 4 |
| Occupied header extents / record framing validated globally | 841 |
| Exact per-selected-record codec/length/allocation metadata matches | 9 / 9 |
| Exact per-selected-payload SHA-256 matches | 9 / 9 |
| Selected codec | zlib (2), all 9 |
| Selected opaque payload bytes total | 64,851 |
| Selected allocated region bytes total | 77,824 |
| Prior normal-workload closed storage aggregate | exact match |
| Decompression / NBT | not performed |

Result `actual_container_exact`. This verifies the outer container byte
boundary only, not the validity of all 841 compressed streams or any NBT.

### Resident-byte validation microbenchmark

Diagnostic x86-64 Dot host, release Rust build, private actual four region
buffers resident in memory, whole-region extent/length/codec validation
plus one chunk lookup. 7 samples × 300 calls per region per implementation
(28 samples each), checksum on returned length+codec. Final guarded CLI
run, **no file I/O, decompression, hashing or NBT in timed loops**:

| Implementation | Median per framing parse + lookup | Range of sample means |
| --- | ---: | ---: |
| Rust | 8.885 µs | 3.774–26.152 µs |
| Independent Python framing oracle | 408.490 µs | 344.465–906.964 µs |

These measurements are host/scheduling/interpreter dependent. Earlier
iterations varied; do not promote the ratio to an engine speed claim.
The old Python `anvil_probe.read_region` also opens files and decompresses,
so it is deliberately **not benchmarked** against this framing-only path.
Actual import must be separately measured once bounded decompression/NBT
exist. ARM64 Android library compile-only passed; no physical ARM device
runtime or performance result.

## Build and test

No external crates. Use installed local Rust toolchain and scratch target
folder, no network required:

```sh
CARGO_TARGET_DIR=/tmp/anvil-target cargo test --offline
CARGO_TARGET_DIR=/tmp/anvil-target cargo build --release --offline
rustc --edition=2024 --crate-name anvil_container --crate-type rlib \
  --target aarch64-linux-android --emit=link=/tmp/libanvil-arm64.rlib src/lib.rs
python3 -B qa/test_container_oracle.py \
  --binary /tmp/anvil-target/release/anvil-container-probe
```

Seven Rust unit groups cover exact bounds, negative coordinates, missing
or foreign chunks, borrowed byte pointer identity, ignored timestamps,
reserved/zero/nonzero extent failures, duplicates/overlap, adjacent
extents, exact one-/multi-sector allocation boundary and padding, external
stub/unknown/unrequested malformed records, and 256 malformed random
headers. Three Python cross-language groups independently exercise valid
negative-region entries, exact payload SHA, 22 malformed/truncated/overlap/
external framing cases, and oversized/symlink/FIFO/basename path guards.
Synthetic payloads are intentionally opaque and may be invalid compressed
streams; that is outside this API contract.

For authorized **closed** local normal-world data only, reproduce private
comparison without exposing payload bytes:

```sh
python3 -B qa/compare_actual.py \
  --binary /tmp/anvil-target/release/anvil-container-probe \
  --closed-world-dir /private/authorized-generated-world \
  --normal-workload-report /private/normal-workload-report.json \
  --benchmark > /private/container-comparison.json
```

The optional benchmark is resident-byte framing only. The Python script
captures the Rust private payload pipe in process memory, compares its
SHA against the local Python reference slice, and emits aggregate metadata
and a private combined digest only. Do not invoke raw `payload` mode into
a public session. No region/world, compiled library, benchmark executable,
private report or opaque record bytes are tracked in the source tree.
