#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
: "${RUSTC:?verified rustc}"
: "${NDK_BIN:?verified Android NDK bin}"
[[ $# == 1 ]]||{ echo "usage: RUSTC=... NDK_BIN=... CPU1=5 CPU2=7 VERIFY_CPU=2 run.sh new-scratch-dir" >&2;exit 2;}
ROOT=$(realpath -m "$1");mkdir "$ROOT"
a=${CPU1:-5};b=${CPU2:-7};c=${VERIFY_CPU:-2}
flags=(--edition=2024 -Awarnings -Copt-level=3 -Ccodegen-units=1)
for v in C D E;do
 python3 prepare.py "$ROOT/$v" "$v"
 python3 prepare.py "$ROOT/${v}wire" "$v" --wire-oracle
 taskset -c "$c" "$RUSTC" "${flags[@]}" --cfg borrowed "$ROOT/$v/bench.rs" -o "$ROOT/$v/bench"
 taskset -c "$c" "$RUSTC" "${flags[@]}" --cfg borrowed --cfg alloc_probe "$ROOT/$v/bench.rs" -o "$ROOT/$v/alloc"
 taskset -c "$c" "$RUSTC" "${flags[@]}" "$ROOT/${v}wire/scene_verify.rs" -o "$ROOT/${v}wire/verify"
 taskset -c "$c" "$ROOT/${v}wire/verify" >"$ROOT/${v}wire/state.bin" 2>"$ROOT/scene-verify-$v.txt"
 taskset -c "$c" "$RUSTC" "${flags[@]}" --cfg borrowed --target aarch64-linux-android --crate-type cdylib -C linker="$NDK_BIN/aarch64-linux-android29-clang" -C link-arg=-Wl,-z,max-page-size=16384 "$ROOT/$v/arm.rs" -o "$ROOT/$v/libmcc1.so"
 { echo "Variant $v";stat -c '%s bytes' "$ROOT/$v/libmcc1.so";
 "$NDK_BIN/llvm-readelf" -h -l -Ws "$ROOT/$v/libmcc1.so"|grep -E 'Machine:|LOAD|mcc1_(encode|reopen|session)'
 "$NDK_BIN/llvm-nm" --size-sort --demangle "$ROOT/$v/libmcc1.so"|grep -E '(ColdSection.*encode|ColdSection.*parse|CheckedSection.*parse|owned_decode)'
 sha256sum "$ROOT/$v/libmcc1.so"|cut -d' ' -f1
 for sym in $("$NDK_BIN/llvm-nm" --size-sort "$ROOT/$v/libmcc1.so"|awk '/ColdSection6encode/{print $3}');do echo "$sym"; "$NDK_BIN/llvm-objdump" -d --disassemble-symbols="$sym" "$ROOT/$v/libmcc1.so"|grep -E 'sp, #-|sub[[:space:]]+sp|add[[:space:]]+sp|eor[[:space:]]+v|orr[[:space:]]+v|umaxv|cmeq|ldp[[:space:]]+q'|head -30;done
 } >"$ROOT/arm-$v.txt"
done
cmp "$ROOT/Cwire/state.bin" "$ROOT/Dwire/state.bin";cmp "$ROOT/Cwire/state.bin" "$ROOT/Ewire/state.bin"
sha256sum "$ROOT/Cwire/state.bin"|awk '{print $1}' >"$ROOT/scene-state-sha256.txt"
taskset -c "$c" "$RUSTC" "${flags[@]}" "$ROOT/E/endpoint_verify.rs" -o "$ROOT/E/endpoint-verify"
taskset -c "$c" "$ROOT/E/endpoint-verify" >"$ROOT/endpoint-verify.txt"
taskset -c "$c" "$RUSTC" "${flags[@]}" --cfg borrowed "$ROOT/E/codec_verify.rs" -o "$ROOT/E/codec-verify"
taskset -c "$c" "$ROOT/E/codec-verify" >"$ROOT/codec-verify-E.txt"
taskset -c "$c" "$RUSTC" --edition=2024 -Awarnings -Copt-level=3 --test "$ROOT/E/owner_gate.rs" -o "$ROOT/E/owner-tests"
taskset -c "$c" "$ROOT/E/owner-tests" --test-threads=1 >"$ROOT/owner-tests-E.txt"
python3 run_bench.py "$ROOT" "$a" >"$ROOT/host-cpu$a.csv"
python3 run_bench.py "$ROOT" "$b" >"$ROOT/host-cpu$b.csv"
python3 summarize.py "$ROOT/host-cpu$a.csv" "$ROOT/host-cpu$b.csv" >"$ROOT/summary.csv"
python3 run_bench.py "$ROOT" "$c" alloc >"$ROOT/allocation.csv"
python3 verify_alloc.py "$ROOT/allocation.csv" >"$ROOT/allocation-verify.txt"
