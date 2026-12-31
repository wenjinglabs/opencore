#!/usr/bin/env bash
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
: "${OUT:?output directory outside source}"
RUSTC="${RUSTC:-rustc}"
CPU="${CPU:-0}"
[[ $# -gt 0 ]] || { echo 'Supply authorized closed region files only' >&2; exit 2; }
mkdir -p "$OUT"
"$RUSTC" --edition=2021 -O -Ccodegen-units=1 -Awarnings "$HERE/probe.rs" -o "$OUT/probe"
taskset -c "$CPU" "$OUT/probe" "$OUT" "$@" > "$OUT/host.csv"
"$RUSTC" --edition=2021 -O -Awarnings --target aarch64-linux-android --crate-type lib --emit=obj "$HERE/arm.rs" -o "$OUT/read-arm64.o"
