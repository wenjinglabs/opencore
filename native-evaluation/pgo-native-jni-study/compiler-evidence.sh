#!/usr/bin/env bash
# Separate inspection only: actual same F256 input and same codegen flags,
# emit LLVM IR for A/B to prove measured profile metadata is consumed.
set -euo pipefail
h=$(cd "$(dirname "$0")"&&pwd);: "${RUSTC:?verified Rust1.97}"
[[ $# == 2 ]]||{ echo 'usage: compiler-evidence.sh STABLE_PREP OUT' >&2;exit 2;}
root=$(realpath "$1");out=$(realpath -m "$2");[[ ! -e "$out" ]];mkdir -m700 "$out"
(cd "$root";sha256sum -c generated.sha256 >/dev/null)
flags=(--edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings --cfg scene_edit_jni_test --cfg service_fault --crate-name finite_scene3d --crate-type staticlib --emit=llvm-ir)
for arm in A B;do
 pg=();if [[ "$arm" == B ]];then pg=("-Cprofile-use=$root/merged.profdata" -Cllvm-args=-pgo-warn-missing-function);fi
 "$RUSTC" "${flags[@]}" "${pg[@]}" "$root/generated/f256/generated/lib.rs" -o "$out/$arm.ll" 2>"$out/$arm.stderr"
done
python3 "$h/inspect-ir.py" "$out" "$out/summary.json"
