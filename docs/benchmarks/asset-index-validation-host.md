# Asset-index schema validation without retaining a download map

The Rust launch-health preflight checks the private Mojang asset-index JSON
when there is no applicable entry handled by managed-file receipt verification.
Receipt-managed entries keep the existing checking, repair and error-reporting
behavior rather than adding another structural parse. The background
`health::prewarm()` call also uses this check: by design it does not verify
the receipt. Both are shared launcher paths. `OpenCoreImpl.listInstalled()`
warms the recent installed instance through `GameHealth.prewarm()` before
the separate, x86-only Fabric preparation gate.

Previously the structural check deserialized the entire index to
`BTreeMap<String, AssetObject>` and immediately discarded it. The candidate
uses a validation-only Serde visitor: the outer struct keeps the same
default `objects` field and derived struct behavior, and each map entry
uses the original `String` key and `AssetObject` value decoder before being
dropped. Duplicate map entries still have every value checked, duplicate
known struct fields still error, unknown fields and Serde sequence forms
retain their original acceptance, and trailing data is still checked by
`serde_json::from_slice`. No new hash constraint or cache of an index verdict
is introduced. The existing regular-path check and the bounded read (at
most 16 MiB of accepted input) are unchanged. Install planning still
deserializes the complete map to enumerate download paths, and managed
receipt hashes still run at launch.

The JSON input remains in a bounded byte buffer. The change removes
entry-count-proportional retained map nodes, keys and values during this
validation; it is not a constant-memory reader. The current entry,
deserializer scratch and input bytes can still be large.

## Host method

The test invokes the actual `health::inspect_launch()` and
`health::prewarm()` public APIs against an external, deterministic local
fixture: one valid minimal ZIP/JAR, an instance/profile and fake installed
Java files (never loaded or executed), a generated Mojang-shaped asset
index, no managed receipt or asset payloads. There are both valid indexes
and an index with a malformed final value following a valid prefix.
The fixture is created outside the measured child process, and its input
hashes are checked before and after both binaries. Each process starts
with no previously published startup hint and has three excluded warmup
calls. This is a synthetic local no-receipt workload, not a complete
Minecraft launch or a cold-disk benchmark.

The baseline is `150c4e84`; both binaries are compiled independently from
the same `Cargo.lock`, integration harness, Rust 1.97.0 and test profile.
The test profile explicitly optimizes `serde_json` at level 3 and
`opencore-mojang` and `opencore-install` at level 2 (other crates retain
the workspace's test profile settings; debug info and incremental builds
are disabled, debug assertions and overflow checks enabled). Elapsed-time samples disable allocation bookkeeping (one
atomic tracking check remains in the test allocator). Five separate calls
measure additional peak logical requested live heap relative to call entry,
not the allocator's retained reserve or transient reallocation storage.
Process peak RSS includes whole-child activity and the inherited process
floor. Do not equate either metric with Android process PSS.

## Results

Five alternating process pairs per workload were pinned to one host CPU.
Depending on the index size, each process ran 12 to 40 timed calls.
The table shows the median of process medians, median of each process's
nearest-rank p90, and additional peak requested live heap (median across
the independently measured calls). Each candidate median was faster than
its paired baseline, 30/30 pairs in total.

| Workload | Baseline median (ms) | Candidate median (ms) | Baseline p90 (ms) | Candidate p90 (ms) | Added heap before → after (bytes) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Launch, 10 entries | 0.037673 | 0.036553 | 0.081926 | 0.069343 | 11,476 → 10,097 |
| Launch, 10,000 | 9.016692 | 3.192035 | 10.637040 | 4.677851 | 4,010,878 → 2,105,201 |
| Launch, 100,000 | 127.770681 | 42.007147 | 163.663531 | 52.150830 | 35,846,574 → 16,785,265 |
| Launch, 100,000, malformed final field | 175.130970 | 78.171938 | 199.178762 | 90.260330 | 35,845,343 → 16,785,394 |
| Prewarm, 10 entries | 0.037460 | 0.036169 | 0.044606 | 0.056826 | 11,476 → 10,097 |
| Prewarm, 100,000 | 129.853637 | 41.566525 | 146.155081 | 53.230796 | 35,846,574 → 16,785,265 |

