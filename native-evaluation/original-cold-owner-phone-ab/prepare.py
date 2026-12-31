#!/usr/bin/env python3
"""One actual engine; two explicit immutable experiment strategies A/F only."""
from pathlib import Path
import hashlib,subprocess,sys,shutil,json
here=Path(__file__).resolve().parent;root=here.parent;base=root/'original-scene-integrated-cold-study'
pins={base/'prepare.py':'b68e9785e120a588000f839ab76a0f51b2806c7a717901fc39652352f288127b',root/'original-scene-terrain-fill-study/columns.inc.rs':'a6c83c895b25690392345c1a0afa33bb4817c1281f45ea1b1d543ff176bd79b4'}
for p,h in pins.items():assert hashlib.sha256(p.read_bytes()).hexdigest()==h,str(p)
out=Path(sys.argv[1]).resolve();assert not out.exists()
src=out.with_name(out.name+'-pinF');assert not src.exists()
subprocess.run([sys.executable,str(base/'prepare.py'),str(out),'A'],check=True)
subprocess.run([sys.executable,str(base/'prepare.py'),str(src),'F'],check=True)
def rep(s,a,b):
 assert s.count(a)==1,a[:180]
 return s.replace(a,b)
# F is exactly the frozen candidate algorithm; registry/error/decode-path
# and IEEE CRC implementation are shared with the single original codec.
f=(src/'candidate_codec.rs').read_text()
f=rep(f,f'#[allow(dead_code)]#[path={json.dumps(str(root/"state-registry-v2/registry.rs"))}]pub mod registry;', 'pub use super::codec::registry;')
f=rep(f,'#[derive(Clone,Copy,Debug,PartialEq,Eq)]\npub enum Error{Length,Header,Origin,RegistryMismatch,Checksum,UnknownCode,Palette,Index,NonCanonical}','pub use super::codec::Error;')
f=rep(f,f'#[path={json.dumps(str(root/"cold-section-codec/crc.rs"))}]mod crc;\npub(crate) fn crc32(b:&[u8])->u32{{crc::checksum(b)}}','use super::codec::crc32;')
f=rep(f,'#[derive(Clone,Copy,Debug,PartialEq,Eq)]\npub enum DecodePath{Scalar,Table,Adaptive}','pub use super::codec::DecodePath;')
(out/'codec_f.rs').write_text(f)
# Shared input ownership, checked decode, actual one hot allocation.
p=out/'owner.rs';s=p.read_text()
s=rep(s,'use codec::{ColdSection,DecodePath};','use codec::{ColdSection,DecodePath};\n#[path="codec_f.rs"]mod codec_f;\n'+(here/'scope.inc.rs').read_text())
s=rep(s,'''fn owned_decode(reg:&Registry,key:Key,bytes:&[u8])->OResult<OwnedHot>{
    let cold=ColdSection::parse(reg,bytes)?;''','''fn owned_decode(reg:&Registry,key:Key,bytes:&[u8])->OResult<OwnedHot>{
    owned_decode_scope(reg,key,bytes,ExperimentPath::A)
}
fn owned_decode_scope(reg:&Registry,key:Key,bytes:&[u8],path:ExperimentPath)->OResult<OwnedHot>{
    let cold=OpenWire::parse(reg,bytes,path)?;''')
s=rep(s,'''    pub fn stage(&mut self,t:Ticket,k:Key,bytes:&[u8])->OResult<()>{
        let p=self.checked_pending(t)?;''','''    pub fn stage(&mut self,t:Ticket,k:Key,bytes:&[u8])->OResult<()>{
        self.stage_scope(t,k,bytes,ExperimentPath::A)
    }
    fn stage_scope(&mut self,t:Ticket,k:Key,bytes:&[u8],path:ExperimentPath)->OResult<()>{
        let p=self.checked_pending(t)?;''')
s=rep(s,'let h=owned_decode(self.registry,k,bytes)?;','let h=owned_decode_scope(self.registry,k,bytes,path)?;')
p.write_text(s)
# BudgetedOwner path is immutable; jobs inherit exact scope from same pool.
# No change in planner, lease accounting, reserves, or raw ingress validation.
p=out/'budget.rs';s=p.read_text()
s=rep(s,'enum Input{Canonical(ColdSection),Raw(Box<[u8]>)}','enum Input{Canonical(ScopeWire),Raw(Box<[u8]>)}')
s=rep(s,'input:Option<Input>,lease:Lease,tag:JobTag,fingerprint:[u8;32],','input:Option<Input>,lease:Lease,tag:JobTag,fingerprint:[u8;32],path:ExperimentPath,')
s=rep(s,'let x=ColdSection::encode(registry,self.fingerprint,owned_origin(self.tag.key),cells)?;', 'let x=ScopeWire::encode(registry,self.fingerprint,owned_origin(self.tag.key),cells,self.path)?;\n        experiment_capture(self.tag.key,x.bytes());')
s=rep(s,'owner:PayloadOwner<\'r>,_resident:Lease,pending:Option<PendingLease>,pool:Pool,','owner:PayloadOwner<\'r>,_resident:Lease,pending:Option<PendingLease>,pool:Pool,path:ExperimentPath,')
s=rep(s,'''    pub fn new_original<F:FnMut(Key,&mut [u16;HOT_CELLS])>(
        registry:&'r Registry,frame:Frame,limits:BudgetLimits,mut source:F
    )->BR<Self>{''','''    pub fn new_original<F:FnMut(Key,&mut [u16;HOT_CELLS])>(
        registry:&'r Registry,frame:Frame,limits:BudgetLimits,source:F
    )->BR<Self>{
        Self::new_experiment(registry,frame,limits,ExperimentPath::A,source)
    }
    pub(crate) fn new_experiment<F:FnMut(Key,&mut [u16;HOT_CELLS])>(
        registry:&'r Registry,frame:Frame,limits:BudgetLimits,path:ExperimentPath,mut source:F
    )->BR<Self>{''')
