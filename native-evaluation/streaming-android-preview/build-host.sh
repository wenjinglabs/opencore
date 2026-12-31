#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified Rust compiler}" "${JNI_INCLUDE:?verified JNI header directory}" "${JAVAC:?host javac or jdk.compiler wrapper}"
out="${1:-$(mktemp -d)}";mkdir -p "$out";out="$(realpath "$out")"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --crate-type staticlib "$here/native/lib.rs" -o "$out/libstream.a"
cc -std=c11 -O2 -fPIC -shared -I"$JNI_INCLUDE" -I"$JNI_INCLUDE/linux" "$here/native/jni.c" "$here/tests/host-egl.c" "$out/libstream.a" -Wl,--no-undefined -Wl,--exclude-libs,ALL -l:libGLESv2.so.2 -l:libEGL.so.1 -ldl -lpthread -lm -o "$out/libstreamingpreview.so"
mkdir -p "$out/classes"
"$JAVAC" -d "$out/classes" "$here/tests/io/opencore/voxelpreview/"*.java
