#!/usr/bin/env python3
"""Isolated common-module ARM/host link proof; no production integration."""
from pathlib import Path
import hashlib,sys,subprocess,shutil
h=Path(__file__).resolve().parent;prev=h.parent/'multi-y-editable-jni';out=Path(sys.argv[1]).resolve()
out.mkdir(parents=True,exist_ok=False)
new=out/'finite';oldroot=out/'d224';oldroot.mkdir();old=oldroot/'generated'
subprocess.run([sys.executable,str(h/'prepare.py'),str(new)],check=True)
subprocess.run([sys.executable,str(prev/'prepare.py'),str(old)],check=True)
# Ensure EXACT same shared engine modules and reviewed renderer in both
# candidates. Do not merge two different implementations by guesswork.
common=['owner.rs','budget.rs','adapter.rs','session_scene.rs','controller.rs','world.rs','flat_render.rs','original.rs','editor.rs','editable_scene.rs','delta.rs','prepared.rs','generator.rs','generator_hash.rs','mesh3.rs','materials.rs','packed_gl.rs','presenter.rs','transfer.rs','default-present.rs','digest.rs','host_oracle.rs']
def normalized(path,root):
 # Only generated absolute #[path] prefixes differ by scratch location.
 # Each referenced leaf is verified separately; no algorithm differences.
 return path.read_bytes().replace(('#[path="'+str(root)+'/').encode(),b'#[path="@GENERATED@/')
for f in common:
 assert normalized(new/f,new)==normalized(old/f,old),f
# All nested reference/cold/registry sources common must match as well.
common_nested=[]
for a in new.rglob('*.rs'):
 rel=a.relative_to(new)
 if len(rel.parts)>1 and (old/rel).is_file():
  assert normalized(a,new)==normalized(old/rel,old),str(rel);common_nested.append(rel)
print(f'PASS {len(common)} explicit engine/controller/renderer modules + {len(common_nested)} nested Rust sources exact after scratch #[path] rebasing only')
# New finite source contains exact shared original modules plus NWP2
# extensions. Old D224 bridge copied unchanged; rename only Rust module
# alias in its ABI to separate static state, not any exported JNI/C names.
shared=out/'shared';shutil.copytree(new,shared)
for file in shared.rglob('*.rs'):
 before=file.read_bytes();after=before.replace(('#[path="'+str(new)+'/').encode(),('#[path="'+str(shared)+'/').encode())
 if after!=before:file.write_bytes(after)
for f in ('durable.rs','filesdir.rs','store.rs'):shutil.copyfile(old/f,shared/f)
shutil.copyfile(old/'bridge.rs',shared/'d224_bridge.rs')
s=(old/'abi.rs').read_text();assert s.count('bridge as b')==1
(shared/'d224_abi.rs').write_text(s.replace('bridge as b','d224_bridge as b'))
p=shared/'lib.rs';p.write_text(p.read_text()+'\nmod durable;mod filesdir;mod store;mod d224_bridge;mod d224_abi;\n')
# Best-effort link proof only. This leaves prior per-route static state
# and isolated prototype scopes, NOT a production mode coordinator.
