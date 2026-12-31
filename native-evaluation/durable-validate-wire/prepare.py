#!/usr/bin/env python3
"""Generate exact reviewed SWD2/NWP2 source; candidate only changes metadata validation."""
import sys,hashlib,subprocess,shutil
from pathlib import Path
h=Path(__file__).resolve().parent;r=h.parent
root=Path(sys.argv[1]).resolve()
if root.exists():raise SystemExit("refuse preexisting output")
mode=sys.argv[2] # core, editable, finite
which=sys.argv[3] # A or B
assert mode in ('core','editable','finite') and which in ('A','B')
def check(p,d):
    if hashlib.sha256(p.read_bytes()).hexdigest()!=d:raise SystemExit("source pin mismatch "+str(p))
def verify(p,d):
    check(p/'results/SHA256SUMS',d)
    for line in (p/'results/SHA256SUMS').read_text().splitlines():
        x,f=line.split(maxsplit=1);check(p/f,x)
verify(r/'multi-y-finite-durable','2c837670b963b18b1a0bcd59073342013c884e80ea0c33426c2d9c05786756ac')
verify(r/'multi-y-durable-edit','0c424ea26303385d8ade898a74c3746dfb7b576e706ce75e83e0a35fa9b0db21')
verify(r/'multi-y-editable-jni','4ab248598e5852864254bb84f2e2cbaa7c6510f5a2951504bfbd437b88f6df75')
verify(r/'multi-y-finite-jni','eee3fabb35cefb422f4e5244edc6ff2af5eb0a7fae4377762202cdd3f31e456f')
base={'core':'multi-y-finite-durable','editable':'multi-y-editable-jni','finite':'multi-y-finite-jni'}[mode]
subprocess.run([sys.executable,str(r/base/'prepare.py'),str(root)],check=True)
check(root/'delta.rs','31eb393eb0c9fa6cdcfe3dfee073070b7387d4e8798330d1870736f322cca6e9')
if mode!='editable':check(root/'pair.rs','c4a9eb97d299847bb985a29bc096f3c32b876ef2f0f7e4f3cd212ff80f34140f')
# Include benchmark and independent baseline validators *only* in test/probe crate root.
if mode=='core':
    for f in ('bench.rs','alloc.rs','verify_wire.rs'):shutil.copyfile(h/f,root/f)
    s=(root/'finite_main.rs').read_text()
    s+='\nextern crate self as streaming_world_delta_store;mod store;mod durable;mod filesdir;\nmod alloc;\n#[cfg(not(test))]mod bench;\n#[cfg(test)]mod verify_wire;\n#[cfg(test)]mod store_tests;#[cfg(test)]mod verify;\nfn main(){#[cfg(not(test))]bench::run();}\n'
    (root/'bench_main.rs').write_text(s)
