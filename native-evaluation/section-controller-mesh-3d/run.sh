#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
p="$(dirname "$here")"
out="$(mktemp -d)";trap 'rm -rf "$out"' EXIT
cd "$p"; sha256sum -c "$here/pins.sha256"
python3 "$p/section-mesh-3d/prepare.py" "$out/generated"
cat "$here/min-anchor.rs" >> "$out/generated/mesh3.rs"
cp "$p/section-controller-3d/adapter.rs" "$p/signed-section-game/controller.rs" "$here/check.rs" "$out/generated/"
"${RUSTC:?verified compiler}" --edition=2024 -C opt-level=3 -Awarnings "$out/generated/check.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/check"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$out/check"
