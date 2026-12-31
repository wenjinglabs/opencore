#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
RUSTC=${RUSTC:-rustc}
TMP=$(mktemp -d)
trap 'rm -f "$TMP/tests" "$TMP/arm.o"; rmdir "$TMP"' EXIT
"$RUSTC" --version
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 --test tests.rs -o "$TMP/tests"
"$TMP/tests"
if [[ "${ARM64:-0}" == 1 ]]; then
    "$RUSTC" --edition=2024 -Copt-level=3 --crate-type=lib --emit=obj --target=aarch64-linux-android arm.rs -o "$TMP/arm.o"
    file "$TMP/arm.o"
fi
