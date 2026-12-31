#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(git -C "$here" rev-parse --show-toplevel)"
: "${RUSTC:?verified Rust compiler}"
out="${1:-$(mktemp -d)}"; mkdir -p "$out"; out="$(realpath "$out")"
# Exact immutable pre-change source, no edited baseline or second implementation.
pin=f2e32e92c27c1ae0f3841bca155c3fb60f4ab548
git -C "$repo" show "$pin:native-evaluation/voxel-opt/native/game.rs" > "$out/baseline.rs"
export MATERIAL_BASELINE_GAME="$out/baseline.rs"
export MATERIAL_CANDIDATE_GAME="$here/../native/game.rs"
sha256sum "$out/baseline.rs" "$MATERIAL_CANDIDATE_GAME"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings "$here/replay.rs" -o "$out/replay"
"$out/replay"
