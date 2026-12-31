#!/bin/sh
# Local pinned source prepared by ../prepare.py; no network or game.
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
test "$#" -eq 2
PREPARED=$(CDPATH= cd -- "$1" && pwd)
OUT=$2
test ! -e "$OUT"
mkdir -p "$OUT"
OUT=$(CDPATH= cd -- "$OUT" && pwd)
RUSTC=${RUSTC:-rustc}
CPU=${CPU:-0}
"$RUSTC" --version
"$RUSTC" --edition 2024 --crate-name base --crate-type rlib -C opt-level=3 -C codegen-units=1   "$PREPARED/base/lib.rs" -o "$OUT/libbase.rlib"
for variant in global scratch; do
  "$RUSTC" --edition 2024 --crate-name trial --crate-type rlib -C opt-level=3 -C codegen-units=1     "$PREPARED/$variant/lib.rs" -o "$OUT/libtrial.rlib"
  for test_name in stream save save-repeat; do
    "$RUSTC" --edition 2024 -C opt-level=3 -C codegen-units=1 --extern base="$OUT/libbase.rlib"       --extern trial="$OUT/libtrial.rlib" "$here/$test_name.rs" -o "$OUT/$test_name-$variant"
    taskset -c "$CPU" "$OUT/$test_name-$variant" >"$OUT/$test_name-$variant.csv"
  done
done
