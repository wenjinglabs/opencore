#!/usr/bin/env bash
# Exact byte stream of every replay oracle scalar, not merely digest parity.
# Test-only file buffers, not performance measurements/production memory.
set -euo pipefail
h="$(cd "$(dirname "$0")"&&pwd)"
: "${RUSTC:?verified Rust}"
if [[ $# != 2 ]];then echo 'usage: run-ro-exact.sh EXACT_STAGE OUT' >&2;exit 2;fi
stage="$(realpath "$1")";mkdir -p "$2";out="$(realpath "$2")"
python3 "$h/prepare.py" "$stage" "$out/scene"
for v in shared compact;do
 g="$out/scene/$v"
 python3 - "$h/../scene3-common-023/readonly-probe.rs" "$g/readonly-exact.rs" <<'PY'
from pathlib import Path
import sys
a,b=map(Path,sys.argv[1:]);s=a.read_text()
x='fn mix(h:&mut u64,v:u64){*h=(*h^v).wrapping_mul(0x100000001b3)}'
y='''use std::{cell::RefCell,fs::File,io::{BufWriter,Write}};
thread_local!{static TRACE:RefCell<Option<BufWriter<File>>>=const{RefCell::new(None)}}
fn mix(h:&mut u64,v:u64){
 TRACE.with(|f|f.borrow_mut().as_mut().unwrap().write_all(&v.to_le_bytes()).unwrap());
 *h=(*h^v).wrapping_mul(0x100000001b3)
}'''
assert s.count(x)==1;s=s.replace(x,y)
x=' let arg:Vec<_>=std::env::args().collect();'
y=''' let arg:Vec<_>=std::env::args().collect();
 assert_eq!(arg.len(),3);assert_eq!(arg[1],"oracle");
 TRACE.with(|f|*f.borrow_mut()=Some(BufWriter::new(File::create(&arg[2]).unwrap())));'''
assert s.count(x)==1;s=s.replace(x,y)
x=' let m=s.owner_memory();let b=s.budget();'
y=' TRACE.with(|f|f.borrow_mut().take().unwrap().flush().unwrap());\n'+x
assert s.count(x)==1;s=s.replace(x,y)
b.write_text(s)
PY
 args=(--cfg common_editor)
 "$RUSTC" --edition=2024 -O -Ccodegen-units=1 -Coverflow-checks=yes -Awarnings --crate-name readonly_exact "${args[@]}" "$g/readonly-exact.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/$v"
 "$out/$v" oracle "$out/$v.trace" >"$out/$v.meta"
done
cmp "$out/shared.trace" "$out/compact.trace"
python3 - "$out" <<'PY'
from pathlib import Path
import sys,hashlib
p=Path(sys.argv[1]);a=p/'shared.trace';b=p/'compact.trace';assert a.stat().st_size==b.stat().st_size and a.stat().st_size%8==0
def h(path):
 z=hashlib.sha256()
 with path.open('rb')as f:
  for block in iter(lambda:f.read(65536),b''):z.update(block)
 return z.hexdigest()
assert h(a)==h(b)=='4c7622f67abbde57a638893dc510dbc1d0b47a600ead589de4789494f672488c'
print(f'PASS direct exact original read-only replay {a.stat().st_size//8} u64 scalar values / {a.stat().st_size} bytes equal, SHA256={h(a)}, 100000 controls +32 complete signed far windows. Separate untimed host correctness only.')
PY
