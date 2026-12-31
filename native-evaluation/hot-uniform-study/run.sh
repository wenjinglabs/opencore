#!/usr/bin/env bash
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
: "${OUT:?output directory outside repo}"
RUSTC="${RUSTC:-rustc}"
CPU="${CPU:-0}"
mkdir -p "$OUT"
for target in probe activation_probe; do
 "$RUSTC" --edition=2021 -O -Ccodegen-units=1 -Awarnings "$HERE/$target.rs" -o "$OUT/$target"
 taskset -c "$CPU" "$OUT/$target" > "$OUT/$target.csv"
done
"$RUSTC" --edition=2021 -O -Awarnings --target aarch64-linux-android --crate-type lib --emit=obj "$HERE/arm.rs" -o "$OUT/hot-arm64.o"
