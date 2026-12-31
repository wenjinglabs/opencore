#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
: "${RUSTC:?verified rustc}"
if [[ $# != 1 ]]; then echo 'usage: run.sh OUTDIR' >&2; exit 2; fi
mkdir "$1";out="$(realpath "$1")"
flags=(--edition=2024 -Awarnings -Copt-level=3 -Ccodegen-units=1)
v=""
if [[ "${V1:-0}" == 1 ]]; then flags+=(--cfg terrain_v1);v="_v1";fi
"$RUSTC" "${flags[@]}" "verify${v}.rs" -o "$out/verify"
"$RUSTC" "${flags[@]}" "bench${v}.rs" -o "$out/bench"
"$out/verify" > "$out/verify.txt"
if [[ "${CPU:-}" ]]; then taskset -c "$CPU" "$out/bench" > "$out/host.csv"; else "$out/bench" > "$out/host.csv";fi
