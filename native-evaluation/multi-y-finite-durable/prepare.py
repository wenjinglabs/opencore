#!/usr/bin/env python3
"""Frozen finite core + reviewed SWD2 store mechanically adapted for NWP2."""
from pathlib import Path
import hashlib,sys,subprocess,shutil,re
h=Path(__file__).resolve().parent;core=h.parent/'multi-y-finite-pack'
def check(p,d):
    if hashlib.sha256(p.read_bytes()).hexdigest()!=d:raise SystemExit(f'source pin mismatch {p}')
check(core/'results/SHA256SUMS','e55919cf6ba5cffdbc5bf221b4282d0dea6f9376969d46250969a7f3e5400a82')
for line in (core/'results/SHA256SUMS').read_text().splitlines():
    digest,f=line.split(maxsplit=1);check(core/f,digest)
out=Path(sys.argv[1]).resolve()
subprocess.run([sys.executable,str(core/'prepare.py'),str(out)],check=True)
for line in (core/'results/generated.sha256').read_text().splitlines():
    digest,f=line.split(maxsplit=1);check(out/f,digest)
check(out/'store.rs','83df36a13d276d462f7f219e24e8918aedfb7b913d5cc15fec3aa6a4e23e1091')
check(out/'filesdir.rs','eae181a02adb00cc898c30f842762e02d42b51997075e4943f490dd13acf5110')
def once(s,a,b):
    if s.count(a)!=1:raise SystemExit('pinned source context mismatch '+a)
    return s.replace(a,b)
# Adapt the complete already reviewed no-clobber, exact-CAS, sync,
# exact-readback, lock/mode/shape/metadata and resync algorithm to
# one distinct immutable *pair* codec. Drop generic file deletion and
# promotion APIs completely (no staging cleanup/recovery in this scope).
s=(out/'store.rs').read_text()
a=s.index('    /// Only explicit caller-selected exact valid candidate')
b=s.index('// SPDX-License-Identifier: Apache-2.0\n// Explicit recovery',a)
s=s[:a]+'}\n\n'+s[b:]
s=once(s,'    fn unlinkat(dirfd:c_int,name:*const c_char,flags:c_int)->c_int;\n','')
a=s.index('fn unlink(');b=s.index('/// One-world store',a);s=s[:a]+s[b:]
s=once(s,'use crate::delta::{self,Identity,Limits,Key,Delta,MAX_ENTRIES};','use crate::{pair::{self,Policy},manifest::Pack,owner::Registry,delta::{self,Identity,Limits},generator,crafting};')
s=once(s,'c"streaming-world-delta-v2-3d"','c"native-inventory-world-pair-v2-3d"')
assert s.count('world.swd2')==4;s=s.replace('world.swd2','world.nwp2')
s=once(s,'pub const MIN_BYTES:usize=104+4;\npub const MAX_BYTES:usize=104+16*MAX_ENTRIES+4;','pub const MIN_BYTES:usize=pair::MIN_BYTES;\npub const MAX_BYTES:usize=pair::MAX_BYTES;')
a=s.index('#[derive(Clone,Copy,PartialEq,Eq)]\npub struct Info');b=s.index('#[derive(PartialEq,Eq)]\npub struct Loaded',a);s=s[:a]+'pub type Info=pair::Info;\n'+s[b:]
s=once(s,'Codec(delta::Error)','Codec(pair::Error)')
s=once(s,'InvalidBytes(delta::Error)','InvalidBytes(pair::Error)')
s=once(s,'Entry::Invalid{issue:Invalid::Codec(delta::Error::Identity|delta::Error::Base|delta::Error::Budget),..}=>Status::Incompatible,',
'''Entry::Invalid{issue:Invalid::Codec(pair::Error::Identity|pair::Error::RegistryMismatch|pair::Error::PackMismatch|pair::Error::Policy|pair::Error::Delta(delta::Error::Identity|delta::Error::Base|delta::Error::Budget)|pair::Error::Inventory(crafting::Error::PackMismatch)),..}=>Status::Incompatible,
            Entry::Invalid{issue:Invalid::Codec(pair::Error::Allocation|pair::Error::Delta(delta::Error::Allocation)),..}=>Status::Unavailable,''')
