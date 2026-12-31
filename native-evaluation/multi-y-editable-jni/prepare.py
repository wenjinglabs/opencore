#!/usr/bin/env python3
"""Exact frozen SWD2 CPU/store + reviewed default-surface Presenter only."""
from pathlib import Path,PurePosixPath
import hashlib,sys,subprocess,shutil
h=Path(__file__).resolve().parent;base=h.parent/'multi-y-durable-edit';present=h.parent/'original-scene-egl-present'
manifest=base/'results/SHA256SUMS'
assert hashlib.sha256(manifest.read_bytes()).hexdigest()=='0c424ea26303385d8ade898a74c3746dfb7b576e706ce75e83e0a35fa9b0db21'
for line in manifest.read_text().splitlines():
 digest,f=line.split('  ',1);rel=PurePosixPath(f)
 assert not rel.is_absolute() and '..' not in rel.parts
 assert hashlib.sha256((base/f).read_bytes()).hexdigest()==digest,f
pins={'prepare.py':'03ac17cc00d4923e0e673996d6dc90c2501d7d27706f6b71329a37c8addbf560','default-present.rs':'0fcc797a82cdf1b52aa9947ef2b9658210680e95761dce6b8a69f84ce263826a','service-present.rs':'51c511b2ac33551ed58971d7b67b0c3292363abffbdd8313bd478605a185d2e7'}
for f,d in pins.items():assert hashlib.sha256((present/f).read_bytes()).hexdigest()==d,f
out=Path(sys.argv[1]).resolve();subprocess.run([sys.executable,str(base/'prepare.py'),str(out)],check=True)
# Keep the exact generated durable original/WindowSession/controller. Reuse
# only the independently reviewed generated Presenter transfer extension.
render=out.parent/'approved-present-source'
subprocess.run([sys.executable,str(present/'prepare.py'),str(render)],check=True)
for f in ('presenter.rs','packed_gl.rs','transfer.rs','default-present.rs'):shutil.copyfile(render/f,out/f)
with (out/'default-present.rs').open('a') as f:f.write('\n'+(h/'native/edit-surface.rs').read_text())
# Host-only test fault checkpoints. No normal ABI or logic change.
for f in ('store.rs','durable.rs'):
 p=out/f;s=p.read_text()
 # Only store fault injection and its actual checkpoints require test cfg.
 if f=='store.rs':
  for a,b,count in [('#[cfg(test)]fault:','#[cfg(any(test,scene_edit_jni_test))]fault:',2),('#[cfg(test)]pub(crate) fn inject','#[cfg(any(test,scene_edit_jni_test))]pub(crate) fn inject',1),('#[cfg(test)]if let Some((phase,exit))','#[cfg(any(test,scene_edit_jni_test))]if let Some((phase,exit))',1)]:
   assert s.count(a)==count,a
   s=s.replace(a,b)
 else:
  a='#[cfg(test)]pub fn inject_store';assert s.count(a)==1;s=s.replace(a,'#[cfg(any(test,scene_edit_jni_test))]pub fn inject_store')
 p.write_text(s)
for f in ('lib.rs','bridge.rs','abi.rs'):shutil.copyfile(h/'native'/f,out/f)
