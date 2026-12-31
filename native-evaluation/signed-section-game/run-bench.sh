#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)";repo="$(git -C "$here" rev-parse --show-toplevel)"
: "${RUSTC:?verified Rust compiler}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
git -C "$repo" show "88aafcaf662e1ccb3415d703f2184704fa6e6bd0:native-evaluation/voxel-opt/native/game.rs" > "$out/baseline.rs"
export SIGNED_GAME_BASELINE="$out/baseline.rs"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Awarnings "$here/bench.rs" -o "$out/bench"
if [[ -n "${CPU:-}" ]];then taskset -c "$CPU" "$out/bench";else "$out/bench";fi
