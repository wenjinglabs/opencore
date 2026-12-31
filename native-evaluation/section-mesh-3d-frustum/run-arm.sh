#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified Rust compiler}" "${NDK_LLVM:?verified NDK llvm path}"
if [[ $# != 1 ]];then echo 'usage: run-arm.sh NEW_OUTDIR' >&2;exit 2;fi
python3 "$here/prepare.py" "$1";out="$(realpath "$1")"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Awarnings --target aarch64-linux-android --crate-type staticlib "$out/arm-frustum.rs" -o "$out/libmesh3frustum.a"
printf '{ global: opencore_mesh3_frustum_probe; local: *; };\n' > "$out/probe.map"
"$NDK_LLVM/aarch64-linux-android29-clang" -shared -Wl,-u,opencore_mesh3_frustum_probe -Wl,--no-undefined,-z,max-page-size=16384 -Wl,--version-script="$out/probe.map" "$out/libmesh3frustum.a" -lGLESv3 -lEGL -ldl -llog -lm -o "$out/libmesh3frustum.so"
"$NDK_LLVM/llvm-readelf" -h -l "$out/libmesh3frustum.so"
"$NDK_LLVM/llvm-readelf" -Ws "$out/libmesh3frustum.so" | grep -E 'opencore_mesh3_frustum_probe|glDrawArrays|glVertexAttribIPointer|glUniform3fv|glBufferData|eglGetCurrentContext'
sha256sum "$out/libmesh3frustum.so"
