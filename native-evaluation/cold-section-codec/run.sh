#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
RUSTC=${RUSTC:-rustc}
TMP=$(mktemp -d)
trap 'rm -f "$TMP/tests" "$TMP/bench" "$TMP/arm.o"; rmdir "$TMP"' EXIT
"$RUSTC" --version
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 --test tests.rs -o "$TMP/tests"
"$TMP/tests"
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 bench.rs -o "$TMP/bench"
if [[ -n "${CPU:-}" ]]; then taskset -c "$CPU" "$TMP/bench" >"${OUT:-host-reproduced.csv}" 2>"${COLD_OUT:-cold-ops-reproduced.csv}"
else "$TMP/bench" >"${OUT:-host-reproduced.csv}" 2>"${COLD_OUT:-cold-ops-reproduced.csv}"; fi
if [[ "${ARM64:-0}" == 1 ]]; then
 "$RUSTC" --edition=2024 -Copt-level=3 --crate-type=lib --emit=obj --target=aarch64-linux-android arm.rs -o "$TMP/arm.o"
 file "$TMP/arm.o"
fi
