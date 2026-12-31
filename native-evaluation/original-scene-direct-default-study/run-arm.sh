#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified rustc}"
: "${NDKBIN:?verified NDK LLVM toolchain bin}"
if [[ $# != 1 ]];then echo "usage: run-arm.sh NEW_OUTDIR" >&2;exit 2;fi
python3 "$here/prepare.py" "$1"
out="$(realpath "$1")"
"$RUSTC" --edition=2024 -Awarnings -O -Ccodegen-units=1 --target aarch64-linux-android --crate-type cdylib -C linker="$NDKBIN/aarch64-linux-android29-clang" -C link-args="-lGLESv3 -lEGL -Wl,-z,max-page-size=16384" "$out/arm-direct.rs" -o "$out/arm-direct.so"
"$NDKBIN/llvm-readelf" -h -l -d --dyn-syms "$out/arm-direct.so" | grep -E 'Machine:|Class:|LOAD|NEEDED|eglSwapBuffers|glFinish|glBindFramebuffer|glGetString|opencore_rejected_direct_default_probe'
