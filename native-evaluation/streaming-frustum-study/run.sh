#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
: "${RUSTC:?verified Rust compiler}"
if [[ $# != 1 ]]; then echo 'usage: run.sh OUTDIR' >&2; exit 2; fi
mkdir "$1";out="$(realpath "$1")"
flags=(--edition=2024 -Awarnings -Copt-level=3 -Ccodegen-units=1)
link=(-Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1)
"$RUSTC" "${flags[@]}" verify-math.rs -o "$out/math-verify"
"$RUSTC" "${flags[@]}" verify.rs "${link[@]}" -o "$out/gles-verify"
"$RUSTC" "${flags[@]}" bench.rs "${link[@]}" -o "$out/bench"
"$RUSTC" "${flags[@]}" math-bench.rs -o "$out/math-bench"
"$out/math-verify" > "$out/math.txt"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
"$out/gles-verify" > "$out/gles.txt"
if [[ "${CPU:-}" ]]; then pin=(taskset -c "$CPU");else pin=();fi
"${pin[@]}" "$out/bench" > "$out/host.csv"
"${pin[@]}" "$out/math-bench" > "$out/math.csv"
