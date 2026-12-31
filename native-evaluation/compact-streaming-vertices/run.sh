#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
: "${RUSTC:?verified Rust compiler}"
if [[ $# != 1 ]]; then echo 'usage: run.sh OUTDIR' >&2; exit 2; fi
mkdir "$1"; out="$(realpath "$1")"
flags=(--edition=2024 -Awarnings -Copt-level=3 -Ccodegen-units=1)
if [[ "${V1:-0}" == 1 ]]; then flags+=(--cfg compact_vertex_v1); fi
link=(-Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1)
"$RUSTC" "${flags[@]}" mesh-verify.rs -o "$out/mesh-verify"
"$RUSTC" "${flags[@]}" mesh-bench.rs -o "$out/mesh-bench"
"$RUSTC" "${flags[@]}" verify.rs "${link[@]}" -o "$out/gles-verify"
"$RUSTC" "${flags[@]}" bench.rs "${link[@]}" -o "$out/bench"
"$out/mesh-verify" > "$out/mesh-verify.txt"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
"$out/gles-verify" > "$out/gles-verify.txt"
if [[ "${CPU:-}" ]]; then pin=(taskset -c "$CPU");else pin=();fi
"${pin[@]}" "$out/mesh-bench" > "$out/mesh.csv"
"${pin[@]}" "$out/bench" > "$out/render.csv"
