#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
RUSTC=${RUSTC:-rustc}
TMP=$(mktemp -d)
trap 'rm -f "$TMP/tests" "$TMP/bench"; rmdir "$TMP"' EXIT
"$RUSTC" --version
python3 -B fingerprint_oracle.py
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 --test tests.rs -o "$TMP/tests"
"$TMP/tests"
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 bench.rs -o "$TMP/bench"
if [ -n "${CPU:-}" ]; then taskset -c "$CPU" "$TMP/bench" > "${OUT:-host-reproduced.csv}"
else "$TMP/bench" > "${OUT:-host-reproduced.csv}"; fi
python3 summarize.py "${OUT:-host-reproduced.csv}"
