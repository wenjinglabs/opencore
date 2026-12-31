#!/usr/bin/env python3
"""Exact prior original 3D owner/state; candidate only fixed builtin table."""
from pathlib import Path
import sys,hashlib,shutil,subprocess
h=Path(__file__).resolve().parent;r=h.parent
out=Path(sys.argv[1]).resolve();mode=sys.argv[2]if len(sys.argv)>2 else'core';arm=sys.argv[3]if len(sys.argv)>3 else'A'
assert mode in ('core','readonly','editable','finite')and arm in('A','B')
if out.exists():raise SystemExit("refuse preexisting tree")
def ck(p,d):
 if hashlib.sha256(p.read_bytes()).hexdigest()!=d:raise SystemExit("source pin mismatch "+str(p))
def manifest(p,d,overrides=None):
 ck(p/'results/SHA256SUMS',d)
 for row in (p/'results/SHA256SUMS').read_text().splitlines():
  x,f=row.split(maxsplit=1);ck(p/f,(overrides or {}).get(f,x))
base=r/'multi-y-finite-durable'
manifest(base,'2c837670b963b18b1a0bcd59073342013c884e80ea0c33426c2d9c05786756ac')
manifest(r/'multi-y-editable-jni','4ab248598e5852864254bb84f2e2cbaa7c6510f5a2951504bfbd437b88f6df75')
manifest(r/'multi-y-finite-jni','eee3fabb35cefb422f4e5244edc6ff2af5eb0a7fae4377762202cdd3f31e456f')
# ed5b684 committed host-only map fix after this archive's original manifest;
# native sources unchanged. Pin the exact current test helper rather than
# silently skipping a mismatch (not used by the standalone probe).
manifest(r/'original-scene-present-jni-3d','de42c2e3556406a77634e6eb8ce343dba3916ba2cd1747ea2697873740e63b04',
 {'./tests/host-map.py':'61db568c7d77bbc7281b896a2e921d53ac7570c48fef6c3ce4835b43729527ac'})
src={'core':base,'readonly':r/'original-scene-present-jni-3d','editable':r/'multi-y-editable-jni','finite':r/'multi-y-finite-jni'}[mode]
subprocess.run([sys.executable,str(src/'prepare.py'),str(out)],check=True)
if mode=='core':
 for row in (base/'results/generated.sha256').read_text().splitlines():
  x,f=row.split(maxsplit=1);ck(out/f,x)
# Actual owner codec points to exact immutable frozen source in the repository.
# Rebind that single source entrance identically in both arms to private
# byte-pinned copies, so ONLY registry.rs differs semantically.
pins={
 'state-registry-v2/registry.rs':'8e4e068abd7bed328ee4b905d9146575f86e2b1a71e7b20a10cdf0a50e7ec702',
 'state-registry-v2/sha256.rs':'c5d788e81fe55f3a2733151b18762f2e61c82df6ba41bb39a2249a6ec8ba3c80',
 'cold-section-codec/codec.rs':'7a23d91a2fb47a538515e7e9edeed8ed3c8403769f870ee8042d4efcb786030a',
 'cold-section-codec/crc.rs':'a8fc41c4abd0a070a0b1042935b07a4c41791e0210ee5be7c86d446e3315acf9',
 'mc-headless/rust-adapter/state_registry.rs':'2e4f54ebc462077f4fb30c033a10390e216afa65c015c5419c96eff225e4bdcc',
}
for f,d in pins.items():
 ck(r/f,d);p=out/f
 if p.exists():ck(p,d)
 else:p.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(r/f,p)
def once(s,a,b):
 if s.count(a)!=1:raise SystemExit("pinned exact context mismatch "+a)
 return s.replace(a,b)
for f in (out/'owner.rs',out/'mesh-pinned/owner.rs'):
 s=f.read_text();a='#[path="'+str(r/'cold-section-codec/codec.rs')+'"]';b='#[path="'+str(out/'cold-section-codec/codec.rs')+'"]'
 f.write_text(once(s,a,b))
ck(h/'builtin-table.rs','16c5ddde81d6b85a6e3fb41479db3f4655b9cd6bee19ff45a53592bd4218b915')
# Same generated table leaf in both arms, referenced only by B.
shutil.copyfile(h/'builtin-table.rs',out/'state-registry-v2/builtin-table.rs')
if arm=='B':
 p=out/'state-registry-v2/registry.rs';s=p.read_text()
 s=once(s,'pub struct Registry{builtins:Vec<String>,extensions:Vec<String>,fingerprint:[u8;32]}',
  'include!("builtin-table.rs");\npub struct Registry{extensions:Vec<String>,fingerprint:[u8;32]}')
 s=once(s,'        let builtins:Vec<_>=(0..BUILTIN_COUNT).map(|raw|decode_builtin(raw).unwrap().canonical()).collect();\n','')
 s=once(s,'builtins.len()as u32+extensions.len()as u32','u32::from(BUILTIN_COUNT)+extensions.len()as u32')
 s=once(s,'for (i,line)in builtins.iter().enumerate()','for (i,line)in BUILTIN_CANONICAL.iter().enumerate()')
 s=once(s,'Self{builtins,extensions,fingerprint:hash.finish()}','Self{extensions,fingerprint:hash.finish()}')
 s=once(s,'self.builtins.len()+self.extensions.len()','usize::from(BUILTIN_COUNT)+self.extensions.len()')
 s=once(s,'self.builtins.get(x as usize).map(String::as_str)','BUILTIN_CANONICAL.get(x as usize).copied()')
 p.write_text(s)
if mode=='core':
 for f in ('profile.rs','counter.rs','bench.rs','verify_registry.rs'):shutil.copyfile(h/f,out/f)
 s=(out/'finite_main.rs').read_text()+'''
extern crate self as streaming_world_delta_store;
mod store;mod durable;mod filesdir;mod counter;mod profile;
#[cfg(test)]mod store_tests;#[cfg(test)]mod verify;#[cfg(test)]mod verify_registry;
#[cfg(not(test))]mod bench;
fn main(){#[cfg(not(test))]{if std::env::args().len()==1{profile::run()}else{bench::run()}}}
'''
 (out/'profile_main.rs').write_text(s)
