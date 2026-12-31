#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
: "${RUSTC:?verified rustc}" "${NDK_BIN:?verified Android NDK LLVM bin}"
[[ $# == 1 ]]||{ echo "RUSTC=... NDK_BIN=... CPU1=5 CPU2=7 VERIFY_CPU=3 run.sh fresh-scratch" >&2;exit 2;}
ROOT=$(realpath -m "$1");mkdir "$ROOT"
a=${CPU1:-5};b=${CPU2:-7};c=${VERIFY_CPU:-3}
flags=(--edition=2024 -Awarnings -Copt-level=3 -Ccodegen-units=1)
for v in P A F;do python3 prepare.py "$ROOT/$v" "$v";done
taskset -c "$c" "$RUSTC" "${flags[@]}" "$ROOT/P/profile.rs" -o "$ROOT/P/profile"
taskset -c "$a" "$ROOT/P/profile" >"$ROOT/profile-cpu$a.csv" 2>"$ROOT/profile-cpu$a.log"
taskset -c "$b" "$ROOT/P/profile" >"$ROOT/profile-cpu$b.csv" 2>"$ROOT/profile-cpu$b.log"
for v in A F;do
 taskset -c "$c" "$RUSTC" "${flags[@]}" --cfg first_key_oracle "$ROOT/$v/authority_verify.rs" -o "$ROOT/$v/authority_verify"
 taskset -c "$c" "$ROOT/$v/authority_verify" >"$ROOT/$v/authority.bin" 2>"$ROOT/authority-$v.txt"
 taskset -c "$c" "$RUSTC" "${flags[@]}" "$ROOT/$v/math_verify.rs" -o "$ROOT/$v/math_verify"
 taskset -c "$c" "$ROOT/$v/math_verify" >"$ROOT/$v/state.bin" 2>"$ROOT/verify-$v.txt"
done
cmp "$ROOT/A/authority.bin" "$ROOT/F/authority.bin";cmp "$ROOT/A/state.bin" "$ROOT/F/state.bin"
sha256sum "$ROOT/A/authority.bin"|awk '{print $1}' >"$ROOT/authority-sha256.txt"
stat -c %s "$ROOT/A/authority.bin" >"$ROOT/authority-bytes.txt"
sha256sum "$ROOT/A/state.bin"|awk '{print $1}' >"$ROOT/state-sha256.txt"
stat -c %s "$ROOT/A/state.bin" >"$ROOT/state-bytes.txt"
cmp "$ROOT/state-sha256.txt" ../finite-control-math-study/results/state-sha256.txt
python3 source_check.py "$ROOT" >"$ROOT/shared-source-check.txt"
for v in A F;do
 taskset -c "$c" "$RUSTC" "${flags[@]}" "$ROOT/$v/auth_bench.rs" -o "$ROOT/$v/auth_bench"
 taskset -c "$c" "$RUSTC" "${flags[@]}" "$ROOT/$v/auth_alloc.rs" -o "$ROOT/$v/auth_alloc"
 taskset -c "$c" "$ROOT/$v/auth_alloc" >"$ROOT/alloc-$v.csv"
 taskset -c "$c" "$RUSTC" "${flags[@]}" --target aarch64-linux-android --crate-type cdylib -C linker="$NDK_BIN/aarch64-linux-android29-clang" -C link-arg=-Wl,-z,max-page-size=16384 "$ROOT/$v/arm.rs" -o "$ROOT/$v/libauthority.so"
 { echo "Variant $v";stat -c '%s bytes' "$ROOT/$v/libauthority.so";"$NDK_BIN/llvm-readelf" -h -l -Ws "$ROOT/$v/libauthority.so"|grep -E 'Machine:|LOAD|f256_(motion|body)_probe';"$NDK_BIN/llvm-nm" --size-sort --demangle "$ROOT/$v/libauthority.so"|grep -E '(horizon|owner_id|first_key|Window>::get)'||true;sha256sum "$ROOT/$v/libauthority.so"|cut -d' ' -f1; } >"$ROOT/arm-$v.txt"
done
taskset -c "$c" "$RUSTC" "${flags[@]}" -Coverflow-checks=yes --cfg service_fault --test "$ROOT/F/finite_main.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$ROOT/F/inherited"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true taskset -c "$c" "$ROOT/F/inherited" --test-threads=1 --nocapture >"$ROOT/inherited-F.txt" 2>&1
python3 run_bench.py "$ROOT" "$a" >"$ROOT/host-cpu$a.csv"
python3 run_bench.py "$ROOT" "$b" >"$ROOT/host-cpu$b.csv"
python3 summarize.py "$ROOT/host-cpu$a.csv" "$ROOT/host-cpu$b.csv" >"$ROOT/summary.csv"
if [[ $a == 5 && $b == 7 ]];then
 python3 verify_profile.py "$ROOT" >"$ROOT/profile-check.txt"
 python3 verify_results.py "$ROOT" >"$ROOT/count-alloc-profile-check.txt"
fi
