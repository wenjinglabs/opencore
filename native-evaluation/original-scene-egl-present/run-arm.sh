#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified Rust compiler}" "${NDK_LLVM:?verified NDK llvm path}"
if [[ $# != 1 ]];then echo 'usage: run-arm.sh NEW_OUTDIR' >&2;exit 2;fi
python3 "$here/prepare.py" "$1";out="$(realpath "$1")"
"$RUSTC" --edition=2024 -Awarnings -O -Ccodegen-units=1 --target aarch64-linux-android --crate-type staticlib "$out/arm-present.rs" -o "$out/libscenepresent.a"
printf '{ global: opencore_scene_default_swap_probe; local: *; };\n' > "$out/probe.map"
"$NDK_LLVM/aarch64-linux-android29-clang" -shared -Wl,-u,opencore_scene_default_swap_probe -Wl,--no-undefined,-z,max-page-size=16384 -Wl,--version-script="$out/probe.map" "$out/libscenepresent.a" -lGLESv3 -lEGL -ldl -llog -lm -o "$out/libscenepresent.so"
"$NDK_LLVM/llvm-readelf" -h -l "$out/libscenepresent.so"
"$NDK_LLVM/llvm-readelf" -Ws "$out/libscenepresent.so" | grep -E 'opencore_scene_default_swap_probe|eglSwapBuffers|eglQuerySurface|eglQueryContext|eglGetConfigAttrib|eglGetCurrentSurface|glBlitFramebuffer|glFinish'
sha256sum "$out/libscenepresent.so"
