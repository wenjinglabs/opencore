#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
RUSTC=${RUSTC:-rustc}
TMP=$(mktemp -d)
trap 'rm -f "$TMP/tests" "$TMP/arm.o" "$TMP/probe.so"; rmdir "$TMP"' EXIT
"$RUSTC" --version
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 --test store_tests.rs -o "$TMP/tests"
"$TMP/tests"
if [[ "${ARM64:-0}" == 1 ]]; then
 "$RUSTC" --edition=2024 -Copt-level=3 --crate-type=lib --emit=obj --target=aarch64-linux-android store_arm.rs -o "$TMP/arm.o"
 file "$TMP/arm.o"
fi
if [[ -n "${LINKER:-}" ]]; then
 "$RUSTC" --edition=2024 -Copt-level=3 --crate-type=cdylib --target=aarch64-linux-android "-Clinker=$LINKER" -Clink-arg=-Wl,-z,max-page-size=16384 store_arm.rs -o "$TMP/probe.so"
 file "$TMP/probe.so"
 readelf -Ws "$TMP/probe.so" | grep -E ' (syscall|mkdirat|openat|renameat|flock|unlinkat)(@|$)'
 readelf -lW "$TMP/probe.so" | grep LOAD
fi