s=rep(s,'let input=ColdSection::encode(registry,registry.fingerprint(),owned_origin(key),&cells)?;', 'let input=ScopeWire::encode(registry,registry.fingerprint(),owned_origin(key),&cells,path)?;\n            experiment_capture(key,input.bytes());')
s=rep(s,'hot[i]=Some(owned_decode(registry,key,input.bytes())?);','hot[i]=Some(owned_decode_scope(registry,key,input.bytes(),path)?);')
s=rep(s,'Ok(Self{owner,_resident:resident,pending:None,pool})','Ok(Self{owner,_resident:resident,pending:None,pool,path})')
s=rep(s,'Ok(EncodedJob{input:None,lease,tag,fingerprint:self.owner.registry.fingerprint()})','Ok(EncodedJob{input:None,lease,tag,fingerprint:self.owner.registry.fingerprint(),path:self.path})')
s=rep(s,'self.owner.stage(job.tag.ticket,job.tag.key,bytes)?;','self.owner.stage_scope(job.tag.ticket,job.tag.key,bytes,self.path)?;')
p.write_text(s)
# The original session's exact controller, plan, commit/cancel and
# revision code stays single-copy; only one per-session variant branch
# for source fill and explicit owner strategy initialization.
p=out/'original.rs';s=p.read_text()
s=rep(s,'Entry,HOT_CELLS},','Entry,HOT_CELLS,ExperimentPath},')
old='''    fn cells(self,k:Key,out:&mut [u16;HOT_CELLS]){
        for(i,v)in out.iter_mut().enumerate(){*v=self.raw(k.x*16+(i%16)as i32,k.y*16+(i/256)as i32,k.z*16+((i/16)%16)as i32)}
    }
'''
frag=(root/'original-scene-terrain-fill-study/columns.inc.rs').read_text().replace('pub(crate) fn cells(', 'fn cells_f(')
s=rep(s,old,old.replace('fn cells(', 'fn cells_a(')+frag+'''
    fn cells(self,path:ExperimentPath,k:Key,out:&mut [u16;HOT_CELLS]){
        match path{ExperimentPath::A=>self.cells_a(k,out),ExperimentPath::F=>self.cells_f(k,out)}
    }
''')
s=rep(s,"session:WindowSession<'r>,registry:&'r Registry,terrain:Terrain,center:Center,pending:Option<Pending>,","session:WindowSession<'r>,registry:&'r Registry,terrain:Terrain,center:Center,pending:Option<Pending>,path:ExperimentPath,")
s=rep(s,'''    pub fn new(registry:&'r Registry,seed:u32,center:Center,feet:[f32;3],limits:BudgetLimits)->R<Self>{
        let f=center.frame()?;let terrain=Terrain::new(registry,seed)?;
        let o=BudgetedOwner::new_original(registry,f,limits,|k,c|terrain.cells(k,c))''','''    pub fn new(registry:&'r Registry,seed:u32,center:Center,feet:[f32;3],limits:BudgetLimits)->R<Self>{
        Self::new_experiment(registry,seed,center,feet,limits,ExperimentPath::A)
    }
    pub(crate) fn new_experiment(registry:&'r Registry,seed:u32,center:Center,feet:[f32;3],limits:BudgetLimits,path:ExperimentPath)->R<Self>{
        let f=center.frame()?;let terrain=Terrain::new(registry,seed)?;
        let o=BudgetedOwner::new_experiment(registry,f,limits,path,|k,c|terrain.cells(path,k,c))''')
s=rep(s,'Ok(Self{session,registry,terrain,center,pending:None,revision:1,counters:Counters::default()})','Ok(Self{session,registry,terrain,center,pending:None,path,revision:1,counters:Counters::default()})')
assert s.count('self.terrain.cells(key,&mut cells);')==2
s=s.replace('self.terrain.cells(key,&mut cells);','self.terrain.cells(self.path,key,&mut cells);')
p.write_text(s)
for x in here.glob('*.rs'):
 if not x.name.endswith('.inc.rs'):shutil.copyfile(x,out/x.name)
# Pin variants are copied only into output and external scratch src.
# Keep no duplicate engine when compiling main. src is build witness.
# Identity deliberately pins source closure recipes and all local code,
# not absolute build paths, machine measurements or documentation.
h=hashlib.sha256(b'OpenCore-original-cold-owner-phone-ab-v1\0')
for p,want in sorted(pins.items(),key=lambda x:str(x[0].relative_to(root))):
 n=str(p.relative_to(root)).encode();h.update(len(n).to_bytes(2,'little'));h.update(n);h.update(bytes.fromhex(want))
for p in sorted(here.iterdir(),key=lambda p:p.name):
 # Derived local parser/reference gates are independently pinned in the
 # result manifest; exclude them from native identity to avoid a digest
 # cycle with the exact reference file they validate.
 if p.is_file() and p.suffix in ('.rs','.py','.c','.java','.h') and p.name not in ('verify_report.py','make_reference.py','test_report.py'):
  n=p.name.encode();h.update(len(n).to_bytes(2,'little'));h.update(n);h.update(hashlib.sha256(p.read_bytes()).digest())
(out/'source_identity.rs').write_text('pub const SOURCE_IDENTITY:&str="'+h.hexdigest()+'";\n')
