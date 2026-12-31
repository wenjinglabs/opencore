#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")" && pwd)"
: "${RUSTC:?verified rustc}" "${NDK_LLVM:?NDK}" "${JAVAC:?verified javac}" "${JNI_INCLUDE:?verified JNI header}"
out="$(realpath -m "${1:?scratch output}")"
kind="${2:?editable or finite}";arm="${3:?A or B}";mode="${4:?host or arm}"
case "$kind" in editable|finite) ;;*)exit 1;;esac
case "$arm" in A|B) ;;*)exit 1;;esac
case "$mode" in host|arm) ;;*)exit 1;;esac
# Exact prior frozen compiler/link/test commands, only generated source
# entrance changed to the isolated pinned candidate. Keep original h for C
# shim/Java source/exports; no previous generator/source edits.
src="$h/../multi-y-$kind-jni";mkdir -p "$out"
python3 - "$src/build-$mode.sh" "$out/run.sh" "$src" "$h" "$kind" "$arm" <<'PY'
from pathlib import Path
import sys,shlex
src,out,h,p,kind,arm=sys.argv[1:]
s=Path(src).read_text();a='h="$(cd "$(dirname "$0")"&&pwd)"';assert s.count(a)==1
s=s.replace(a,'h='+shlex.quote(str(Path(h).resolve())))
a='python3 "$h/prepare.py" "$g"';assert s.count(a)==1
s=s.replace(a,'python3 '+shlex.quote(str(Path(p)/'prepare.py'))+' "$g" '+kind+' '+arm)
Path(out).write_text(s)
PY
bash "$out/run.sh" "$out"
