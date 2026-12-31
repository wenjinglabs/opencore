#!/usr/bin/env bash
# Source-only reproducible build. No fetches. Supply verified Rust and NDK.
set -euo pipefail
cd "$(dirname "$0")"
RUSTC=${RUSTC:-rustc}
MODE=${1:-host}
OUT=${2:?usage: build.sh host|android OUTDIR}
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)
flags=(--edition=2024 --crate-name typed_core -Copt-level=3 -Ccodegen-units=1)
"$RUSTC" --version
if [ "$MODE" = host ]; then
    "$RUSTC" "${flags[@]}" --test lib.rs -o "$OUT/rust-tests"
    "$OUT/rust-tests"
    "$RUSTC" "${flags[@]}" --crate-type staticlib,cdylib,rlib lib.rs --out-dir "$OUT"
    "${CC:-cc}" -std=c11 -O2 -Wall -Wextra -Werror c_test.c -L"$OUT" -Wl,-rpath,"$OUT" -ltyped_core -o "$OUT/c-host-test"
    "$OUT/c-host-test"
    "$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 transfer_bench.rs --extern typed_core="$OUT/libtyped_core.rlib" -o "$OUT/transfer-bench"
    if [ -n "${CPU:-}" ]; then taskset -c "$CPU" "$OUT/transfer-bench" > "$OUT/host-transfer.csv"
    else "$OUT/transfer-bench" > "$OUT/host-transfer.csv"; fi
elif [ "$MODE" = android ]; then
    : "${NDK_CLANG:?Set to verified NDK aarch64-linux-android29-clang}"
    "$RUSTC" "${flags[@]}" --crate-type staticlib,cdylib --target aarch64-linux-android -Cstrip=symbols -Clinker="$NDK_CLANG" -Clink-arg=-Wl,-z,max-page-size=16384 lib.rs --out-dir "$OUT"
    # Header/ABI also checked by the actual ARM64 C cross-link, not executed.
    "$NDK_CLANG" -std=c11 -Wall -Wextra -Werror -O2 c_test.c -L"$OUT" -ltyped_core -Wl,-z,max-page-size=16384 -o "$OUT/c-arm64-test"
    file "$OUT/libtyped_core.so" "$OUT/c-arm64-test"
    readelf -lW "$OUT/libtyped_core.so" | grep LOAD
    readelf -Ws "$OUT/libtyped_core.so" | awk '$8~/^tc_/&&$7!="UND"{print $8}' | sort -u
else
    echo "unknown mode" >&2; exit 2
fi
