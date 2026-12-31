#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
RUSTC=${RUSTC:-rustc}
TMP=$(mktemp -d)
trap 'rm -f "$TMP/tests" "$TMP/bench" "$TMP/borrow-fail" "$TMP/borrow.log"; rmdir "$TMP"' EXIT
"$RUSTC" --version
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 --test tests.rs -o "$TMP/tests"
"$TMP/tests"
if "$RUSTC" --edition=2024 borrow_fail.rs -o "$TMP/borrow-fail" 2>"$TMP/borrow.log"; then
    echo 'ERROR: mutable access compiled while borrowed view remains live' >&2
    exit 1
fi
grep -q 'error\[E0502\]' "$TMP/borrow.log"
echo 'immutable borrow compile-fail E0502: PASS'
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 bench.rs -o "$TMP/bench"
if [ -n "${CPU:-}" ]; then
    taskset -c "$CPU" "$TMP/bench" > "${OUT:-host-reproduced.csv}"
else
    "$TMP/bench" > "${OUT:-host-reproduced.csv}"
fi
python3 summarize.py "${OUT:-host-reproduced.csv}"
