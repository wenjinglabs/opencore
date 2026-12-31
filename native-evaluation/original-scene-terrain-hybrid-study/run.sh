#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
: "${RUSTC:?verified rustc}"
: "${NDK_BIN:?Android NDK r27c clang/LLVM bin}"
if [[ $# != 1 ]]; then echo "usage: CPU1=5 CPU2=7 VERIFY_CPU=1 RUSTC=... NDK_BIN=... run.sh new-scratch-dir" >&2; exit 2; fi
ROOT=$(realpath -m "$1");mkdir "$ROOT"
a=${CPU1:-5};b=${CPU2:-7};c=${VERIFY_CPU:-1}
python3 prepare.py "$ROOT/normal"
python3 prepare.py "$ROOT/verify" --wire-oracle
flags=(--edition=2024 -Awarnings -Copt-level=3 -Ccodegen-units=1)
taskset -c "$c" "$RUSTC" "${flags[@]}" --cfg terrain_wire_oracle "$ROOT/verify/hybrid_verify.rs" -o "$ROOT/verify/bin"
taskset -c "$c" "$ROOT/verify/bin" > "$ROOT/verify.txt"
taskset -c "$c" "$RUSTC" "${flags[@]}" --cfg terrain_wire_oracle "$ROOT/verify/hybrid_ui_verify.rs" -o "$ROOT/verify/ui-verify"
taskset -c "$c" "$ROOT/verify/ui-verify" > "$ROOT/ui-verify.txt"
taskset -c "$c" "$RUSTC" "${flags[@]}" "$ROOT/normal/hybrid_bench.rs" -o "$ROOT/normal/bench"
taskset -c "$a" "$ROOT/normal/bench" > "$ROOT/host-cpu$a.csv"
taskset -c "$b" "$ROOT/normal/bench" > "$ROOT/host-cpu$b.csv"
python3 summarize.py "$ROOT/host-cpu$a.csv" "$ROOT/host-cpu$b.csv" > "$ROOT/summary.csv"
taskset -c "$c" "$RUSTC" "${flags[@]}" "$ROOT/normal/hybrid_ui_open.rs" -o "$ROOT/normal/ui-open"
taskset -c "$a" "$ROOT/normal/ui-open" > "$ROOT/ui-open-cpu$a.csv"
taskset -c "$b" "$ROOT/normal/ui-open" > "$ROOT/ui-open-cpu$b.csv"
python3 summarize.py "$ROOT/ui-open-cpu$a.csv" "$ROOT/ui-open-cpu$b.csv" > "$ROOT/ui-open-summary.csv"
taskset -c "$c" "$RUSTC" "${flags[@]}" --target aarch64-linux-android --crate-type cdylib -C linker="$NDK_BIN/aarch64-linux-android29-clang" -C link-arg=-Wl,-z,max-page-size=16384 "$ROOT/normal/hybrid_arm.rs" -o "$ROOT/libterrain_study.so"
{ "$NDK_BIN/llvm-readelf" -h -l -Ws "$ROOT/libterrain_study.so" | grep -E 'Machine:|LOAD|terrain_(fill|session)_[abd]'
  "$NDK_BIN/llvm-nm" --size-sort --demangle "$ROOT/libterrain_study.so" | grep 'Terrain.*cells'
  for sym in $("$NDK_BIN/llvm-nm" --size-sort "$ROOT/libterrain_study.so" | awk '/Terrain5cells/{print $3}'); do
    echo "$sym"; "$NDK_BIN/llvm-objdump" -d --disassemble-symbols="$sym" "$ROOT/libterrain_study.so" | grep -E 'sp, #-|sub[[:space:]]+sp|add[[:space:]]+sp'
  done
  sha256sum "$ROOT/libterrain_study.so" | cut -d' ' -f1
} > "$ROOT/arm.txt"
cat "$ROOT/verify.txt"; wc -l "$ROOT/host-cpu$a.csv" "$ROOT/host-cpu$b.csv" "$ROOT/summary.csv"
python3 prepare.py "$ROOT/profile" --profile
taskset -c "$c" "$RUSTC" "${flags[@]}" "$ROOT/profile/hybrid_profile.rs" -o "$ROOT/profile/bench"
taskset -c "$a" "$ROOT/profile/bench" > "$ROOT/profile-cpu$a.csv"
taskset -c "$b" "$ROOT/profile/bench" > "$ROOT/profile-cpu$b.csv"
python3 summarize_profile.py "$ROOT/profile-cpu$a.csv" "$ROOT/profile-cpu$b.csv" > "$ROOT/profile-summary.csv"
