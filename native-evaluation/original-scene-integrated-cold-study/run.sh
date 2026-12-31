#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
: "${RUSTC:?verified rustc}"
: "${NDK_BIN:?verified Android NDK bin}"
[[ $# == 1 ]]||{ echo "usage: RUSTC=... NDK_BIN=... CPU1=5 CPU2=7 GL_CPU1=2 GL_CPU2=4 VERIFY_CPU=2 run.sh new-scratch-dir" >&2;exit 2;}
ROOT=$(realpath -m "$1");mkdir "$ROOT"
a=${CPU1:-5};b=${CPU2:-7};c=${VERIFY_CPU:-2};g1=${GL_CPU1:-2};g2=${GL_CPU2:-4}
flags=(--edition=2024 -Awarnings -Copt-level=3 -Ccodegen-units=1)
for v in A T D F;do
 python3 prepare.py "$ROOT/$v" "$v"
 python3 prepare.py "$ROOT/${v}wire" "$v" --wire-oracle
 fs=();[[ $v == A || $v == T ]]||fs=(--cfg borrowed)
 taskset -c "$c" "$RUSTC" "${flags[@]}" "${fs[@]}" "$ROOT/$v/bench.rs" -o "$ROOT/$v/bench"
 taskset -c "$c" "$RUSTC" "${flags[@]}" "${fs[@]}" --cfg alloc_probe "$ROOT/$v/bench.rs" -o "$ROOT/$v/alloc"
 taskset -c "$c" "$RUSTC" "${flags[@]}" "$ROOT/${v}wire/scene_verify.rs" -o "$ROOT/${v}wire/verify"
 taskset -c "$c" "$ROOT/${v}wire/verify" >"$ROOT/${v}wire/state.bin" 2>"$ROOT/scene-verify-$v.txt"
 taskset -c "$c" "$RUSTC" "${flags[@]}" "${fs[@]}" --target aarch64-linux-android --crate-type cdylib -C linker="$NDK_BIN/aarch64-linux-android29-clang" -C link-arg=-Wl,-z,max-page-size=16384 "$ROOT/$v/arm.rs" -o "$ROOT/$v/libmcc1.so"
 { echo "Variant $v";stat -c '%s bytes' "$ROOT/$v/libmcc1.so";
 "$NDK_BIN/llvm-readelf" -h -l -Ws "$ROOT/$v/libmcc1.so"|grep -E 'Machine:|LOAD|mcc1_(encode|reopen|session)'
 "$NDK_BIN/llvm-nm" --size-sort --demangle "$ROOT/$v/libmcc1.so"|grep -E '(ColdSection.*encode|ColdSection.*parse|CheckedSection.*parse|owned_decode|Terrain.*cells)'
 sha256sum "$ROOT/$v/libmcc1.so"|cut -d' ' -f1
 } >"$ROOT/arm-$v.txt"
done
for v in T D F;do cmp "$ROOT/Awire/state.bin" "$ROOT/${v}wire/state.bin";done
sha256sum "$ROOT/Awire/state.bin"|awk '{print $1}' >"$ROOT/scene-state-sha256.txt"
for v in A F;do
 python3 prepare.py "$ROOT/${v}px" "$v" --pixel-oracle
 taskset -c "$c" "$RUSTC" "${flags[@]}" --cfg service_fault "$ROOT/${v}px/service_check.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$ROOT/${v}px/verify"
 EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=1 MESA_SHADER_CACHE_DISABLE=true PIXEL_DUMP="$ROOT/${v}px/pixels.bin" taskset -c "$c" "$ROOT/${v}px/verify" >"$ROOT/mesa-$v.json"
 taskset -c "$c" "$RUSTC" "${flags[@]}" --cfg service_fault "$ROOT/$v/render_bench.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$ROOT/$v/render-bench"
done
cmp "$ROOT/Apx/pixels.bin" "$ROOT/Fpx/pixels.bin";cmp "$ROOT/mesa-A.json" "$ROOT/mesa-F.json"
sha256sum "$ROOT/Apx/pixels.bin"|awk '{print $1}' >"$ROOT/mesa-pixels-sha256.txt"
stat -c %s "$ROOT/Apx/pixels.bin" > "$ROOT/mesa-pixels-bytes.txt"
python3 run_bench.py "$ROOT" "$a" >"$ROOT/host-cpu$a.csv"
python3 run_bench.py "$ROOT" "$b" >"$ROOT/host-cpu$b.csv"
python3 summarize.py "$ROOT/host-cpu$a.csv" "$ROOT/host-cpu$b.csv" >"$ROOT/summary.csv"
python3 run_bench.py "$ROOT" "$c" alloc >"$ROOT/allocation.csv"
python3 verify_alloc.py "$ROOT/allocation.csv" >"$ROOT/allocation-verify.txt"
python3 run_render.py "$ROOT" "$g1" >"$ROOT/render-cpu$g1.csv"
python3 run_render.py "$ROOT" "$g2" >"$ROOT/render-cpu$g2.csv"
python3 summarize_render.py "$ROOT/render-cpu$g1.csv" "$ROOT/render-cpu$g2.csv" >"$ROOT/render-summary.csv"
