#!/usr/bin/env python3
"""Exact final Core native source -> isolated separate D224/F256 bind-hoist."""
import difflib,hashlib,subprocess,sys,stat
from pathlib import Path
H=Path(__file__).resolve().parent;P=H.parent/'voxel-opt/release-025-native-preparation/results'
SOURCE='5208ee2fb795f83f2ed3dda6697e5799af3219d0c06dded8a56a91f15ef5d61d'
MODES='bd7d9076727a467a904d47ea322be18206241ad522cb1cb5fc989b10ff287ac8'
DIAGNOSTIC='f14dcf819653a04ad170f40c93c065057c50c15f383fa3b0cda2086cb32b0bdb'
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def req(x,m):
 if not x:raise SystemExit(m)
def once(s,a,b):
 req(s.count(a)==1,'exact diagnostic anchor mismatch');return s.replace(a,b,1)
def patch(p):
 req(sha(p)==DIAGNOSTIC,'exact reviewed diagnostic pin');old=p.read_text();s=once(old,'        let mut work=Work::default();\n','''        let mut work=Work::default();
        // Single synchronous draw with exact checked creating context.
        // No other ARRAY_BUFFER bind or caller callback in the loop.
        // Re-establish binding on first nonempty upload EVERY draw;
        // no persisted/cross-frame state assumption.
        let mut array_bound_this_draw=false;
''')
 s=once(s,'            unsafe{glBindBuffer(ARRAY_BUFFER,self.vbo);glBufferData(ARRAY_BUFFER,isize::try_from(bytes).map_err(|_|"byte limit")?,self.scratch.as_ptr().cast(),STATIC_DRAW);}','''            unsafe{
                if !array_bound_this_draw{glBindBuffer(ARRAY_BUFFER,self.vbo);array_bound_this_draw=true;}
                glBufferData(ARRAY_BUFFER,isize::try_from(bytes).map_err(|_|"byte limit")?,self.scratch.as_ptr().cast(),STATIC_DRAW);
            }''')
 req(s.count('check_gl("upload")?;self.logical_vbo=bytes;')==1 and s.count('if work.draws==0&&self.logical_vbo>0{unsafe{glBindBuffer(ARRAY_BUFFER,self.vbo);glBufferData(ARRAY_BUFFER,0,ptr::null(),STATIC_DRAW);}check_gl("clear buffer")?;self.logical_vbo=0;}')==1,'exact fail/empty path')
 p.write_text(s);return ''.join(difflib.unified_diff(old.splitlines(True),s.splitlines(True),fromfile='diagnostic.rs baseline',tofile='diagnostic.rs bind-hoist'))
def closure(root):
 req(sha(P/'separate-source-331.sha256')==SOURCE and sha(P/'source-331.modes')==MODES,'exact selected source/mode manifests')
 src={n:d for d,n in (l.split(maxsplit=1)for l in (P/'separate-source-331.sha256').read_text().splitlines())};m={n:int(v,8)for v,n in (l.split(maxsplit=1)for l in (P/'source-331.modes').read_text().splitlines())};req(len(src)==331 and set(src)==set(m),'source count')
 got={}
 for p in (root/'native-evaluation').rglob('*'):
  req(not p.is_symlink(),'source symbolic path')
  if p.is_dir():continue
  n=p.relative_to(root).as_posix();req(n in src and sha(p)==src[n]and stat.S_IMODE(p.stat().st_mode)==m[n],'exact actual final Core source: '+n);got[n]=1
 req(set(got)==set(src),'exact complete actual source331');return root/'native-evaluation'
def main():
 req(len(sys.argv)==3,'usage: prepare.py FINAL_CORE_EXTRACT/source NEW_SCRATCH')
 root=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve();req(not out.is_relative_to(H.parents[1])and not out.exists(),'fresh external scratch only')
 ne=closure(root);out.mkdir(parents=True)
 for name,sub in [('d224','multi-y-editable-jni'),('f256','multi-y-finite-jni')]:
  p=out/name;p.mkdir();gen=p/'generated'
  subprocess.run([sys.executable,'-B',str(ne/sub/'prepare.py'),str(gen)],check=True)
  before={str(q.relative_to(gen)):sha(q)for q in gen.rglob('*')if q.is_file()}
  diff=patch(gen/'diagnostic.rs')
  after={str(q.relative_to(gen)):sha(q)for q in gen.rglob('*')if q.is_file()}
  req(before.keys()==after.keys() and {n for n in before if before[n]!=after[n]}=={'diagnostic.rs'},'only isolated diagnostic leaf changed')
  (p/'diagnostic.patch').write_text(diff)
  print(name,'only diagnostic.rs changed',sha(gen/'diagnostic.rs'),flush=True)
 req((out/'d224/diagnostic.patch').read_bytes()==(out/'f256/diagnostic.patch').read_bytes(),'same narrow renderer patch both modes')
 print('PASS exact chosen .25 archive source331; isolated separate route diagnostic only, no frozen edits')
if __name__=='__main__':main()
