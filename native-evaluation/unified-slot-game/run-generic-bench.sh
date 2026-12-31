#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(git -C "$here" rev-parse --show-toplevel)"
: "${RUSTC:?verified Rust compiler}"
out="${1:-$(mktemp -d)}"; mkdir -p "$out"; out="$(realpath "$out")"
git -C "$repo" show "5500eef3f7d2c639d5ecf10d1899c0ead33d00a6:native-evaluation/voxel-opt/native/game.rs" > "$out/baseline.rs"
export SLOT_GAME_BASELINE="$out/baseline.rs"
export SLOT_GENERIC_GAME="$here/../voxel-opt/native/game.rs"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Awarnings "$here/generic-legacy-bench.rs" -o "$out/bench"
if [[ -n "${CPU:-}" ]];then taskset -c "$CPU" "$out/bench";else "$out/bench";fi
