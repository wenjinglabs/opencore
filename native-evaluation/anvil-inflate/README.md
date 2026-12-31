# Bounded Anvil chunk decompression (evaluation)

Separate step after the validated borrowed payload from `../anvil-container`.
This reads a single complete gzip (codec 1), zlib (codec 2) or plain record
(codec 3). It does **not** parse NBT, import typed blocks, reproduce world
generation, run a game/client, render, or claim Android performance. No
proprietary raw record bytes, world or executable artifacts in this crate.

## Design and safety boundary

- Zero external Rust dependencies: local path `anvil-container` and a small
  authored C ABI adapter to the installed system zlib. Opaque `z_stream`
  lives on C side, not guessed Rust ABI layout. Host verified libz.so.1
  (pkg-config 1.3.1); Android proof links NDK platform `libz.so`, not a
  claim of the runtime library version on any physical phone.
- `decode_record(&ChunkRecord, output_limit)` consumes a **validated borrowed
  payload** from the container; `decode_payload` also independently checks
  the logical caps. Input nonempty, maximum `255*4096-5 = 1,044,475` bytes
  (maximum internal Anvil record payload); requested output limit explicit
  0..=8 MiB, maximum 8,388,608 bytes. Same bound enforced by Rust and C.
  Unknown/external codec framing is already rejected by the container
  parser; the closed Codec enum cannot silently treat another codec as zlib.
- Codec 1 uses `inflateInit2(MAX_WBITS+16)` (gzip only), codec 2 uses
  `inflateInit2(MAX_WBITS)` (zlib only), never AUTO wrapper detection. For
  codec 3, check output limit then return the original `Cow::Borrowed`
  bytes with no inflate or copy. Compressed output is `Cow::Owned`.
- Rust privately owns exactly one initialized opaque C state via RAII and
  immutable input lifetime marker. C borrows input only until `ai_close`;
  each output scratch borrow is for that call and C clears `next_out` and
  `avail_out` before return. No caller pointer retained after a step except
  the lifetime-bound immutable input. C validates size_t→uInt bounds and
  returned available counts. Rust validates written count before append.
- Fixed 16 KiB stack scratch, no eager 8 MiB output allocation. Rust output
  Vec uses checked geometric *requested* capacity bounded by limit and
  fallible reserve; no unsafe uninitialized Vec writes. Allocator rounding,
  transient reallocation and zlib's internal workspace are not measured or
  claimed as exact process RSS. Input and output simultaneously owned by
  caller and decoder are each bounded by the respective logical cap.
- Strict single complete stream: require **`Z_STREAM_END` and `avail_in=0`**.
  Reject truncation/no progress, malformed wrapper/header, CRC/Adler errors,
  preset dictionary, trailing bytes, concatenated zlib/gzip members, or
  output over limit. One cap+1 sentinel byte in scratch distinguishes exact
  limit with remaining trailer from one more produced byte; sentinel never
  appended on overflow. Each successful MORE must consume input or produce
  output; additional finite Rust step bound protects the ABI contract.
  No partial decoded data returned on error. Successful empty compressed
  stream is permitted at zero limit; NBT validity intentionally separate.
- Linux x86-64 private CLI reads bounded closed regular region file using
  final-component no-follow/nonblocking and inode/size/mtime/ctime checks,
  passes it through `Region::parse` then `decode_record`. Not a race-proof
  snapshot API for a live mutable world. Raw `decoded` mode is only for the
  independent local hash process; stdout explicitly flushed so pipe errors
  are not ignored. No CLI raw output in a public message.

## Actual private closed-world byte comparison

Nine selected chunks from four actual authorized normal-world 1.21.8 closed
region files from the previous QA. Rust parses the region container and
inflates the selected payload. Independent Python framing oracle plus
`zlib.decompressobj` uses explicit wrapper, 8 MiB+1 detection, `eof` and
empty unused/unconsumed tails. SHA-256 comparisons are in local pipes and
private memory only; no raw output or individual hashes committed.

