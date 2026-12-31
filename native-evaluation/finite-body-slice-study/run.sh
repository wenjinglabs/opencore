#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
: "${RUSTC:?verified rustc}"
: "${NDK_BIN:?verified Android NDK LLVM bin}"
[[ $# == 1 ]]||{ echo "RUSTC=... NDK_BIN=... CPU1=5 CPU2=7 VERIFY_CPU=3 run.sh fresh-scratch" >&2;exit 2;}
ROOT=$(realpath -m "$1");mkdir "$ROOT"
a=${CPU1:-5};b=${CPU2:-7};c=${VERIFY_CPU:-3}
flags=(--edition=2024 -Awarnings -Copt-level=3 -Ccodegen-units=1)
for v in A B C P;do python3 prepare.py "$ROOT/$v" "$v";done
taskset -c "$c" "$RUSTC" "${flags[@]}" "$ROOT/P/profile.rs" -o "$ROOT/P/profile"
taskset -c "$a" "$ROOT/P/profile" >"$ROOT/profile-cpu$a.csv";taskset -c "$b" "$ROOT/P/profile" >"$ROOT/profile-cpu$b.csv"
for v in A B C;do
 taskset -c "$c" "$RUSTC" "${flags[@]}" "$ROOT/$v/verify.rs" -o "$ROOT/$v/verify"
 taskset -c "$c" "$ROOT/$v/verify" >"$ROOT/$v/state.bin" 2>"$ROOT/verify-$v.txt"
 taskset -c "$c" "$RUSTC" "${flags[@]}" "$ROOT/$v/bench.rs" -o "$ROOT/$v/bench"
 taskset -c "$c" "$RUSTC" "${flags[@]}" "$ROOT/$v/alloc_probe.rs" -o "$ROOT/$v/alloc"
 taskset -c "$c" "$ROOT/$v/alloc" >"$ROOT/alloc-$v.csv"
 python3 prepare.py "$ROOT/${v}count" "$v" --counts
 taskset -c "$c" "$RUSTC" "${flags[@]}" "$ROOT/${v}count/counts.rs" -o "$ROOT/${v}count/counts"
 taskset -c "$c" "$ROOT/${v}count/counts" >"$ROOT/counts-$v.csv"
 taskset -c "$c" "$RUSTC" "${flags[@]}" --target aarch64-linux-android --crate-type cdylib -C linker="$NDK_BIN/aarch64-linux-android29-clang" -C link-arg=-Wl,-z,max-page-size=16384 "$ROOT/$v/arm.rs" -o "$ROOT/$v/libfbody.so"
 { echo "Variant $v";stat -c '%s bytes' "$ROOT/$v/libfbody.so";"$NDK_BIN/llvm-readelf" -h -l -Ws "$ROOT/$v/libfbody.so"|grep -E 'Machine:|LOAD|f256_(motion|body)_probe';"$NDK_BIN/llvm-nm" --size-sort --demangle "$ROOT/$v/libfbody.so"|grep -E '(collision_box|collides|contact_bisect|committed_section_for_body|step_shared)'||true;sha256sum "$ROOT/$v/libfbody.so"|cut -d' ' -f1; } >"$ROOT/arm-$v.txt"
done
cmp "$ROOT/A/state.bin" "$ROOT/B/state.bin";cmp "$ROOT/A/state.bin" "$ROOT/C/state.bin"
for v in B C;do
 taskset -c "$c" "$RUSTC" "${flags[@]}" "$ROOT/$v/independent.rs" -o "$ROOT/$v/independent"
 taskset -c "$c" "$ROOT/$v/independent" >"$ROOT/independent-$v.txt"
done
cmp "$ROOT/independent-B.txt" "$ROOT/independent-C.txt"
for f in original.rs generator.rs delta.rs prepared.rs pair.rs finite.rs;do
 cmp "$ROOT/A/$f" "$ROOT/B/$f";cmp "$ROOT/A/$f" "$ROOT/C/$f"
done
(cd "$ROOT/A" && sha256sum original.rs generator.rs delta.rs prepared.rs pair.rs finite.rs) >"$ROOT/shared-source.sha256"
taskset -c "$c" "$RUSTC" "${flags[@]}" -Coverflow-checks=yes --cfg service_fault --test "$ROOT/C/finite_main.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$ROOT/C/inherited"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true taskset -c "$c" "$ROOT/C/inherited" --test-threads=1 --nocapture >"$ROOT/inherited-C.txt" 2>&1

sha256sum "$ROOT/A/state.bin"|awk '{print $1}' >"$ROOT/state-sha256.txt"
stat -c %s "$ROOT/A/state.bin" >"$ROOT/state-bytes.txt"
python3 run_bench.py "$ROOT" "$a" >"$ROOT/host-cpu$a.csv"
python3 run_bench.py "$ROOT" "$b" >"$ROOT/host-cpu$b.csv"
python3 summarize.py "$ROOT/host-cpu$a.csv" "$ROOT/host-cpu$b.csv" >"$ROOT/summary.csv"
# For exact profile result checker default labels are CPU5/7.
if [[ $a == 5 && $b == 7 ]];then python3 verify_results.py "$ROOT" >"$ROOT/count-alloc-profile-check.txt";fi
