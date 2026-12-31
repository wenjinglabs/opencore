#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(git -C "$here" rev-parse --show-toplevel)"
: "${RUSTC:?verified Rust compiler}"
out="${1:-$(mktemp -d)}"; mkdir -p "$out"; out="$(realpath "$out")"
pin=5500eef3f7d2c639d5ecf10d1899c0ead33d00a6
git -C "$repo" show "$pin:native-evaluation/voxel-opt/native/game.rs" > "$out/baseline.rs"
export SLOT_GAME_BASELINE="$out/baseline.rs"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings "$here/verify.rs" -o "$out/verify"
"$out/verify"
