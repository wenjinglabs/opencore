#!/usr/bin/env python3
"""Source-only candidate common 3D crate for exact .23 native closure."""
from pathlib import Path
import hashlib,shutil,subprocess,sys
h=Path(__file__).resolve().parent;root=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve()
def check(p,d):
 if hashlib.sha256(p.read_bytes()).hexdigest()!=d:raise SystemExit(f'source pin mismatch {p}')
manifest=h/'results/prior-native-source.sha256'
check(manifest,'4e1f900db7da9288d8c85f6126b6aae4989a0b907776a5032751fa38de539ddd')
rows=manifest.read_text().splitlines();assert len(rows)==272
for line in rows:
 d,f=line.split(maxsplit=1);check(root/f,d)
out.mkdir(parents=True,exist_ok=False);ne=root/'native-evaluation'
ro=out/'readonly';ed=out/'edit3';shared=out/'shared'
subprocess.run([sys.executable,str(ne/'original-scene-present-jni-3d/prepare.py'),str(ro)],check=True)
subprocess.run([sys.executable,str(ne/'multi-y-editable-jni/prepare.py'),str(ed)],check=True)
def normal(p,g):
 b=p.read_bytes()
 for pref in (g,out/'approved-present-source'):
  b=b.replace(('#[path="'+str(pref)+'/').encode(),b'#[path="@GEN@/')
 return b
# All *common* top-level/nested leaves match except these exact reviewed
# differences: two existing bridge/ABI routes; editable controller ray-only
# extraction, original generator/overlay, optional editor in WindowSession,
# appended private edit surface proof, old service includes; tests/lib roots.
different={'bridge.rs','controller.rs','default-present.rs','lib.rs','original.rs','service.rs','session_scene.rs','verify.rs'}
same=[];diff=[]
for p in ro.rglob('*.rs'):
 rel=p.relative_to(ro);q=ed/rel
 if not q.is_file():continue
 if normal(p,ro)==normal(q,ed):same.append(str(rel))
 else:
  if str(rel) not in different:raise SystemExit(f'unexpected common source difference {rel}')
  diff.append(str(rel))
assert set(diff)==different,(diff,different)
# Explicit exact reviewed D224 generated leaves already pinned by underlying
# generator; these are the particular allowed read-only additive changes.
check(ed/'controller.rs','c57564e82e56422dbfc7c8b3e2ba2a0928b14e72889b49831302a79e1006613d')
check(ed/'original.rs','5aa9038b12923d25c268cc1a807bce4ee6bbc3727b5efd98b3f71c6c72ad6fd3')
check(ed/'editor.rs','17e1e739947de6782338afac84295e2d4e25c82d1f3cb5098c36169960cca0a7')
check(ed/'editable_scene.rs','adc9ad2345298c4d7fe3eb2472274a7e0fb0bd048981b38c7d1b70cf5e2b8dbb')
assert (ed/'default-present.rs').read_bytes()==(ro/'default-present.rs').read_bytes()+b'\n'+(ne/'multi-y-editable-jni/native/edit-surface.rs').read_bytes()
assert 'Self::new_with_delta(owner,local,None)' in (ed/'session_scene.rs').read_text()
assert 'let session=WindowSession::new(o,feet)?' in (ed/'original.rs').read_text()
print(f'PASS exact {len(same)} common generated Rust leaves, only {len(diff)} known reviewed differences: {",".join(sorted(diff))}')
# Use one editable superset with no editor allocated for read-only new().
# Preserve exact previous RO3D bridge/C symbol contract; own module names
# and independent lifecycle state as before (no added UI mode).
shutil.copytree(ed,shared)
for f in shared.rglob('*.rs'):
 b=f.read_bytes();c=b.replace(('#[path="'+str(ed)+'/').encode(),('#[path="'+str(shared)+'/').encode())
 if c!=b:f.write_bytes(c)
shutil.copyfile(ro/'bridge.rs',shared/'readonly_bridge.rs')
for f in ('default_bridge.rs','service.rs','service-transfer.rs','service-present.rs'):shutil.copyfile(ro/f,shared/f)
p=shared/'lib.rs';s=p.read_text();assert s.count('#[cfg(scene_edit_jni_test)]mod host_oracle;')==1
p.write_text(s.replace('#[cfg(scene_edit_jni_test)]mod host_oracle;', '#[cfg(any(scene_edit_jni_test,service_fault))]mod host_oracle;')+'\nmod readonly_bridge;mod service;\n')
# Scope: only two old 3D routes, never include finite F256 or newer experiments.
assert 'finite' not in (shared/'lib.rs').read_text()
