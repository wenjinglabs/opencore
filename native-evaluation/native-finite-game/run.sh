#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
RUSTC=${RUSTC:-rustc}
TMP=$(mktemp -d)
trap 'rm -f "$TMP/tests" "$TMP/bench" "$TMP/arm.o" "$TMP/probe.so" "$TMP/movement"; rmdir "$TMP"' EXIT
"$RUSTC" --version
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 --test tests.rs -o "$TMP/tests"
"$TMP/tests"
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 bench.rs -o "$TMP/bench"
if [[ -n "${CPU:-}" ]]; then taskset -c "$CPU" "$TMP/bench" >"${OUT:-host-reproduced.csv}" 2>"${EMPTY_OUT:-no-stock-reproduced.csv}"
else "$TMP/bench" >"${OUT:-host-reproduced.csv}" 2>"${EMPTY_OUT:-no-stock-reproduced.csv}"; fi
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 movement.rs -o "$TMP/movement"
if [[ -n "${CPU:-}" ]]; then taskset -c "$CPU" "$TMP/movement" >"${MOVE_OUT:-movement-reproduced.csv}"
else "$TMP/movement" >"${MOVE_OUT:-movement-reproduced.csv}"; fi
if [[ "${ARM64:-0}" == 1 ]]; then
 "$RUSTC" --edition=2024 -Copt-level=3 --crate-type=lib --emit=obj --target=aarch64-linux-android arm.rs -o "$TMP/arm.o"
 file "$TMP/arm.o"
fi
if [[ -n "${LINKER:-}" ]]; then
 "$RUSTC" --edition=2024 -Copt-level=3 --crate-type=cdylib --target=aarch64-linux-android "-Clinker=$LINKER" -Clink-arg=-Wl,-z,max-page-size=16384 arm.rs -o "$TMP/probe.so"
 file "$TMP/probe.so"
 readelf -lW "$TMP/probe.so" | grep LOAD
fi
