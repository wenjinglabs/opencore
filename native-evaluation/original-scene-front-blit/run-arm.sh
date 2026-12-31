#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified Rust compiler}" "${NDK_LLVM:?verified NDK llvm path}"
if [[ $# != 1 ]];then echo 'usage: run-arm.sh NEW_OUTDIR' >&2;exit 2;fi
python3 "$here/prepare.py" "$1";out="$(realpath "$1")"
"$RUSTC" --edition=2024 -Awarnings -O -Ccodegen-units=1 --target aarch64-linux-android --crate-type staticlib "$out/arm-copy.rs" -o "$out/libscenecopy.a"
printf '{ global: opencore_scene_front_copy_probe; local: *; };\n' > "$out/probe.map"
"$NDK_LLVM/aarch64-linux-android29-clang" -shared -Wl,-u,opencore_scene_front_copy_probe -Wl,--no-undefined,-z,max-page-size=16384 -Wl,--version-script="$out/probe.map" "$out/libscenecopy.a" -lGLESv3 -lEGL -ldl -llog -lm -o "$out/libscenecopy.so"
"$NDK_LLVM/llvm-readelf" -h -l "$out/libscenecopy.so"
"$NDK_LLVM/llvm-readelf" -Ws "$out/libscenecopy.so" | grep -E 'opencore_scene_front_copy_probe|glBlitFramebuffer|glReadBuffer|glDrawBuffers|glGetFramebufferAttachmentParameteriv|glFinish|eglGetCurrentContext'
sha256sum "$out/libscenecopy.so"
