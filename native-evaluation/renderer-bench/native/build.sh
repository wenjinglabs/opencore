#!/usr/bin/env bash
set -euo pipefail
if [[ $# != 2 ]]; then echo "usage: build.sh host|android OUTDIR" >&2; exit 2; fi
here="$(cd "$(dirname "$0")" && pwd)"; mkdir -p "$2"; out="$(realpath "$2")"
(cd "$here"; sha256sum -c source-inputs.sha256; sha256sum -c adaptation.sha256)
mode="$1"
rustc="${RUSTC:-rustc}"
flags=(--edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=no)
if [[ "$mode" == android ]]; then
    : "${NDK:?set verified NDK root}"
    flags+=(--target aarch64-linux-android)
elif [[ "$mode" != host ]]; then exit 2; fi
"$rustc" "${flags[@]}" --crate-name paddingbench --crate-type rlib "$here/src/padding.rs" -o "$out/libpaddingbench.rlib"
"$rustc" "${flags[@]}" --crate-name sidesbench --crate-type rlib "$here/src/sides.rs" -o "$out/libsidesbench.rlib"
link=(--extern "paddingbench=$out/libpaddingbench.rlib" --extern "sidesbench=$out/libsidesbench.rlib" -L "dependency=$out")
if [[ "$mode" == host ]]; then
    "$rustc" "${flags[@]}" "${link[@]}" --crate-name rendererbench --crate-type rlib "$here/src/lib.rs" -o "$out/librendererbench.rlib"
    "$rustc" "${flags[@]}" "${link[@]}" --extern "rendererbench=$out/librendererbench.rlib" "$here/src/main.rs" -o "$out/rendererbench-host"
else
    "$rustc" "${flags[@]}" "${link[@]}" --crate-name rendererbench --crate-type staticlib "$here/src/lib.rs" -o "$out/librendererbench.a"
    llvm="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
    cc="$llvm/aarch64-linux-android29-clang"
    "$cc" -Wall -Wextra -Werror -O2 -fPIC -shared "$here/src/bench_jni.c" "$out/librendererbench.a" \
      -Wl,--gc-sections,--no-undefined,-z,max-page-size=16384,-z,common-page-size=16384 \
      "-Wl,--version-script=$here/src/exports.map" -llog -ldl -lm -o "$out/librendererbench.so"
    "$llvm/llvm-strip" --strip-unneeded "$out/librendererbench.so"
    "$llvm/llvm-readelf" -h -l -d --dyn-syms "$out/librendererbench.so" > "$out/elf.txt"
fi
