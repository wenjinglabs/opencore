#!/usr/bin/env bash
set -euo pipefail
h=$(cd "$(dirname "$0")"&&pwd);: "${RUSTC:?verified rustc}"
[[ $# == 2 ]]||{ echo 'usage: build-bench.sh EXACT_CORE_EXTRACT/source OUT' >&2;exit 2;}
root=$(realpath "$1");out=$(realpath -m "$2");[[ ! -e "$out" ]];python3 -B "$h/prepare.py" "$root" "$out" candidate
p="$out/f256/generated"
python3 -B - "$p" "$h" <<'PY'
from pathlib import Path
import sys,hashlib
p,h=map(Path,sys.argv[1:]);orig=p/'original.rs';assert hashlib.sha256(orig.read_bytes()).hexdigest()=='5aa9038b12923d25c268cc1a807bce4ee6bbc3727b5efd98b3f71c6c72ad6fd3'
s=orig.read_text();a=s.index('pub(crate) fn terrain_material(');b=s.index('\n#[derive',a);(p/'terrain-pinned.rs').write_text(s[a:b]+'\n')
# Retain original exact Indexed body and identical entry guards in this
# standalone benchmark only; separate direct-offset no-same-skip control.
m=p/'mesh3.rs';s=m.read_text();a=s.index('pub fn build(o:');b=s.index('/// Derive a local anchor',a);body=s[a:b];assert body.count('Path::Indexed=>emit_interior(p,out,limit,c,ns),')==1
base=body.replace('pub fn build(o:','pub fn build_original(o:',1).replace('Path::Indexed=>emit_interior(p,out,limit,c,ns),','Path::Indexed=>emit(p,out,limit,|i|p.classify(c[i]),|i,x,y,z,f|raw_indexed(c,ns,i,x,y,z,f).map_or(MISSING,|raw|p.classify(raw))),',1)
direct=body.replace('pub fn build(o:','pub fn build_direct(o:',1).replace('Path::Indexed=>emit_interior(p,out,limit,c,ns),','Path::Indexed=>emit_interior_impl::<false>(p,out,limit,c,ns),',1)
m.write_text(s+'\n'+base+'\n'+direct);(p/'neighbor-bench.rs').write_bytes((h/'bench.rs').read_bytes())
PY
"$RUSTC" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings "$p/neighbor-bench.rs" -o "$out/bench"
"$out/bench" verify > "$out/verify.csv" 2> "$out/verify.txt";cat "$out/verify.txt"
