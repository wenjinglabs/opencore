#!/usr/bin/env bash
# Isolated experiment only; does not modify/build/sign the gameplay APK.
set -euo pipefail
if [[ $# != 2 ]]; then echo 'usage: build.sh host|android OUTDIR' >&2; exit 2; fi
root="$(cd "$(dirname "$0")" && pwd)"; mkdir -p "$2"; out="$(realpath "$2")"
(cd "$root"; sha256sum -c baseline-inputs.sha256)
rustc="${RUSTC:-rustc}"
flags=(--edition=2024 -Awarnings -Copt-level=3 -Ccodegen-units=1 -Cdebuginfo=0)
case "$1" in
    host)
        "$rustc" "${flags[@]}" "$root/paired.rs" -o "$out/paired"
        "$rustc" "${flags[@]}" "$root/render_probe.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/render_probe"
        ;;
    android)
        : "${NDK:?set verified NDK root}"
        llvm="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
        "$rustc" "${flags[@]}" --target aarch64-linux-android -C "linker=$llvm/aarch64-linux-android29-clang" \
            -Clink-arg=-lEGL -Clink-arg=-lGLESv3 -Clink-arg=-Wl,-z,max-page-size=16384 \
            -Clink-arg=-Wl,-z,common-page-size=16384 -Crelocation-model=pic -Cstrip=debuginfo "$root/render_probe.rs" -o "$out/render-probe-arm64"
        "$llvm/llvm-readelf" -h -l -d "$out/render-probe-arm64" > "$out/android-elf.txt"
        ;;
    *) exit 2 ;;
esac
