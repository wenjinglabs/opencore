#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified Rust compiler}"
if [[ $# != 1 ]];then echo 'usage: run.sh NEW_OUTDIR' >&2;exit 2;fi
python3 "$here/prepare.py" "$1";out="$(realpath "$1")"
flags=(--edition=2024 -Awarnings -Copt-level=3 -Ccodegen-units=1)
link=(-Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1)
"$RUSTC" "${flags[@]}" --cfg cache_fault "$out/verify-selective.rs" "${link[@]}" -o "$out/verify-selective"
"$RUSTC" "${flags[@]}" "$out/bench-selective.rs" "${link[@]}" -o "$out/bench-selective"
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
"$out/verify-selective" > "$out/verify.txt"
if [[ "${CPU:-}" ]];then taskset -c "$CPU" "$out/bench-selective" > "$out/host.csv";else "$out/bench-selective" > "$out/host.csv";fi
