# Shared asset pool: bounded index comparison

The optional shared asset pool is resolved in both Rust launch preflight
and final launch-plan preparation. Before selecting the pool, the public
`opencore_instance::asset_pool` function requires identical private and
shared asset-index bytes. Local asset objects still take precedence. The
64-byte hexadecimal pool marker, index-name restrictions, directory and
non-symlink regular-file checks remain in force.

Previously this comparison read two entire indexes into memory, each
limited to 16 MiB. It now opens and validates both files, compares the
exact bytes in chunks of up to 64 KiB, and checks EOF and the opened file
lengths. The marker also uses a fixed 64-byte read with an EOF check.
Truncated, growing, oversized, empty or unequal indexes are rejected, as are
I/O failures. This does not use hashes as an equality shortcut or add a
persistent trust cache. The existing file-system checks are not a security
sandbox or a guarantee against concurrent same-length modifications.

## Host A/B

The baseline is `44d5afd` with only the identical benchmark test added.
The independent candidate test binary contains the streaming comparison.
Both used Rust 1.97.0 on a Linux x86-64 Dot cloud host, Cargo's test profile
with `opencore-instance` at optimization level 2; other dependencies
used normal test settings. The runner alternated five process pairs on the
same allowed CPU, with identical external fixture bytes. Each process
excluded its first call and three warmups from elapsed medians. Actual
`asset_pool()` results and unchanged input files were checked.

| Bytes per index / comparison | Baseline warm median (ms) | Streaming (ms) | Baseline peak live heap delta (bytes) | Streaming (bytes) |
| --- | ---: | ---: | ---: | ---: |
| 2 B, equal | 0.016252 | 0.017323 | 1,820 | 1,756 |
| 8 KiB, equal | 0.017254 | 0.018364 | 17,996 | 17,932 |
| 1 MiB, equal | 0.456038 | 0.410915 | 2,098,764 | 132,620 |
| 4 MiB, equal | 2.620803 | 2.310544 | 8,390,220 | 132,620 |
| 16 MiB, equal | 19.415168 | 7.785198 | 33,556,044 | 132,620 |
| 16 MiB, differing near start | 16.969881 | 0.025617 | 33,556,044 | 132,620 |
| 16 MiB, differing near end | 24.233093 | 14.973135 | 33,556,044 | 132,620 |

For equal 16 MiB indexes, the measured allocation peak in an API call
fell from approximately 32 MiB to 129.5 KiB (99.6% lower in every sample).
The warm median call time fell by 59.9%, with five of five alternating
pairs faster and median P90 22.457 to 9.275 ms. Both unequal fixtures still
fail; the near-end case exercises almost the entire pair of indexes. The
two smallest equal fixtures took about one additional microsecond per
call, including the stricter length and EOF checks.

The allocator tracks logical requested live heap bytes above the starting
amount around each actual API call. It is not JVM heap, allocator reserve,
whole-process peak RSS or total Android memory. The two comparison buffers
are individually sized to the lesser of the validated index length and
64 KiB. Fixture creation was outside all timed/allocation-measured calls.
The counting allocator itself affects timing. Initial reads may have
warmed OS page cache; there is no physical cold-disk, Android-device,
Minecraft launch-time, battery or FPS claim.

See [raw host measurements](asset-pool-streaming-host.json) for fixture and
binary identities, timings, process CPU/RSS observations and build details.

## Reproduce

From `rust/`, with locked dependencies already available:

```sh
cargo test --locked --offline -j2 -p opencore-instance
cargo test --locked --offline -j2 -p opencore-instance \
  --config 'profile.test.package.opencore-instance.opt-level=2' \
  --test asset_pool_bench --no-run
```

Build the same benchmark file (`opencore-instance/tests/asset_pool_bench.rs`)
on the baseline and candidate using separate Cargo target directories and
the same flags. Use the exact benchmark executable paths printed by Cargo.
From the repository root:

```sh
python3 scripts/benchmark_asset_pool.py "$BASELINE_BINARY" "$CANDIDATE_BINARY" \
  --output /tmp/asset-pool-comparison.json --pairs 5
```

The script verifies different binary identities, generates shared-pool
fixtures outside the child processes, alternates A/B runs on a fixed
allowed CPU and records each sample. The ordinary unit and integration
tests additionally exercise short/interrupted reads, truncation/growth and
I/O faults, index length limits, differences across chunk boundaries and
near the end, marker/path validation, symlinks and local-object precedence.

## ARM64 Android compile check

The accepted production source also passed `cargo check` for
`aarch64-linux-android` through `opencore-ffi`, including the changed
`opencore-instance` and its dependent launch and install crates. This
was a cross-compilation check from the x86-64 host using Rust 1.97.0
with the Android ARM64 standard-library target, and the project's NDK
r27 (27.0.12077973, Clang 18.0.1, API 29). It did not involve a Gradle
APK build, a final linked ARM64 shared library, execution on an ARM
device, or an Android performance measurement.

With the corresponding Rust target and NDK installed, set
`NDK_BIN` to the directory containing the NDK host-toolchain binaries:

```sh
export CC_aarch64_linux_android="$NDK_BIN/aarch64-linux-android29-clang"
export CXX_aarch64_linux_android="$NDK_BIN/aarch64-linux-android29-clang++"
export AR_aarch64_linux_android="$NDK_BIN/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"
cd rust
cargo check --locked --target aarch64-linux-android -p opencore-ffi -j2
```
