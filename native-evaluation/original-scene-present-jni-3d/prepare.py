#!/usr/bin/env python3
"""Exact frozen bridge + reviewed default-surface transaction, generated tree only."""
from pathlib import Path
import hashlib,subprocess,sys,shutil
h=Path(__file__).resolve().parent;old=h.parent/'original-scene-jni-3d';surface=h.parent/'original-scene-egl-present'
old_pins={
 'native/bridge.rs':'3b2a02ce7fb0a65c7e1c8626e8669dd8fa0c6b43baf8995abb97e058e986f014',
 'native/lib.rs':'d3c6dda8735b39ac89c4ced942eec20aabc512403606b3d798f3ce841196eef7',
 'native/jni.c':'8801eb9cff0c2b2bebf9536f7d1bf02a5964d79de22639681ded8d17ab17aa67',
 'native/host_oracle.rs':'363094bb133767fabb36bc4a6c4278ee6e948bc87b76bacd087ad123d8b84b72',
}
surface_pins={
 'prepare.py':'03ac17cc00d4923e0e673996d6dc90c2501d7d27706f6b71329a37c8addbf560',
 'default-present.rs':'0fcc797a82cdf1b52aa9947ef2b9658210680e95761dce6b8a69f84ce263826a',
 'service-present.rs':'51c511b2ac33551ed58971d7b67b0c3292363abffbdd8313bd478605a185d2e7',
}
for base,pins in [(old,old_pins),(surface,surface_pins)]:
 for f,d in pins.items():
  if hashlib.sha256((base/f).read_bytes()).hexdigest()!=d:raise SystemExit('source pin mismatch '+f)
out=Path(sys.argv[1]).resolve()
subprocess.run([sys.executable,str(surface/'prepare.py'),str(out)],check=True)
for f in ('lib.rs','host_oracle.rs'):shutil.copyfile(old/'native'/f,out/f)
def once(s,a,b):
 if s.count(a)!=1:raise SystemExit('pinned bridge context mismatch '+a)
 return s.replace(a,b)
s=(old/'native/bridge.rs').read_text()
s=once(s,'next_copy_target:i64,copy_ready:bool,','next_copy_target:i64,copy_ready:bool,default:Option<DefaultInfo>,next_default:i64,')
s=once(s,'copy_target:Option<CopyTarget>}','copy_target:Option<CopyTarget>,default:Option<DefaultSurface>}')
s=once(s,'next_copy_target:1,copy_ready:false});','next_copy_target:1,copy_ready:false,default:None,next_default:1});')
s=once(s,'a.copy=None;a.copy_ready=false;\n  match result{','a.copy=None;a.copy_ready=false;a.default=None;\n  match result{')
if s.count('copy_target:None}')!=2:raise SystemExit('pinned TLS init')
s=s.replace('copy_target:None}','copy_target:None,default:None}')
s=once(s,'a.copy=None;a.copy_ready=false;}\nfn release','a.copy=None;a.copy_ready=false;a.default=None;}\nfn release')
s=once(s,'if gl.uncertain{return Err(UNCERTAIN)}\n  a.copy_ready=false;\n  if let Some(t)=','if gl.uncertain{return Err(UNCERTAIN)}\n  if a.default.is_some()||gl.default.is_some(){return Err(BUSY)}\n  a.copy_ready=false;\n  if let Some(t)=')
s=once(s,'fn info(s:i64)->R<[i64;INFO_LEN]>{\n let mut state=lock()?;let a=active(&mut state,s)?;let cpu=&a.cpu;','fn info(s:i64)->R<[i64;INFO_LEN]>{\n let mut state=lock()?;let a=active(&mut state,s)?;info_active(s,a)\n}\nfn info_active(s:i64,a:&Active)->R<[i64;INFO_LEN]>{\n let cpu=&a.cpu;')
(out/'bridge.rs').write_text(s+'\ninclude!("default_bridge.rs");\n')
shutil.copyfile(h/'native/default_bridge.rs',out/'default_bridge.rs')
(out/'jni.c').write_bytes((old/'native/jni.c').read_bytes()+b'\n'+(h/'native/default_jni.c').read_bytes())
