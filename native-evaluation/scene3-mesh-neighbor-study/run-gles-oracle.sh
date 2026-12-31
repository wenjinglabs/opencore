#!/usr/bin/env bash
# Independent eager-flat software GLES oracle of frozen full shape suite.
set -euo pipefail
h=$(cd "$(dirname "$0")"&&pwd);: "${RUSTC:?verified compiler}"
[[ $# == 2 ]]||{ echo 'usage: run-gles-oracle.sh EXACT_CORE_EXTRACT/source OUT' >&2;exit 2;}
root=$(realpath "$1");out=$(realpath -m "$2");[[ ! -e "$out" ]];mkdir -m700 "$out"
python3 -B - "$root" "$out" "$h" <<'PY'
from pathlib import Path
import sys,subprocess
root,out,h=map(Path,sys.argv[1:]);sys.path.insert(0,str(h));from prepare import closure,sha,candidate,req
ne=closure(root)
for v in ('baseline','candidate'):
 q=out/v;subprocess.run([sys.executable,'-B',str(ne/'section-mesh-3d/prepare.py'),str(q)],check=True)
 p=q/'mesh3.rs';req(sha(p)=='40d08903e8ead5de76575d27eba736a65ef836f4ac603c0dbef156a9167f0c28','exact frozen unextended mesh3');req(sha(q/'verify-gles.rs')=='97657e3884c1d5b7a0a4c51d3d95f2607afc3ffa1f4cbaa26dc5d140dc896959','exact independent verifier')
 if v=='candidate':p.write_text(candidate(p.read_text()))
PY
for v in baseline candidate;do
 "$RUSTC" --edition=2024 -Awarnings -Copt-level=3 -Ccodegen-units=1 -Coverflow-checks=yes "$out/$v/verify-gles.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/$v/verify-gles"
 env EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$out/$v/verify-gles" > "$out/$v/result.txt"
done
cmp "$out/baseline/result.txt" "$out/candidate/result.txt";cat "$out/candidate/result.txt"