s=once(s,'m.mode()&0o077!=0{return Err(Error::Directory)}','m.mode()&0o7777!=0o700{return Err(Error::Directory)}')
s=once(s,'m.mode()&0o077!=0{return Err(Invalid::Ownership)}','m.mode()&0o7777!=0o600{return Err(Invalid::Ownership)}')
a=s.index('/// One-world store');b=s.index('        private_dir(&parent)?;',a)
s=s[:a]+'''/// Immutable exact pack/scene/seed/world policy. Validate before filesystem
/// access; no generic caller-supplied codec, callback or unsafe ID cast.
pub(crate) struct Binding<'r>{pack:&'r Pack,policy:Policy,id:Identity,limits:Limits}
impl<'r> Binding<'r>{
 pub(crate) fn new(pack:&'r Pack,reg:&Registry,seed:i32,world:[u8;16],limits:Limits)->Result<Self,pair::Error>{
  generator::check_limits(limits)?;
  let id=generator::identity(reg,seed,world)?;let policy=Policy::new(pack,reg)?;
  Ok(Self{pack,policy,id,limits})
 }
 fn validate(&self,b:&[u8])->Result<Info,pair::Error>{Ok(pair::decode(self.pack,&self.policy,self.id,self.limits,b)?.info)}
}
/// One distinct NWP2 primary holding both inner payloads under one lock.
pub(crate) struct PairStore<'r>{
 dir:File,_lock:File,binding:Binding<'r>,
 #[cfg(test)]fault:Option<(&'static str,bool)>,
}
impl<'r> PairStore<'r>{
    pub(crate) fn open_parent(parent:File,binding:Binding<'r>)->R<Self>{
'''+s[b:]
s=once(s,'let store=Self{dir,_lock:lock,identity,limits,generate,#[cfg(test)]fault:None};','let store=Self{dir,_lock:lock,binding,#[cfg(test)]fault:None};')
s=once(s,'    pub fn identity(&self)->Identity{self.identity}\n','')
a=s.index('    fn validate(&self,bytes:&[u8])->Result<Info,delta::Error>{');b=s.index('    fn read(&self,p:Part)',a)
s=s[:a]+'    fn validate(&self,bytes:&[u8])->Result<Info,pair::Error>{self.binding.validate(bytes)}\n'+s[b:]
s=once(s,'if n.revision!=1||n.entries!=0','if n.revision!=1||n.delta_revision!=1||n.entries!=0')
s=once(s,'impl<G:Fn(Identity,Key)->u8> DeltaStore<G>{',"impl PairStore<'_>{")
s=re.sub(r'\brevision\b','generation',s)
s=once(s,'if prev.info.generation<primary.info.generation||\n                            (prev.info.generation==primary.info.generation&&prev.bytes==primary.bytes){Status::Ready}',
'''if (prev.info.generation<primary.info.generation&&transition(prev.info,primary.info))||
                            (prev.info.generation==primary.info.generation&&prev.bytes==primary.bytes){Status::Ready}''')
s=once(s,'        if n.generation<=o.generation{return Err(Error::Revision)}','        if !transition(o,n){return Err(Error::Revision)}')
s=once(s,'pub type Info=pair::Info;',"""pub type Info=pair::Info;
fn transition(old:Info,next:Info)->bool{
 next.generation>old.generation&&next.delta_revision>=old.delta_revision&&
 next.delta_revision-old.delta_revision<=next.generation-old.generation&&
 next.inventory_slots==old.inventory_slots
}
""")

s=s.replace('SWD1','NWP2').replace('SWD store evaluated','NWP2 store evaluated')
(out/'pair_store.rs').write_text(s)
s=(out/'filesdir.rs').read_text()
a=s.index('use streaming_world_delta_store::{');b=s.index('#[cfg(not(',a)
s=s[:a]+'''use crate::{manifest::Pack,owner::Registry,delta::Limits,
    pair_store::{PairStore,Binding,Error as StoreError}};
'''+s[b:]
assert s.count('opencore-swd-private-v2-3d')==2;s=s.replace('opencore-swd-private-v2-3d','opencore-nwp-private-v2-3d')
a=s.index('/// Opens the existing guarded SWD1 store')
s=s[:a]+'''/// Explicit single complete pair store lease; no primary creation here.
pub(crate) fn open_app_files_dir<'r>(parent:File,pack:&'r Pack,reg:&Registry,seed:i32,world:[u8;16],limits:Limits)->R<PairStore<'r>>{
    let binding=Binding::new(pack,reg,seed,world,limits).map_err(|e|AdapterError::Store(StoreError::InvalidBytes(e)))?;
    let child=open_private_child(&parent)?;
    PairStore::open_parent(child,binding).map_err(AdapterError::Store)
}
'''
(out/'pair_filesdir.rs').write_text(s)
# The finite core itself remains frozen. Add ONLY a private new extension
# in the generated copy; no snapshot route grants durable acknowledgement.
p=out/'finite.rs';p.write_text(p.read_text()+'\ninclude!("pair_ack.rs");\n')
p=out/'finite_main.rs';p.write_text(p.read_text()+'\nmod pair_store;mod pair_filesdir;mod pair_durable;\n#[cfg(test)]mod verify_durable;\n#[cfg(not(test))]mod durable_arm;\n')
for f in ('pair_ack.rs','pair_durable.rs','verify_durable.rs','durable_arm.rs'):shutil.copyfile(h/f,out/f)
