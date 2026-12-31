#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
p="$(dirname "$here")"
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
cd "$p"
sha256sum -c "$here/pins.sha256"
python3 "$p/section-payload-owner-3d/prepare.py" "$out/generated"
cp "$here/adapter.rs" "$out/generated/"
cp "$here/verify.rs" "$out/generated/"
cp "$p/signed-section-game/controller.rs" "$out/generated/"
cp "$p/voxel-opt/native/world.rs" "$out/generated/"
"${RUSTC:-rustc}" --edition=2024 -C opt-level=3 "$out/generated/verify.rs" -o "$out/verify"
"$out/verify"
