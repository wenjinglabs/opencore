#!/usr/bin/env bash
# Actual isolated 3D diagnostic, foreign VBO bound before EVERY draw.
set -euo pipefail
h=$(cd "$(dirname "$0")"&&pwd);: "${RUSTC:?verified Rust compiler}"
[[ $# == 2 ]]||{ echo 'usage: run-disturb.sh EXACT_CORE_EXTRACT/source OUT' >&2;exit 2;}
root=$(realpath "$1");out=$(realpath -m "$2");[[ ! -e "$out" ]];mkdir -m700 "$out"
python3 -B - "$root" "$out" "$h" <<'PY'
from pathlib import Path
import sys,subprocess
root,out,h=map(Path,sys.argv[1:]);sys.path.insert(0,str(h));from prepare import closure,sha,patch,once,req
ne=closure(root);src=out/'baseline';subprocess.run([sys.executable,'-B',str(ne/'section-mesh-3d/prepare.py'),str(src)],check=True)
p=src/'verify-gles.rs';req(sha(p)=='97657e3884c1d5b7a0a4c51d3d95f2607afc3ffa1f4cbaa26dc5d140dc896959','frozen actual verifier pin')
s=p.read_text();s=once(s,'fn compare(fb:',r'''unsafe extern "C"{
 #[link_name="glGenBuffers"]fn foreign_gen(n:i32,b:*mut u32);
 #[link_name="glBindBuffer"]fn foreign_bind(target:u32,b:u32);
 #[link_name="glBufferData"]fn foreign_data(target:u32,size:isize,bytes:*const std::ffi::c_void,usage:u32);
 #[link_name="glGetBufferParameteriv"]fn foreign_size(target:u32,pname:u32,out:*mut i32);
 #[link_name="glDeleteBuffers"]fn foreign_delete(n:i32,b:*const u32);
}
fn disturbance_begin()->u32{unsafe{
 let mut b=0;foreign_gen(1,&mut b);assert_ne!(b,0);foreign_bind(0x8892,b);
 let sentinel=[99u32;4];foreign_data(0x8892,16,sentinel.as_ptr().cast(),0x88e4);assert_eq!(glGetError(),0);b
}}
fn disturbance_end(b:u32){unsafe{
 // The unrelated object must not have been redimensioned by the draw.
 foreign_bind(0x8892,b);let mut bytes=-1;foreign_size(0x8892,0x8764,&mut bytes);assert_eq!(bytes,16);
 foreign_delete(1,&b);assert_eq!(glGetError(),0);
}}
fn compare(fb:''')
a='fb.begin();work=d.draw(o,p,a,m,W,H,path).unwrap();pb=fb.snapshot();';req(s.count(a)==2,'exact two order sites');s=s.replace(a,'fb.begin();let b=disturbance_begin();work=d.draw(o,p,a,m,W,H,path).unwrap();disturbance_end(b);pb=fb.snapshot();');p.write_text(s)
# Generate equivalent second verifier in a fresh tree (all exact upstream files).
c=out/'candidate';subprocess.run([sys.executable,'-B',str(ne/'section-mesh-3d/prepare.py'),str(c)],check=True);(c/'verify-gles.rs').write_text(s);patch(c/'diagnostic.rs')
PY
for v in baseline candidate;do
 "$RUSTC" --edition=2024 -Awarnings -Copt-level=3 -Ccodegen-units=1 "$out/$v/verify-gles.rs" -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o "$out/$v/verify-gles"
 env EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 MESA_SHADER_CACHE_DISABLE=true "$out/$v/verify-gles" > "$out/$v/result.txt"
done
cmp "$out/baseline/result.txt" "$out/candidate/result.txt";cat "$out/candidate/result.txt"
echo 'PASS exact prior all-empty, overflow, foreign context, vertical and rebase checks plus valid unrelated VBO binding/size before every parity draw.'
