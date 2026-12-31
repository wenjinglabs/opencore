#!/bin/bash
set -eu
cd "$(dirname "$0")"
RUSTC=${RUSTC:-rustc}
"$RUSTC" --version
for src in check host_probe lanes_probe; do "$RUSTC" --edition=2024 -C opt-level=3 -C codegen-units=1 -C overflow-checks=no "$src".rs -o "$src"; done
./check
for impl in host_probe lanes_probe; do for mode in reuse fresh; do taskset -c "${CPU:-4}" "./$impl" "$mode" > "$impl-$mode.csv"; done; done
python3 summary.py *-reuse.csv *-fresh.csv
