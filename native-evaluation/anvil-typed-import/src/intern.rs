//! Bounded immutable cross-section canonical identity intern experiment.
//! Exact length-framed byte comparison, not a hash or registry-ID identity.
//! Existing packed local cell indices move into a chosen shared collection;
//! no duplicate packed-cell allocation. Local originals survive fallback.
use super::{Builtins,ImportedSection,Record,State,Mapping,Coverage,UNKNOWN,CELLS,pack_get,registry};
use core::fmt;
pub const MAX_SECTIONS:usize=512;
pub const MAX_REFERENCES:usize=262_144;
pub const MAX_GLOBAL_ENTRIES:usize=65_536;
pub const MAX_POOL_BYTES:usize=16*1024*1024;
pub const MAX_RETAINED_CAPACITY:usize=64*1024*1024;
pub const MAX_STAGE_CAPACITY:usize=96*1024*1024;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Limits{
    pub max_sections:usize,pub max_references:usize,pub max_global_entries:usize,
    pub max_pool_bytes:usize,pub max_retained_capacity:usize,pub max_stage_capacity:usize,
}
impl Default for Limits{fn default()->Self{Self{max_sections:MAX_SECTIONS,max_references:MAX_REFERENCES,max_global_entries:MAX_GLOBAL_ENTRIES,max_pool_bytes:MAX_POOL_BYTES,max_retained_capacity:MAX_RETAINED_CAPACITY,max_stage_capacity:MAX_STAGE_CAPACITY}}}
impl Limits{
    fn valid(self)->bool{
        (1..=MAX_SECTIONS).contains(&self.max_sections)&&(1..=MAX_REFERENCES).contains(&self.max_references)&&
        (1..=MAX_GLOBAL_ENTRIES).contains(&self.max_global_entries)&&(1..=MAX_POOL_BYTES).contains(&self.max_pool_bytes)&&
        (1..=MAX_RETAINED_CAPACITY).contains(&self.max_retained_capacity)&&(1..=MAX_STAGE_CAPACITY).contains(&self.max_stage_capacity)
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Limits,Bounds,DuplicateOrigin,RegistryMismatch,MappingMismatch,Invariant,Arithmetic,BaselineBudget}
pub struct Failure{pub error:Error,pub original:Vec<ImportedSection>}
impl fmt::Debug for Failure{
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{f.debug_struct("Failure").field("error",&self.error).field("original_count",&self.original.len()).finish()}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Choice{Shared,LocalHotPolicy,LocalNoGain,LocalReferenceLimit,LocalGlobalLimit,LocalPoolLimit,LocalStageBudget,LocalAllocation}
/// Explicit storage role: measured canonical scans may be faster locally.
/// No hidden automatic promotion or changing gameplay configuration.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Policy{ColdMemory,HotLocal}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Cost{pub payload:usize,pub section_metadata:usize}
impl Cost{
    pub fn total(self)->usize{self.payload+self.section_metadata}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Report{
    pub choice:Choice,pub sections:usize,pub local_entries:usize,pub distinct_global:Option<usize>,
    pub baseline:Cost,pub chosen:Cost,pub packed_capacity:usize,
    pub pool_key_capacity:usize,pub pool_record_capacity:usize,pub local_map_capacity:usize,
    pub logical_stage_peak:usize,pub scratch_capacity:usize,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord)]
struct GlobalIdentity(u16);

#[derive(Clone,Copy)]
struct Source{section:u16,local:u16}
impl Source{
    fn record(self,s:&[ImportedSection])->&Record{&s[self.section as usize].palette[self.local as usize]}
    fn key(self,s:&[ImportedSection])->&[u8]{self.record(s).key(&s[self.section as usize].arena)}
}
enum Maps{
    Uniform, // global pool exactly one entry
    Narrow(Vec<u8>),
    Wide(Vec<u16>),
}
impl Maps{
    fn width(&self)->u8{match self{Self::Uniform=>0,Self::Narrow(_)=>1,Self::Wide(_)=>2}}
    fn capacity_bytes(&self)->usize{match self{Self::Uniform=>0,Self::Narrow(v)=>v.capacity(),Self::Wide(v)=>2*v.capacity()}}
    fn set(&mut self,index:usize,id:u16)->Result<(),Error>{
        match self{
            Self::Uniform=>{if id!=0{return Err(Error::Invariant)}}
            Self::Narrow(v)=>*v.get_mut(index).ok_or(Error::Invariant)?=u8::try_from(id).map_err(|_|Error::Invariant)?,
            Self::Wide(v)=>*v.get_mut(index).ok_or(Error::Invariant)?=id,
        }
        Ok(())
    }
    fn get(&self,index:usize)->Option<GlobalIdentity>{
        Some(GlobalIdentity(match self{Self::Uniform=>0,Self::Narrow(v)=>u16::from(*v.get(index)?),Self::Wide(v)=>*v.get(index)?}))
    }
}
struct SharedSection{
    origin:[i32;3],map_start:u32,palette_len:u16,source_entries:u16,bits:u8,
    packed:Vec<u8>,palette_fingerprint:[u8;32],section_fingerprint:[u8;32],coverage:Coverage,
}
pub struct SharedStore{
    arena:Vec<u8>,pool:Vec<Record>,maps:Maps,sections:Vec<SharedSection>,builtin_fingerprint:[u8;32],
}
impl fmt::Debug for SharedStore{
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{f.debug_struct("SharedStore").field("sections",&self.sections.len()).field("pool_entries",&self.pool.len()).field("map_width",&self.maps.width()).finish()}
}
impl SharedStore{
    pub fn len(&self)->usize{self.sections.len()}
    pub fn is_empty(&self)->bool{self.sections.is_empty()}
    pub fn global_count(&self)->usize{self.pool.len()}
    pub fn map_width_bytes(&self)->u8{self.maps.width()}
    pub fn section(&self,i:usize)->Option<SharedView<'_>>{Some(SharedView{store:self,section:self.sections.get(i)?})}
    fn global_state(&self,id:GlobalIdentity)->Option<State<'_>>{
        let r=self.pool.get(id.0 as usize)?;
        let mapping=if r.code==UNKNOWN{Mapping::Unsupported}else{Mapping::ExactBuiltin(registry::decode_builtin(r.code)?.id())};
        Some(State{key:r.key(&self.arena),mapping})
    }
}
#[derive(Clone,Copy)]
pub struct SharedView<'a>{store:&'a SharedStore,section:&'a SharedSection}
impl<'a> SharedView<'a>{
    pub fn origin(self)->[i32;3]{self.section.origin}
    pub fn palette_len(self)->usize{self.section.palette_len as usize}
    pub fn source_palette_len(self)->usize{self.section.source_entries as usize}
    pub fn bits(self)->u8{self.section.bits}
    pub fn packed_indices(self)->&'a[u8]{&self.section.packed}
    pub fn coverage(self)->Coverage{self.section.coverage}
    pub fn builtin_fingerprint(self)->[u8;32]{self.store.builtin_fingerprint}
    pub fn palette_fingerprint(self)->[u8;32]{self.section.palette_fingerprint}
    pub fn section_fingerprint(self)->[u8;32]{self.section.section_fingerprint}
    pub fn local_index(self,i:usize)->Option<u16>{if i>=CELLS{None}else{Some(pack_get(&self.section.packed,self.section.bits,i))}}
    fn global_identity(self,local:u16)->Option<GlobalIdentity>{
        if local as usize>=self.palette_len(){return None}
        self.store.maps.get(self.section.map_start as usize+local as usize)
    }
    /// Diagnostic ordinal only, meaningful in this immutable pool. No
    /// public arbitrary/cross-pool ordinal-to-state conversion is exposed.
    pub fn global_ordinal(self,local:u16)->Option<u16>{Some(self.global_identity(local)?.0)}
    pub fn state(self,local:u16)->Option<State<'a>>{self.store.global_state(self.global_identity(local)?)}
    pub fn at(self,i:usize)->Option<State<'a>>{self.state(self.local_index(i)?)}
}
pub enum Store{Local(Vec<ImportedSection>),Shared(SharedStore)}
#[derive(Clone,Copy)]
pub enum View<'a>{Local(&'a ImportedSection),Shared(SharedView<'a>)}
impl<'a> View<'a>{
    pub fn origin(self)->[i32;3]{match self{Self::Local(v)=>v.origin(),Self::Shared(v)=>v.origin()}}
    pub fn palette_len(self)->usize{match self{Self::Local(v)=>v.palette_len(),Self::Shared(v)=>v.palette_len()}}
    pub fn source_palette_len(self)->usize{match self{Self::Local(v)=>v.source_palette_len(),Self::Shared(v)=>v.source_palette_len()}}
    pub fn bits(self)->u8{match self{Self::Local(v)=>v.bits(),Self::Shared(v)=>v.bits()}}
    pub fn packed_indices(self)->&'a[u8]{match self{Self::Local(v)=>v.packed_indices(),Self::Shared(v)=>v.packed_indices()}}
    pub fn builtin_fingerprint(self)->[u8;32]{match self{Self::Local(v)=>v.builtin_fingerprint(),Self::Shared(v)=>v.builtin_fingerprint()}}
    pub fn palette_fingerprint(self)->[u8;32]{match self{Self::Local(v)=>v.palette_fingerprint(),Self::Shared(v)=>v.palette_fingerprint()}}
    pub fn section_fingerprint(self)->[u8;32]{match self{Self::Local(v)=>v.section_fingerprint(),Self::Shared(v)=>v.section_fingerprint()}}
    pub fn coverage(self)->Coverage{match self{Self::Local(v)=>v.coverage(),Self::Shared(v)=>v.coverage()}}
    pub fn local_index(self,i:usize)->Option<u16>{match self{Self::Local(v)=>v.local_index(i),Self::Shared(v)=>v.local_index(i)}}
    pub fn state(self,local:u16)->Option<State<'a>>{match self{Self::Local(v)=>v.state(local),Self::Shared(v)=>v.state(local)}}
    pub fn at(self,i:usize)->Option<State<'a>>{match self{Self::Local(v)=>v.at(i),Self::Shared(v)=>v.at(i)}}
}
impl Store{
    pub fn len(&self)->usize{match self{Self::Local(v)=>v.len(),Self::Shared(v)=>v.len()}}
    pub fn is_empty(&self)->bool{self.len()==0}
    pub fn section(&self,i:usize)->Option<View<'_>>{match self{Self::Local(v)=>Some(View::Local(v.get(i)?)),Self::Shared(v)=>Some(View::Shared(v.section(i)?))}}
    pub fn shared(&self)->Option<&SharedStore>{match self{Self::Shared(v)=>Some(v),_=>None}}
}
pub struct Selection{pub store:Store,pub report:Report}
impl fmt::Debug for Selection{
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{f.debug_struct("Selection").field("report",&self.report).finish()}
}
enum Stop{Fallback(Choice),Invalid(Error)}
struct Budget{current:usize,peak:usize,limit:usize}
impl Budget{
    fn new(baseline:usize,limit:usize)->Self{Self{current:baseline,peak:baseline,limit}}
    fn allow(&self,extra:usize)->Result<(),Stop>{
        if self.current.checked_add(extra).ok_or(Stop::Invalid(Error::Arithmetic))?>self.limit{return Err(Stop::Fallback(Choice::LocalStageBudget))}Ok(())
    }
    fn alloc<T>(&mut self,count:usize)->Result<Vec<T>,Stop>{
        self.allow(count.checked_mul(size_of::<T>()).ok_or(Stop::Invalid(Error::Arithmetic))?)?;
        let mut out=Vec::new();out.try_reserve_exact(count).map_err(|_|Stop::Fallback(Choice::LocalAllocation))?;
        let extra=out.capacity().checked_mul(size_of::<T>()).ok_or(Stop::Invalid(Error::Arithmetic))?;
        self.current=self.current.checked_add(extra).ok_or(Stop::Invalid(Error::Arithmetic))?;self.peak=self.peak.max(self.current);
        if self.current>self.limit{return Err(Stop::Fallback(Choice::LocalStageBudget))}Ok(out)
    }
}
fn local_cost(s:&Vec<ImportedSection>)->Option<Cost>{
    Some(Cost{payload:s.iter().try_fold(0usize,|sum,x|sum.checked_add(x.memory().retained_capacity_bytes()))?,
        section_metadata:s.capacity().checked_mul(size_of::<ImportedSection>())?})
}
struct Candidate{
    arena:Vec<u8>,pool:Vec<Record>,maps:Maps,sections:Vec<SharedSection>,offsets:Vec<u32>,cost:Cost,
}
fn candidate(src:&[ImportedSection],table:&Builtins,limits:Limits,report:&mut Report,budget:&mut Budget)->Result<Candidate,Stop>{
    let n=src.len();let refs_count=report.local_entries;
    if refs_count>limits.max_references{return Err(Stop::Fallback(Choice::LocalReferenceLimit))}
    let mut offsets=budget.alloc::<u32>(n+1)?;
    report.scratch_capacity=offsets.capacity()*size_of::<u32>();
    let mut refs=budget.alloc::<Source>(refs_count)?;
    report.scratch_capacity=offsets.capacity()*size_of::<u32>()+refs.capacity()*size_of::<Source>();
    for (si,s) in src.iter().enumerate(){
        offsets.push(refs.len()as u32);
        for local in 0..s.palette_len(){refs.push(Source{section:si as u16,local:local as u16});}
    }
    offsets.push(refs.len()as u32);
    if refs.len()!=refs_count{return Err(Stop::Invalid(Error::Invariant))}
    // Equality is exact canonical bytes. No hash collision or numeric ID
    // can alias identities, including unknown names/typed values.
    refs.sort_unstable_by(|a,b|a.key(src).cmp(b.key(src)).then(a.section.cmp(&b.section)).then(a.local.cmp(&b.local)));
    let mut distinct=0usize;let mut key_bytes=0usize;let mut prev:Option<Source>=None;let mut code=UNKNOWN;
    for &r in &refs{
        let key=r.key(src);
        if prev.is_none_or(|p|p.key(src)!=key){
            distinct=distinct.checked_add(1).ok_or(Stop::Invalid(Error::Arithmetic))?;
            if distinct>limits.max_global_entries{return Err(Stop::Fallback(Choice::LocalGlobalLimit))}
            key_bytes=key_bytes.checked_add(key.len()).ok_or(Stop::Invalid(Error::Arithmetic))?;
            if key_bytes>limits.max_pool_bytes{return Err(Stop::Fallback(Choice::LocalPoolLimit))}
            code=table.lookup(key).map_or(UNKNOWN,|id|id.raw());
        }
        if r.record(src).code!=code{return Err(Stop::Invalid(Error::MappingMismatch))}
        prev=Some(r);
    }
    if distinct==0{return Err(Stop::Invalid(Error::Invariant))}
    report.distinct_global=Some(distinct);
    let width=if distinct==1{0}else if distinct<=256{1}else{2};
    // Compare BOTH backing payload and total including outer descriptors.
    // No gain means skip even allocating a pool or duplicate packed bytes.
    let requested_payload=report.packed_capacity+key_bytes+distinct*size_of::<Record>()+width*refs_count;
    let requested_metadata=n*size_of::<SharedSection>();
    if requested_payload>=report.baseline.payload||requested_payload+requested_metadata>=report.baseline.total(){return Err(Stop::Fallback(Choice::LocalNoGain))}
    // Peak includes old collection and only genuinely new backing. Packed
    // Vecs move after complete stage; they are never allocated twice.
    let candidate_new=key_bytes+distinct*size_of::<Record>()+width*refs_count+requested_metadata;
    budget.allow(candidate_new)?;
    let mut arena=budget.alloc::<u8>(key_bytes)?;
    let mut pool=budget.alloc::<Record>(distinct)?;
    let mut maps=match width{
        0=>Maps::Uniform,
        1=>{let mut v=budget.alloc::<u8>(refs_count)?;v.resize(refs_count,0);Maps::Narrow(v)},
        _=>{let mut v=budget.alloc::<u16>(refs_count)?;v.resize(refs_count,0);Maps::Wide(v)},
    };
    let sections=budget.alloc::<SharedSection>(n)?;
    let mut previous:Option<Source>=None;let mut gid=0u16;
    for &r in &refs{
        let key=r.key(src);
        if previous.is_none_or(|p|p.key(src)!=key){
            gid=u16::try_from(pool.len()).map_err(|_|Stop::Invalid(Error::Arithmetic))?;
            let start=arena.len()as u32;arena.extend_from_slice(key);
            pool.push(Record{start,end:arena.len()as u32,code:r.record(src).code});
        }
        let at=offsets[r.section as usize]as usize+r.local as usize;
        maps.set(at,gid).map_err(Stop::Invalid)?;previous=Some(r);
    }
    if pool.len()!=distinct||arena.len()!=key_bytes{return Err(Stop::Invalid(Error::Invariant))}
    // Explicit exact verification of every local-key map before commit.
    for &r in &refs{
        let at=offsets[r.section as usize]as usize+r.local as usize;
        let gid=maps.get(at).ok_or(Stop::Invalid(Error::Invariant))?;
        let got=pool.get(gid.0 as usize).ok_or(Stop::Invalid(Error::Invariant))?;
        if got.key(&arena)!=r.key(src)||got.code!=r.record(src).code{return Err(Stop::Invalid(Error::Invariant))}
    }
    report.pool_key_capacity=arena.capacity();report.pool_record_capacity=pool.capacity()*size_of::<Record>();report.local_map_capacity=maps.capacity_bytes();
    let cost=Cost{payload:report.packed_capacity+report.pool_key_capacity+report.pool_record_capacity+report.local_map_capacity,
        section_metadata:sections.capacity()*size_of::<SharedSection>()};
    if cost.payload>=report.baseline.payload||cost.total()>=report.baseline.total()||cost.total()>limits.max_retained_capacity{return Err(Stop::Fallback(Choice::LocalNoGain))}
    Ok(Candidate{arena,pool,maps,sections,offsets,cost})
}
/// Consume a collection of unique-origin validated imported sections and
/// choose shared exact identity storage only when BOTH owned payload and
/// total logical retained capacity are strictly smaller. Expected budget,
/// pool/entry limit, allocation or no-gain falls back unchanged. Invalid
/// origin duplication/config/registry/baseline budget returns original in
/// Failure; no meaning or packed data lost. Section order stays original.
/// Scope is storage only, no app/game integration or writes.
pub fn choose(original:Vec<ImportedSection>,builtins:&Builtins,limits:Limits)->Result<Selection,Failure>{
    choose_with_policy(original,builtins,limits,Policy::ColdMemory)
}
/// HotLocal does not allocate/sort an intern candidate. The same validated
/// unique-origin and baseline capacity gates apply before returning originals.
pub fn choose_with_policy(original:Vec<ImportedSection>,builtins:&Builtins,limits:Limits,policy:Policy)->Result<Selection,Failure>{
    let fail=|error,original|Err(Failure{error,original});
    if !limits.valid(){return fail(Error::Limits,original)}
    if original.is_empty()||original.len()>limits.max_sections{return fail(Error::Bounds,original)}
    // Cap ≤512, no origin-index heap. Exact duplicate origin rejected even
    // if later resource caps would select local fallback.
    for(i,s)in original.iter().enumerate(){
        if s.builtin_fingerprint()!=builtins.fingerprint(){return fail(Error::RegistryMismatch,original)}
        if original[..i].iter().any(|p|p.origin()==s.origin()){return fail(Error::DuplicateOrigin,original)}
    }
    let Some(baseline)=local_cost(&original)else{return fail(Error::Arithmetic,original)};
    let Some(total)=baseline.payload.checked_add(baseline.section_metadata)else{return fail(Error::Arithmetic,original)};
    if total>limits.max_retained_capacity||total>limits.max_stage_capacity{return fail(Error::BaselineBudget,original)}
    let Some(local_entries)=original.iter().try_fold(0usize,|sum,s|sum.checked_add(s.palette_len()))else{return fail(Error::Arithmetic,original)};
    let Some(packed_capacity)=original.iter().try_fold(0usize,|sum,s|sum.checked_add(s.packed.capacity()))else{return fail(Error::Arithmetic,original)};
    let mut report=Report{choice:Choice::LocalNoGain,sections:original.len(),local_entries,distinct_global:None,baseline,chosen:baseline,packed_capacity,
        pool_key_capacity:0,pool_record_capacity:0,local_map_capacity:0,logical_stage_peak:total,scratch_capacity:0};
    if policy==Policy::HotLocal{
        report.choice=Choice::LocalHotPolicy;
        return Ok(Selection{store:Store::Local(original),report})
    }
    let mut budget=Budget::new(total,limits.max_stage_capacity);
    let result=candidate(&original,builtins,limits,&mut report,&mut budget);report.logical_stage_peak=budget.peak;
    let mut c=match result{
        Ok(c)=>c,
        Err(Stop::Invalid(e))=>return fail(e,original),
        Err(Stop::Fallback(reason))=>{
            report.choice=reason;
            // Chosen local representation owns no candidate pool/map.
            report.pool_key_capacity=0;report.pool_record_capacity=0;report.local_map_capacity=0;
            return Ok(Selection{store:Store::Local(original),report})
        }
    };
    report.choice=Choice::Shared;report.chosen=c.cost;
    // All identity checks, capacity decisions and allocation finished.
    // Only move the original packed buffers, keeping local indices/order and
    // complete per-section metadata/fingerprints; no fallible work remains.
    for(i,s)in original.into_iter().enumerate(){
        c.sections.push(SharedSection{origin:s.origin,map_start:c.offsets[i],palette_len:s.palette.len()as u16,source_entries:s.source_entries as u16,bits:s.bits,
            packed:s.packed,palette_fingerprint:s.palette_fingerprint,section_fingerprint:s.section_fingerprint,coverage:s.coverage});
    }
    Ok(Selection{store:Store::Shared(SharedStore{arena:c.arena,pool:c.pool,maps:c.maps,sections:c.sections,builtin_fingerprint:builtins.fingerprint()}),report})
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{codec,bits_for,pack_set};
    use crate::registry::crc32;
    fn key(name:&[u8],props:&[(&[u8],&[u8])])->Vec<u8>{
        let mut out=(name.len()as u16).to_be_bytes().to_vec();out.extend(name);out.extend((props.len()as u16).to_be_bytes());
        for(k,v)in props{out.extend((k.len()as u16).to_be_bytes());out.extend(*k);out.extend((v.len()as u16).to_be_bytes());out.extend(*v);}out
    }
    // Independent generic ATIS source frame, validated by existing codec
    // before testing shared intern construction. No direct raw injection.
    fn section(b:&Builtins,origin:[i32;3],mut keys:Vec<Vec<u8>>,phase:usize)->ImportedSection{
        keys.sort_unstable();assert!(keys.windows(2).all(|p|p[0]<p[1]));
        let n=keys.len();let bits=bits_for(n);let mut packed=vec![0;CELLS*bits as usize/8];
        for i in 0..CELLS{pack_set(&mut packed,bits,i,((i*73+phase)%n)as u16);}
        let mut out=b"ATIS".to_vec();out.extend([1,0,bits,0]);out.extend(b.fingerprint());
        for v in origin{out.extend(v.to_be_bytes());}
        out.extend((n as u16).to_be_bytes());out.extend([0,0]);out.extend((keys.iter().map(Vec::len).sum::<usize>()as u32).to_be_bytes());out.extend((packed.len()as u32).to_be_bytes());
        for k in &keys{out.extend((k.len()as u32).to_be_bytes());out.extend(k);}
        out.extend(packed);let crc=crc32(&out);out.extend(crc.to_be_bytes());codec::decode(&out,b).unwrap().into_section()
    }
    fn group(b:&Builtins,n:usize,keys:&[Vec<u8>])->Vec<ImportedSection>{
        let mut out=Vec::with_capacity(n);
        for i in 0..n{out.push(section(b,[i as i32*16,0,0],keys.to_vec(),i));}out
    }
    fn same(a:&ImportedSection,b:View<'_>){
        assert_eq!(a.origin(),b.origin());assert_eq!(a.palette_len(),b.palette_len());assert_eq!(a.source_palette_len(),b.source_palette_len());
        assert_eq!(a.coverage(),b.coverage());assert_eq!(a.builtin_fingerprint(),b.builtin_fingerprint());
        assert_eq!(a.palette_fingerprint(),b.palette_fingerprint());assert_eq!(a.section_fingerprint(),b.section_fingerprint());
        assert_eq!(a.packed_indices(),b.packed_indices());
        for i in 0..a.palette_len(){let x=a.state(i as u16).unwrap();let y=b.state(i as u16).unwrap();assert_eq!(x.identity_key(),y.identity_key());assert_eq!(x.mapping(),y.mapping());}
        for i in 0..CELLS{let x=a.at(i).unwrap();let y=b.at(i).unwrap();assert_eq!(x.identity_key(),y.identity_key());assert_eq!(x.mapping(),y.mapping());assert_eq!(a.local_index(i),b.local_index(i));}
        assert!(b.at(CELLS).is_none());assert!(b.state(a.palette_len()as u16).is_none());
    }
    #[test]fn exact_dedup_no_hash_collision_or_packed_copy(){
        let b=Builtins::new().unwrap();
        let keys=[key(b"minecraft:air",&[]),key(b"minecraft:stone",&[]),key(b"minecraft:air",&[(b"a=b",b"c")]),
            key(b"minecraft:air",&[(b"a",b"b=c")]),key(b"probe:ab",&[]),key(b"probe:ba",&[]),
            key(b"probe:long",&[(b"q",b"same common prefix A")]),key(b"probe:long",&[(b"q",b"same common prefix B")])];
        let src=group(&b,16,&keys);let reference=group(&b,16,&keys);
        let pointers=src.iter().map(|s|s.packed.as_ptr()as usize).collect::<Vec<_>>();
        let chosen=choose(src,&b,Limits::default()).unwrap();assert_eq!(chosen.report.choice,Choice::Shared);
        let pool=chosen.store.shared().unwrap();assert_eq!(pool.global_count(),keys.len());assert_eq!(pool.map_width_bytes(),1);
        let x=chosen.report;assert!(x.chosen.payload<x.baseline.payload&&x.chosen.total()<x.baseline.total());
        assert!(x.logical_stage_peak>=x.baseline.total()+x.scratch_capacity+x.pool_key_capacity+x.pool_record_capacity+x.local_map_capacity+x.chosen.section_metadata);
        for i in 0..16{let view=chosen.store.section(i).unwrap();same(&reference[i],view);assert_eq!(view.packed_indices().as_ptr()as usize,pointers[i]);}
        // Weak same-sum "hash collision" keys and delimiter collisions are
        // separate exact identities, never aliased by hashes or TSV.
        let v=pool.section(0).unwrap();
        let mut ab=None;let mut ba=None;let mut unknown_keys=Vec::new();
        for i in 0..v.palette_len(){let s=v.state(i as u16).unwrap();if s.name()=="probe:ab"{ab=v.global_ordinal(i as u16)}if s.name()=="probe:ba"{ba=v.global_ordinal(i as u16)}
            if s.name()=="minecraft:air"&&s.mapping()==Mapping::Unsupported{unknown_keys.push(v.global_ordinal(i as u16).unwrap())}}
        assert!(ab.is_some()&&ba.is_some()&&ab!=ba);assert_eq!(unknown_keys.len(),2);assert_ne!(unknown_keys[0],unknown_keys[1]);
    }
    #[test]fn uniform_narrow_wide_and_local_no_gain(){
        let b=Builtins::new().unwrap();
        for count in [1,2,256,257]{
            let keys=(0..count).map(|i|key(format!("probe:repeat{i:04}").as_bytes(),&[])).collect::<Vec<_>>();
            let v=group(&b,4,&keys);let reference=group(&b,4,&keys);let chosen=choose(v,&b,Limits::default()).unwrap();
            let s=chosen.store.shared().unwrap();assert_eq!(s.map_width_bytes(),if count==1{0}else if count<=256{1}else{2});
            assert_eq!(s.global_count(),count);
            for i in 0..s.len(){same(&reference[i],chosen.store.section(i).unwrap());}
        }
        let v=group(&b,1,&[key(b"test:sole",&[])]);
        let raw=v[0].arena.as_ptr()as usize;let chosen=choose(v,&b,Limits::default()).unwrap();
        assert_eq!(chosen.report.choice,Choice::LocalNoGain);assert_eq!(chosen.report.baseline,chosen.report.chosen);
        match chosen.store{Store::Local(a)=>assert_eq!(a[0].arena.as_ptr()as usize,raw),_=>panic!("unprofitable shared choice")}
        let hot=group(&b,4,&[key(b"test:hot",&[])]);
        let hot_pointer=hot[0].arena.as_ptr()as usize;
        let s=choose_with_policy(hot,&b,Limits::default(),Policy::HotLocal).unwrap();
        assert_eq!(s.report.choice,Choice::LocalHotPolicy);assert_eq!(s.report.baseline,s.report.chosen);assert_eq!(s.report.logical_stage_peak,s.report.baseline.total());assert_eq!(s.report.scratch_capacity,0);
        match s.store{Store::Local(v)=>assert_eq!(v[0].arena.as_ptr()as usize,hot_pointer),_=>panic!("hot local policy changed storage")}
        let disjoint=(0..8).map(|i|section(&b,[i*16,0,0],vec![key(format!("test:distinct{i}").as_bytes(),&[])],0)).collect::<Vec<_>>();
        let s=choose(disjoint,&b,Limits::default()).unwrap();assert_eq!(s.report.choice,Choice::LocalNoGain);
    }
    #[test]fn caps_failures_return_untouched_local(){
        let b=Builtins::new().unwrap();let keys=[key(b"probe:a",&[]),key(b"probe:b",&[]),key(b"probe:c",&[])];
        for (limit,why) in [
            (Limits{max_references:2,..Limits::default()},Choice::LocalReferenceLimit),
            (Limits{max_global_entries:2,..Limits::default()},Choice::LocalGlobalLimit),
            (Limits{max_pool_bytes:5,..Limits::default()},Choice::LocalPoolLimit),
        ]{
            let v=group(&b,4,&keys);let proof=group(&b,4,&keys);let s=choose(v,&b,limit).unwrap();assert_eq!(s.report.choice,why);assert_eq!(s.report.baseline,s.report.chosen);
            for i in 0..4{same(&proof[i],s.store.section(i).unwrap());}
        }
        let v=group(&b,4,&keys);let cap=local_cost(&v).unwrap().total();let s=choose(v,&b,Limits{max_stage_capacity:cap,..Limits::default()}).unwrap();assert_eq!(s.report.choice,Choice::LocalStageBudget);assert_eq!(s.report.logical_stage_peak,cap);
        let exact=choose(group(&b,4,&keys),&b,Limits::default()).unwrap().report;
        assert_eq!(exact.choice,Choice::Shared);
        let q=choose(group(&b,4,&keys),&b,Limits{max_stage_capacity:exact.logical_stage_peak,..Limits::default()}).unwrap();
        assert_eq!(q.report.choice,Choice::Shared);
        let v=group(&b,4,&keys);let ptr=v[0].packed.as_ptr()as usize;
        let q=choose(v,&b,Limits{max_stage_capacity:exact.logical_stage_peak-1,..Limits::default()}).unwrap();
        assert_eq!(q.report.choice,Choice::LocalStageBudget);assert!(q.report.logical_stage_peak<=exact.logical_stage_peak-1);
        match q.store{Store::Local(v)=>assert_eq!(v[0].packed.as_ptr()as usize,ptr),_=>panic!("stage budget did not preserve local")}
        let q=choose(group(&b,4,&keys),&b,Limits{max_stage_capacity:cap+5*size_of::<u32>(),..Limits::default()}).unwrap();
        assert_eq!(q.report.choice,Choice::LocalStageBudget);assert_eq!(q.report.scratch_capacity,5*size_of::<u32>());
        let mut v=group(&b,4,&keys);v[1]=section(&b,[0,0,0],keys.to_vec(),0);let fail=choose(v,&b,Limits::default()).unwrap_err();assert_eq!(fail.error,Error::DuplicateOrigin);assert_eq!(fail.original.len(),4);
        let mut v=group(&b,4,&keys);v[0].palette[0].code=0;let fail=choose(v,&b,Limits::default()).unwrap_err();assert_eq!(fail.error,Error::MappingMismatch);assert_eq!(fail.original[0].palette[0].code,0);
        let mut v=group(&b,4,&keys);v[0].builtin_fingerprint=[0;32];let fail=choose(v,&b,Limits::default()).unwrap_err();assert_eq!(fail.error,Error::RegistryMismatch);
        let v=group(&b,4,&keys);let fail=choose(v,&b,Limits{max_retained_capacity:1,..Limits::default()}).unwrap_err();assert_eq!(fail.error,Error::BaselineBudget);assert_eq!(fail.original.len(),4);
        let v=group(&b,4,&keys);let fail=choose(v,&b,Limits{max_sections:MAX_SECTIONS+1,..Limits::default()}).unwrap_err();assert_eq!(fail.error,Error::Limits);
    }
    #[test]fn full_u16_global_identity_and_overflow_fallback(){
        let b=Builtins::new().unwrap();
        let build=|extra:bool|{
            let mut sections=Vec::with_capacity(32+usize::from(extra));
            for group in 0..16{
                let keys=(0..4096).map(|i|key(format!("probe:k{:05}",group*4096+i).as_bytes(),&[])).collect::<Vec<_>>();
                for repeat in 0..2{sections.push(section(&b,[(group*2+repeat)as i32*16,0,0],keys.clone(),repeat));}
            }
            if extra{sections.push(section(&b,[32*16,0,0],vec![key(b"probe:extra",&[])],0));}
            sections
        };
        let v=build(false);let s=choose(v,&b,Limits::default()).unwrap();
        let pool=s.store.shared().unwrap();assert_eq!(pool.global_count(),65_536);assert_eq!(pool.map_width_bytes(),2);
        // A global ordinal 65535 is a valid identity, not the builtin-code
        // unsupported sentinel. The final canonical key remains exact.
        let last=pool.section(31).unwrap().global_ordinal(4095).unwrap();assert_eq!(last,65_535);
        let state=pool.section(31).unwrap().state(4095).unwrap();assert_eq!(state.name(),"probe:k65535");assert_eq!(state.mapping(),Mapping::Unsupported);
        let v=build(true);let s=choose(v,&b,Limits::default()).unwrap();assert_eq!(s.report.choice,Choice::LocalGlobalLimit);assert_eq!(s.store.len(),33);assert_eq!(s.store.section(32).unwrap().at(0).unwrap().name(),"probe:extra");
    }
}
