#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified Rust compiler}"
if [[ $# != 1 ]];then echo 'usage: run.sh NEW_OUTDIR' >&2;exit 2;fi
python3 "$here/prepare.py" "$1";out="$(realpath "$1")"
flags=(--edition=2024 -Awarnings -Copt-level=3 -Ccodegen-units=1)
link=(-Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1)
for f in verify-math verify-frustum bench-frustum math-bench;do "$RUSTC" "${flags[@]}" "$out/$f.rs" "${link[@]}" -o "$out/$f";done
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
"$out/verify-math" > "$out/math.txt"
"$out/verify-frustum" > "$out/gles.txt"
if [[ "${CPU:-}" ]];then taskset -c "$CPU" "$out/bench-frustum" > "$out/host.csv";taskset -c "$CPU" "$out/math-bench" > "$out/math-host.csv";else "$out/bench-frustum" > "$out/host.csv";"$out/math-bench" > "$out/math-host.csv";fi
