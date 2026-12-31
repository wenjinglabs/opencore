#!/usr/bin/env bash
# Source-only actual Mesa parity rejection. No timing, no production route.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?set verified Rust compiler}"
if [[ $# != 1 ]];then echo 'usage: run.sh NEW_OUTDIR' >&2;exit 2;fi
python3 "$here/prepare.py" "$1"
out="$(realpath "$1")"
flags=(--edition=2024 -Awarnings -O -Ccodegen-units=1 --cfg service_fault)
link=(-Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1)
for f in verify-direct verify-parity verify-edge;do "$RUSTC" "${flags[@]}" "$out/$f.rs" "${link[@]}" -o "$out/$f";done
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true
for cpu in 5 8;do
 taskset -c "$cpu" "$out/verify-direct" > "$out/route-controls$cpu.txt" 2>"$out/route-controls$cpu-log.txt"
 taskset -c "$cpu" "$out/verify-parity" > "$out/parity$cpu.csv" 2>"$out/parity$cpu-log.txt"
 taskset -c "$cpu" "$out/verify-edge" > "$out/edge$cpu.txt" 2>"$out/edge$cpu-log.txt"
done
cmp "$out/route-controls5.txt" "$out/route-controls8.txt"
cmp "$out/route-controls5-log.txt" "$out/route-controls8-log.txt"
cmp "$out/edge5.txt" "$out/edge8.txt"
python3 "$here/summarize.py" "$out/parity5.csv" "$out/parity8.csv" > "$out/summary.json"
# Untouched baseline refuses same actual depth24 config; generated
# comparator changes admission only.
python3 "$here/../original-scene-egl-present/prepare.py" "$out/legacy"
cp "$here/verify-legacy-reject.rs" "$out/legacy/"
"$RUSTC" "${flags[@]}" "$out/legacy/verify-legacy-reject.rs" "${link[@]}" -o "$out/legacy/verify"
taskset -c 8 "$out/legacy/verify" > "$out/legacy-reject.txt" 2> "$out/legacy-reject-log.txt"
