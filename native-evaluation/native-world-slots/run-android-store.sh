#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
RUSTC=${RUSTC:-rustc}
TMP=$(mktemp -d)
trap 'rm -f "$TMP/tests" "$TMP/probe.so"; rmdir "$TMP"' EXIT
"$RUSTC" --version
"$RUSTC" --edition=2024 -Copt-level=2 --test android_store_tests.rs -o "$TMP/tests"
"$TMP/tests"
if [[ -n "${LINKER:-}" ]]; then
    "$RUSTC" --edition=2024 -Copt-level=3 --crate-type=cdylib --target=aarch64-linux-android "-Clinker=$LINKER" -Clink-arg=-Wl,-z,max-page-size=16384 android_store_arm.rs -o "$TMP/probe.so"
    file "$TMP/probe.so"
    readelf -Ws "$TMP/probe.so" | grep -E ' (mkdirat|openat|linkat|renameat|flock|unlinkat)(@|$)'
    readelf -lW "$TMP/probe.so" | grep LOAD
fi
