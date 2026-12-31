#!/usr/bin/env python3
"""Generate the exact approved common source and isolated optional-editor layout candidate."""
from pathlib import Path
import hashlib, shutil, subprocess, sys
h=Path(__file__).resolve().parent; prior=h.parent/'scene3-common-023'
stage=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve()
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
assert digest(prior/'results/SHA256SUMS')=='2dd8684aa934cf7ff947be57007e423b4af39cb392793945abeef1f473e15ea9'
subprocess.run(['sha256sum','-c','results/SHA256SUMS'],cwd=prior,check=True,stdout=subprocess.DEVNULL)
subprocess.run([sys.executable,str(prior/'prepare.py'),str(stage),str(out)],check=True)
a=out/'shared';b=out/'compact';shutil.copytree(a,b)
for f in b.rglob('*.rs'):
 s=f.read_bytes();z=s.replace(('#[path="'+str(a)+'/').encode(),('#[path="'+str(b)+'/').encode())
 if z!=s:f.write_bytes(z)
def replace(p,x,y,n=1):
 s=p.read_text();assert s.count(x)==n,(p,x,s.count(x),n);p.write_text(s.replace(x,y))
p=b/'session_scene.rs';replace(p,'editor:Option<EditState>','editor:Option<EditBox>',2)
p=b/'editor.rs'
assert digest(p)=='17e1e739947de6782338afac84295e2d4e25c82d1f3cb5098c36169960cca0a7'
replace(p,'impl Policy{',(h/'editor-holder.rs').read_text().rstrip()+'\nimpl Policy{')
replace(p,'let ed=self.editor.as_mut().ok_or(EditError::ReadOnly)?;','let ed=self.editor.as_deref_mut().ok_or(EditError::ReadOnly)?;')
replace(p,'Self::new_with_delta(owner,local,Some(EditState{delta,saved_revision,last:None,#[cfg(test)]refuse_owner:false,#[cfg(test)]fail_ack_after:None}))','Self::new_with_delta(owner,local,Some(EditBox::try_new(EditState{delta,saved_revision,last:None,#[cfg(test)]refuse_owner:false,#[cfg(test)]fail_ack_after:None})?))')
leaves=[];diff=[]
for f in a.rglob('*'):
 if not f.is_file():continue
 rel=f.relative_to(a);g=b/rel;assert g.is_file()
 if f.read_bytes().replace(('#[path="'+str(a)+'/').encode(),('#[path="'+str(b)+'/').encode())!=g.read_bytes():diff.append(str(rel))
 else:leaves.append(str(rel))
assert sorted(diff)==['editor.rs','session_scene.rs'],diff
assert sorted(str(x.relative_to(a))for x in a.rglob('*')if x.is_file())==sorted(str(x.relative_to(b))for x in b.rglob('*')if x.is_file())
print(f'PASS exact common source + compact two-leaf patch ({len(leaves)} unchanged leaves after scratch path rebase)')
