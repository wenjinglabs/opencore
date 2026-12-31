#!/usr/bin/env bash
set -euo pipefail
h=$(cd "$(dirname "$0")"&&pwd);p="$h/../scene3-mesh-neighbor-study";: "${RUSTC:?verified compiler}"
[[ $# == 2 ]]||{ echo 'usage: build-bench.sh EXACT_CORE_EXTRACT/source OUT' >&2;exit 2;}
root=$(realpath "$1");out=$(realpath -m "$2");[[ ! -e "$out" ]];[[ "$(sha256sum "$p/SHA256SUMS"|cut -d' ' -f1)" == 01ac835cb53a1757214ed9d65d04bd6de4ee81d3ab0ae646d18bcd63f9770528 ]];(cd "$p";sha256sum -c SHA256SUMS >/dev/null)
# Exact already-reviewed C generation, no edit to C or A source leaves.
python3 -B "$p/prepare.py" "$root" "$out" candidate
p="$out/f256/generated"
python3 -B - "$p" "$h" <<'PY'
from pathlib import Path
import sys,hashlib
p,h=map(Path,sys.argv[1:]);o=p/'original.rs';assert hashlib.sha256(o.read_bytes()).hexdigest()=='5aa9038b12923d25c268cc1a807bce4ee6bbc3727b5efd98b3f71c6c72ad6fd3'
s=o.read_text();a=s.index('pub(crate) fn terrain_material(');b=s.index('\n#[derive',a);(p/'terrain-pinned.rs').write_text(s[a:b]+'\n')
m=p/'mesh3.rs';assert hashlib.sha256(m.read_bytes()).hexdigest()=='f17e69b89c586f14e70b285893927d5a47eb6890b156259af97c2258bf9c5ac3';s=m.read_text();a=s.index('pub fn build(o:');b=s.index('/// Derive a local anchor',a);body=s[a:b];needle='Path::Indexed=>emit_interior(p,out,limit,c,ns),';assert body.count(needle)==1
original='emit(p,out,limit,|i|p.classify(c[i]),|i,x,y,z,f|raw_indexed(c,ns,i,x,y,z,f).map_or(MISSING,|raw|p.classify(raw)))'
base=body.replace('pub fn build(o:','pub fn build_original(o:',1).replace(needle,'Path::Indexed=>'+original+',',1)
adapt=body.replace('pub fn build(o:','pub fn build_adaptive(o:',1).replace(needle,'Path::Indexed=>if select_interior(c,p){emit_interior(p,out,limit,c,ns)}else{'+original+'},',1)
m.write_text(s+'\n'+base+'\n'+adapt+'\n'+(h/'selector.rs').read_text());(p/'adaptive-bench.rs').write_bytes((h/'bench.rs').read_bytes())
PY
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --cfg neighbor_selector_test "$p/adaptive-bench.rs" -o "$out/bench"
"$out/bench" verify > "$out/verify.csv" 2> "$out/verify.txt";cat "$out/verify.txt"