| Check | Actual result |
| --- | ---: |
| Selected actual chunks / regions | 9 / 4 |
| Codec | zlib 2, all 9 |
| Exact decoded length matches | 9 / 9 |
| Exact decoded byte SHA-256 matches | 9 / 9 |
| Compressed input bytes | 64,851 |
| Decoded bytes | 401,853 |
| Largest decoded chunk | 54,753 bytes |
| Prior independent normal-world raw-size/storage aggregate | exact match |
| Python independent zlib runtime | 1.4 |
| NBT interpreted | no |

Independent result `actual_bounded_inflate_exact`. All selected decoded
bytes remain uninterpreted; compression byte parity is not typed block/NBT
parity or a performance measurement.

## Verification

- Host Rust four unit groups: explicit gzip/zlib/plain wrappers, borrowed
  plain pointer, empty stream, exact and exceeded caps, all proper-prefix
  truncations of small fixtures, checksum/CRC corruption, dictionary,
  trailing/concatenated streams, wrong wrapper, validated record and rejected
  unsupported/external container flags.
- Python/Rust four differential groups on authored synthetic region records:
  optional gzip extra/name/comment/FHCRC and malformed headers; exact
  16 KiB/32 KiB/32 KiB+1 step boundaries; strict caps including exact 8 MiB
  output and 8 MiB+1 compressed-zero bomb; decoder rejects trailing, concat,
  dictionary, truncated, wrong wrapper, CRC/ISIZE and Adler corruption;
  rejected external stub/unsupported codec. Errors emit no decoded bytes.
- Authored native shim harness with AddressSanitizer+UndefinedBehaviorSanitizer
  passes with leak detection off. LeakSanitizer itself was blocked by
  environment ptrace (fatal tool restriction), so no leak-scan claim;
  state close/lifetime paths are explicitly exercised and code reviewed.
- ARM64 Android API29, NDK r27c: release link-probe executable actually
  references `inflateInit2_`, `inflate`, `inflateEnd` and has `libz.so`
  DT_NEEDED, AArch64 ELF and four PT_LOAD alignment values `0x4000`.
  Compile/link only; no execution on Android or physical ARM performance.

## Build locally with installed toolchain

```sh
CARGO_TARGET_DIR=/tmp/anvil-inflate-target cargo test --offline
CARGO_TARGET_DIR=/tmp/anvil-inflate-target cargo build --release --offline
python3 -B qa/test_inflate_oracle.py \
  --binary /tmp/anvil-inflate-target/release/anvil-inflate-probe
# Native non-game shim sanitizer harness; environment may prevent LSan:
cc -std=c11 -O1 -g -Wall -Wextra -Werror -fsanitize=address,undefined \
  -fno-omit-frame-pointer src/zlib_shim.c qa/shim_sanitize.c -lz \
  -o /tmp/anvil-shim-sanitize
ASAN_OPTIONS=detect_leaks=0:abort_on_error=1 UBSAN_OPTIONS=halt_on_error=1 \
  /tmp/anvil-shim-sanitize
```

For an already installed NDK r27c Linux x86-64 LLVM bin directory in `$NDK`:

```sh
CC_aarch64_linux_android="$NDK/aarch64-linux-android29-clang" \
AR_aarch64_linux_android="$NDK/llvm-ar" \
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$NDK/aarch64-linux-android29-clang" \
CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS='-C link-arg=-Wl,-z,max-page-size=16384' \
CARGO_TARGET_DIR=/tmp/anvil-inflate-target \
cargo build --offline --release --target aarch64-linux-android \
  --bin anvil-inflate-link-probe
```

Private actual comparison (only with already authorized closed test world):

```sh
python3 -B qa/compare_inflate_actual.py \
  --binary /tmp/anvil-inflate-target/release/anvil-inflate-probe \
  --closed-world-dir /private/authorized-generated-world \
  --normal-workload-report /private/normal-workload-report.json \
  > /private/inflate-comparison.json
```

The comparison report remains private, with combined digest/aggregate lengths
only. No endpoint, APK or production decoder is changed. Next step must
independently validate bounded typed NBT; successful inflate alone is not
proof of a valid chunk.
