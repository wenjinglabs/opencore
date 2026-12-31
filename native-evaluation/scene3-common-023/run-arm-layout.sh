#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${RUSTC:?verified Rust}" "${NDK_LLVM:?verified NDK}"
if [[ $# != 2 ]];then echo 'usage: run-arm-layout.sh EXACT_STAGE OUT' >&2;exit 2;fi
stage="$(realpath "$1")";mkdir -p "$2";out="$(realpath "$2")"
python3 "$h/prepare.py" "$stage" "$out/scene"
for v in readonly shared;do
 g="$out/scene/$v";cp "$h/inline-layout.rs" "$g/inline-layout.rs"
 args=();if [[ "$v" = shared ]];then args+=(--cfg common_editor);fi
 "$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Awarnings --target aarch64-linux-android --crate-type lib --crate-name inline_layout --emit=obj "${args[@]}" "$g/inline-layout.rs" -o "$out/$v.o"
 "$NDK_LLVM/llvm-nm" --print-size "$out/$v.o" >"$out/$v.nm"
done
python3 - "$out" <<'PY'
import sys,re
from pathlib import Path
p=Path(sys.argv[1]);rows=[]
for v in ['readonly','shared']:
 lines=(p/(v+'.nm')).read_text().splitlines();d={}
 for line in lines:
  x=line.split()
  if x and x[-1] in ['oc_session_inline','oc_window_inline']:d[x[-1]]=int(x[1],16)
 assert len(d)==2;rows.append(d)
 print(v,d)
print('PASS compile-time aarch64-linux-android object symbol sizes: delta', {k:rows[1][k]-rows[0][k] for k in rows[0]})
PY
