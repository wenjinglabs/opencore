#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified Rust compiler}"
if [[ $# != 1 ]];then echo 'usage: run.sh NEW_OUTDIR' >&2;exit 2;fi
python3 "$here/prepare.py" "$1";out="$(realpath "$1")"
flags=(--edition=2024 -Awarnings -O -Ccodegen-units=1 --cfg service_fault)
link=(-Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1)
for f in verify-present bench-present verify-copy service_check;do "$RUSTC" "${flags[@]}" "$out/$f.rs" "${link[@]}" -o "$out/$f";done
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
"$out/verify-present" > "$out/verify.txt"
"$out/verify-copy" > "$out/private-blit-regression.txt"
"$out/service_check" > "$out/base-regression.json"
if [[ "${CPU:-}" ]];then taskset -c "$CPU" "$out/bench-present" > "$out/host.csv";else "$out/bench-present" > "$out/host.csv";fi