The valid 100,000-entry index is 11,032,810 bytes, a synthetic stress
fixture rather than a claim about typical vanilla Minecraft size. On the actual no-receipt
launch API, the median decreased by 85.8 ms (67.1%), and its additional peak
logical live heap fell by 19,061,309 bytes (18.18 MiB, or 53.2%). The actual
prewarm API saved about 88.3 ms (68.0%) and the same amount of heap.
Whole-process host peak RSS medians for those two workloads were
48,328 → 21,364 KiB and 48,564 → 21,532 KiB, respectively. The large
malformed index still reports `ASSET_INDEX_INVALID` while using much
less temporary heap, with a median time reduction of 55.4%.
The two small-workload median differences are only about one microsecond;
small prewarm's p90 increased by roughly 12 µs. Do not infer a significant
small-index latency improvement from those results.

These are cloud-host measurements, not Android start-to-title time,
full launch memory, game FPS or battery use. Index sizes, storage, CPU and
other launcher work determine the achievable device benefit. The existing
receipt-managed launch path does not gain this structural-parse reduction
where it already skips that parse. The [raw host results](asset-index-validation-host.json)
retain all 30 process pairs, 1,360 timed calls and 300 separate heap calls.

The three differential schema tests compare validation success to the
original full `AssetIndex` deserializer (including ignored and invalid UTF-8,
duplicate fields/keys, sequence forms, overflow and type errors, deeply
nested values, all truncations and deterministic byte mutations). The three
public health regression tests cover unchanged schema acceptance and the
16 MiB boundary, symlink rejection, and unchanged receipt hash/error
handling. Prewarm does not make a persistent validity decision for launch.
An independent reviewer additionally compared the actual candidate decoder
against `serde_json::from_slice::<AssetIndex>` on 18 fixed edge inputs,
50,000 deterministic byte mutations (insertions/replacements/deletions)
and 360 nested unknown-field/depth cases, with no acceptance divergence.

The candidate also passed the independent Rust 1.97.0 Android ARM64
dependency/FFI check, `cargo check --locked --offline --target
aarch64-linux-android -p opencore-ffi -j2`, using the official Rust target
and NDK r27 API 29 Clang tools in a separate build target. This verifies
compilation against the actual Android target, not linking an APK or
execution on a phone.

The independently rerun host workspace suite passed 220 tests (0 failed,
9 ignored) with one test thread. The initial concurrent workspace run
failed the unchanged timing-based download mirror test
`measured_small_files_switch_sources_then_cool_down_a_bad_mirror` while
the ARM cross-check was compiling; the isolated test and subsequent full
serial suite both passed. Strict workspace Clippy (`--all-targets -- -D
warnings`) also passed. The timing-sensitive initial failure is retained
as a test-environment observation.

## Reproduce

Use Rust 1.97.0 and run from the repository root. Keep the baseline in an
independent source tree and target directory. If dependencies are not
already cached, run `cargo fetch --locked` in `rust/` before offline builds.

```sh
repo="$PWD"
scratch="$(mktemp -d)"
mkdir -p "$scratch/base"
git archive 150c4e84 | tar -x -C "$scratch/base"
mkdir -p "$scratch/base/rust/opencore-install/tests"
cp rust/opencore-install/tests/asset_index_bench.rs \
  rust/opencore-install/tests/asset_index_health.rs \
  "$scratch/base/rust/opencore-install/tests/"

build() (
  cd "$1/rust"
  CARGO_TARGET_DIR="$2" CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 \
    cargo test --locked --offline -j3 -p opencore-install \
    --test asset_index_health --test asset_index_bench \
    --config 'profile.test.package.serde_json.opt-level=3' \
    --config 'profile.test.package.opencore-mojang.opt-level=2' \
    --config 'profile.test.package.opencore-install.opt-level=2' \
    --message-format=json
)
build "$scratch/base" "$scratch/base-target"
build "$repo" "$scratch/new-target"
base_bin="$(find "$scratch/base-target/debug/deps" -type f -executable -name 'asset_index_bench-*')"
new_bin="$(find "$scratch/new-target/debug/deps" -type f -executable -name 'asset_index_bench-*')"
python3 scripts/benchmark_asset_index.py "$base_bin" "$new_bin" --pairs 5 \
  --profile 'test; serde_json=3, mojang=2, install=2; debug=0, incremental=0' \
  --output "$scratch/asset-index-validation-host.json"
```

The runner selects an available CPU (use `--cpu 0` to match the recorded
affinity when available). Do not run
concurrent build workloads while timing.
