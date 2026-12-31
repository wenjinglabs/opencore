#!/usr/bin/env bash
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)";: "${RUSTC:?}"
root="$(realpath "$1")";mkdir -p "$2";out="$(realpath "$2")"
python3 "$h/prepare.py" "$root" "$out/gen"
g="$out/gen/readonly-B";cp "$h/directed.rs" "$g/directed.rs"
python3 - "$g/presenter.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
for a,b in [('   let bytes=if let Some(row)=old{','   let bytes=if let Some(row)=old{crate::proof_metrics::reuse();'),('    let st=mesh3::build(o,&self.palette,&sig,&mut scratch,self.budget.vertex_limit,Path::Indexed)','    crate::proof_metrics::build();let st=mesh3::build(o,&self.palette,&sig,&mut scratch,self.budget.vertex_limit,Path::Indexed)')]:
 assert s.count(a)==1;s=s.replace(a,b)
p.write_text(s)
PY
cat "$h/verify-proof.rs" >>"$g/presenter.rs"
"$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --crate-name selective_proof_directed "$g/directed.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/test"
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$out/test"
