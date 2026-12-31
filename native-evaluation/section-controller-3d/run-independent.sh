#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
parent="$(dirname "$here")"
: "${RUSTC:?verified Rust compiler}"
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
cd "$parent"
sha256sum -c "$here/pins.sha256"
sha256sum -c "$here/independent-pins.sha256"
python3 "$parent/section-mesh-3d/prepare.py" "$out/generated"
cp "$here/adapter.rs" "$parent/signed-section-game/controller.rs" "$out/generated/"
cp "$here/independent.rs" "$out/"
"$RUSTC" --edition=2024 -Awarnings -Copt-level=3 -Ccodegen-units=1 "$out/independent.rs" -o "$out/independent"
"$out/independent"