if which=='B':
    def once(s,a,b):
        if s.count(a)!=1:raise SystemExit("pinned source context mismatch "+a)
        return s.replace(a,b)
    p=root/'delta.rs';s=p.read_text()
    start=s.index('    pub fn decode(input:')
    end=s.index('\n    }\n}',start)+6
    old=s[start:end]
    check(root/'delta.rs','31eb393eb0c9fa6cdcfe3dfee073070b7387d4e8798330d1870736f322cca6e9')
    # Mechanical split of canonical *complete* preflight. Decoder retains its
    # original second pass and exact fallible capacity/backing checks.
    tail='        let mut out=Vec::new();out.try_reserve_exact(n).map_err(|_|Error::Allocation)?;'
    assert old.count(tail)==1
    pre,materialize=old.split(tail)
    parse_start=pre.index('        fn parse(');parse_end=pre.index('\n',parse_start)
    parse=pre[parse_start:parse_end].strip()
    pre=pre[:parse_start]+pre[parse_end+1:]
    pre=pre.replace('    pub fn decode(input:&[u8],identity:Identity,limits:Limits,generate:&impl Fn(Identity,Key)->u8)->Result<Self,Error>{',
        "    fn checked_wire<'a>(input:&'a[u8],identity:Identity,limits:Limits,generate:&impl Fn(Identity,Key)->u8)->Result<(u64,usize,&'a[u8]),Error>{")
    pre+='        Ok((revision,n,entries))\n    }\n'
    # Store metadata still charges full decoded logical backing, including
    # input bytes. No reserve is needed when no decoded vector is returned.
    addition='''    pub(crate) fn validate_wire(input:&[u8],identity:Identity,limits:Limits,generate:&impl Fn(Identity,Key)->u8)->Result<(u64,usize),Error>{
        let (revision,n,_)=Self::checked_wire(input,identity,limits,generate)?;
        Ok((revision,n))
    }
    pub fn decode(input:&[u8],identity:Identity,limits:Limits,generate:&impl Fn(Identity,Key)->u8)->Result<Self,Error>{
        let (revision,n,entries)=Self::checked_wire(input,identity,limits,generate)?;
'''
    s=once(s,old,pre+addition+tail+materialize)
    s=once(s,'impl Delta{',parse+'\nimpl Delta{')
    p.write_text(s)
    if mode!="finite":
        p=root/'store.rs';s=p.read_text()
        s=once(s,'        let d=Delta::decode(bytes,self.identity,self.limits,&self.generate)?;\n        Ok(Info{identity:d.identity(),revision:d.revision(),entries:d.entries().len()})',
            '        let (revision,entries)=Delta::validate_wire(bytes,self.identity,self.limits,&self.generate)?;\n        Ok(Info{identity:self.identity,revision,entries})')
        p.write_text(s)
    if mode!='editable':
        p=root/'pair.rs';s=p.read_text()
        a=s.index('pub(crate) fn decode(');b=s.index('pub fn validate(',a)
        old=s[a:b]
        tail=' let delta=Delta::decode(world,id,limits,&generator::base)?;'
        pre,post=old.split(tail)
        pre=pre.replace('pub(crate) fn decode(p:&Pack,policy:&Policy,id:Identity,limits:Limits,b:&[u8])->R<Decoded>{',
          "fn checked_pair<'a>(p:&Pack,policy:&Policy,id:Identity,limits:Limits,b:&'a[u8])->R<(u64,&'a[u8],Inventory,usize)>{")
        pre+=' Ok((generation,world,inv,inventory.len()))\n}\n'
        new='''// Metadata-only store validation still executes both complete inner codecs'
// semantic checks (NMIN load is fixed inline storage, no heap allocation).
pub(crate) fn validate_info(p:&Pack,policy:&Policy,id:Identity,limits:Limits,b:&[u8])->R<Info>{
 let (generation,world,inv,inventory_bytes)=checked_pair(p,policy,id,limits,b)?;
 let (delta_revision,entries)=Delta::validate_wire(world,id,limits,&generator::base)?;
 if delta_revision>generation{return Err(Error::Generation)}
 Ok(Info{generation,delta_revision,entries,inventory_slots:inv.len(),inventory_bytes})
}
pub(crate) fn decode(p:&Pack,policy:&Policy,id:Identity,limits:Limits,b:&[u8])->R<Decoded>{
 let (generation,world,inv,inventory_bytes)=checked_pair(p,policy,id,limits,b)?;
'''
        s=once(s,old,pre+new+tail+once(post,'inventory_bytes:inventory.len()','inventory_bytes'))
        p.write_text(s)
        p=root/'pair_store.rs';s=p.read_text()
        s=once(s,'Ok(pair::decode(self.pack,&self.policy,self.id,self.limits,b)?.info)',
            'pair::validate_info(self.pack,&self.policy,self.id,self.limits,b)')
        p.write_text(s)

# Independent tests invoke EXACT private store metadata validator, no disk
# changes. Hooks exist only in generated core test/probe tree, not ABI builds.
if mode=='core':
    p=root/'store.rs'
    p.write_text(p.read_text()+"""
impl<G:Fn(Identity,Key)->u8> DeltaStore<G>{
    #[cfg(test)]pub(crate) fn validation_probe(&self,bytes:&[u8])->Result<Info,delta::Error>{self.validate(bytes)}
}
""")
    p=root/'pair_store.rs'
    p.write_text(p.read_text()+"""
impl PairStore<'_>{
    #[cfg(test)]pub(crate) fn validation_probe(&self,bytes:&[u8])->Result<Info,pair::Error>{self.validate(bytes)}
}
""")
