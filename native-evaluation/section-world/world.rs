// SPDX-License-Identifier: Apache-2.0
//! Sparse typed section store experiment. No gameplay, generation, implicit
//! air for unknown chunks, eviction, synchronization or APK integration.
#[allow(dead_code)]
#[path="../mc-headless/rust-adapter/state_registry.rs"]
mod registry;
pub use registry::{StateId,BlockState,StateSection,SECTION_CELLS,SECTION_BYTES,STATE_COUNT,REGISTRY_VERSION};
// Isolated read-only borrow extension; no game or storage mutation semantics changed.
#[path="../section-view/view.rs"]
mod section_view;
pub use section_view::{SectionView,Neighborhood,Exposure,FACE_DIRS,exposure};
pub const MAX_SECTIONS:usize=4096;
const MAX_ORIGIN:i32=30_000_000; // same bound as MCSR v1
const HEADER:usize=12;
const VERSION:u8=1;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error { Coordinate, Origin, SectionBudget, DenseBudget, Duplicate, Missing,
    Allocation, Mcsr(&'static str), Length, Header, Checksum, Order, State, Tag, NonCanonical }
type R<T>=Result<T,Error>;
pub type Origin=[i32;3];

/// Returns section's aligned block origin, then x-fastest/z/y linear cell index.
pub fn locate(pos:[i32;3])->R<(Origin,usize)>{
    let mut o=[0;3];let mut local=[0usize;3];
    for i in 0..3{
        // Quotient *16 remains in i32 for all i32 input, but use checked_mul
        // explicitly and enforce the persistent format origin domain.
        let q=pos[i].div_euclid(16);
        o[i]=q.checked_mul(16).ok_or(Error::Coordinate)?;
        if !(-MAX_ORIGIN..=MAX_ORIGIN).contains(&o[i]){return Err(Error::Coordinate)}
        local[i]=pos[i].rem_euclid(16)as usize;
    }
    Ok((o,local[0]+16*local[2]+256*local[1]))
}
fn valid_origin(o:Origin)->bool{o.iter().all(|&v|(-MAX_ORIGIN..=MAX_ORIGIN).contains(&v)&&v.rem_euclid(16)==0)}
type Cells=[StateId;SECTION_CELLS];
fn boxed_fill(id:StateId)->R<Box<Cells>>{
    let mut v=Vec::new();v.try_reserve_exact(SECTION_CELLS).map_err(|_|Error::Allocation)?;
    v.resize(SECTION_CELLS,id);
    v.into_boxed_slice().try_into().map_err(|_|Error::Allocation)
}
enum Data { Uniform(StateId), Dense(Box<Cells>) }
impl Data{
    #[inline] fn get(&self,i:usize)->StateId{match self{Self::Uniform(v)=>*v,Self::Dense(c)=>c[i]}}
    fn uniform_value(&self)->Option<StateId>{
        match self{Self::Uniform(v)=>Some(*v),Self::Dense(c)=>c.iter().all(|&x|x==c[0]).then_some(c[0])}
    }
    fn dense(&self)->bool{matches!(self,Self::Dense(_))}
    fn from_ids(ids:&[StateId])->R<Self>{
        debug_assert_eq!(ids.len(),SECTION_CELLS);
        let first=ids[0];
        if ids.iter().all(|&x|x==first){return Ok(Self::Uniform(first))}
        let mut c=boxed_fill(first)?;c.copy_from_slice(ids);Ok(Self::Dense(c))
    }
    fn as_vec(&self)->R<Vec<StateId>>{
        let mut v=Vec::new();v.try_reserve_exact(SECTION_CELLS).map_err(|_|Error::Allocation)?;
        match self {Self::Uniform(x)=>v.resize(SECTION_CELLS,*x),Self::Dense(c)=>v.extend_from_slice(c.as_slice())}
        Ok(v)
    }
}
struct Slot { origin:Origin, data:Data }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Memory {
    pub sections:usize,pub dense_sections:usize,pub payload_bytes:usize,
    pub metadata_capacity_bytes:usize,pub peak_payload_bytes:usize,
    pub peak_resident_backing_bytes:usize,
}
/// Sorted Vec gives deterministic serialization and bounded, logarithmic lookup.
/// Insertion shifts small metadata slots; no background deleting/promoting.
pub struct SparseWorld {
    slots:Vec<Slot>,section_limit:usize,dense_limit:usize,dense_count:usize,
    revision:u64,peak_payload:usize,peak_backing:usize,
}
impl SparseWorld {
    pub fn new(limit:usize)->R<Self>{Self::with_limits(limit,limit)}
    pub fn with_limits(section_limit:usize,dense_limit:usize)->R<Self>{
        if section_limit>MAX_SECTIONS{return Err(Error::SectionBudget)}
        if dense_limit>section_limit{return Err(Error::DenseBudget)}
        Ok(Self{slots:Vec::new(),section_limit,dense_limit,dense_count:0,revision:1,peak_payload:0,peak_backing:0})
    }
    #[inline] fn slot(&self,o:Origin)->Result<usize,usize>{self.slots.binary_search_by_key(&o,|s|s.origin)}
    pub fn memory(&self)->Memory{
        Memory{sections:self.slots.len(),dense_sections:self.dense_count,
            payload_bytes:self.dense_count*SECTION_CELLS,
            metadata_capacity_bytes:self.slots.capacity()*size_of::<Slot>(),
            peak_payload_bytes:self.peak_payload,peak_resident_backing_bytes:self.peak_backing}
    }
    fn note_peak(&mut self){
        let m=self.memory();
        self.peak_payload=self.peak_payload.max(m.payload_bytes);
        self.peak_backing=self.peak_backing.max(m.payload_bytes+m.metadata_capacity_bytes);
    }
    pub fn revision(&self)->u64{self.revision}
    fn prepare_insert(&mut self,o:Origin,dense:bool)->R<usize>{
        if !valid_origin(o){return Err(Error::Origin)}
        let at=match self.slot(o){Ok(_)=>return Err(Error::Duplicate),Err(at)=>at};
        if self.slots.len()>=self.section_limit{return Err(Error::SectionBudget)}
        if dense&&self.dense_count>=self.dense_limit{return Err(Error::DenseBudget)}
        // Bound metadata growth to configured budget (Rust capacity reported
        // exactly by Vec). Reserve before inserting; no logical mutation.
        if self.slots.len()==self.slots.capacity(){
            let target=self.slots.capacity().saturating_mul(2).max(4).min(self.section_limit);
            self.slots.try_reserve_exact(target-self.slots.len()).map_err(|_|Error::Allocation)?;
            self.note_peak();
        }
        Ok(at)
    }
    fn insert_at(&mut self,at:usize,origin:Origin,data:Data){
        self.dense_count+=usize::from(data.dense());
        self.slots.insert(at,Slot{origin,data});
        self.revision=self.revision.wrapping_add(1);
        self.note_peak();
    }
    /// Explicitly create a known uniform section. Never overwrite a duplicate.
    pub fn insert_uniform(&mut self,o:Origin,id:StateId)->R<()>{
        let at=self.prepare_insert(o,false)?;self.insert_at(at,o,Data::Uniform(id));Ok(())
    }
    /// None is an absent/unloaded section, not the air StateId.
    #[inline] pub fn get(&self,pos:[i32;3])->R<Option<StateId>>{
        let (o,i)=locate(pos)?;
        Ok(self.slot(o).ok().map(|at|self.slots[at].data.get(i)))
    }
    /// Never create or evict a section implicitly. No-op updates allocate
    /// nothing and succeed even when dense budget is exhausted.
    #[inline] pub fn set(&mut self,pos:[i32;3],id:StateId)->R<bool>{
        let (o,i)=locate(pos)?;let at=self.slot(o).map_err(|_|Error::Missing)?;
        match &mut self.slots[at].data{
            Data::Dense(c)=>{if c[i]==id{return Ok(false)}c[i]=id;}
            Data::Uniform(old)=>{
                if *old==id{return Ok(false)}
                if self.dense_count>=self.dense_limit{return Err(Error::DenseBudget)}
                let mut c=boxed_fill(*old)?;c[i]=id;
                self.slots[at].data=Data::Dense(c);self.dense_count+=1;self.note_peak();
            }
        }
        self.revision=self.revision.wrapping_add(1);Ok(true)
    }
    /// Only explicit cold compaction scans the full section. Nothing is removed;
    /// semantic revision does not change and loaded Air remains distinct.
    pub fn compact_uniform(&mut self,o:Origin)->R<bool>{
        if !valid_origin(o){return Err(Error::Origin)}
        let at=self.slot(o).map_err(|_|Error::Missing)?;
        if !self.slots[at].data.dense(){return Ok(false)}
        let Some(id)=self.slots[at].data.uniform_value()else{return Ok(false)};
        self.slots[at].data=Data::Uniform(id);self.dense_count-=1;Ok(true)
    }
    /// Exact checked MCSR v1 import using the one canonical registry reader.
    /// Duplicate origins always reject, even identical bytes.
    pub fn import_mcsr(&mut self,bytes:&[u8])->R<()>{
        let section=StateSection::load(bytes).map_err(Error::Mcsr)?;
        let o=section.origin();
        let ids=section.cells();
        let dense=!ids.iter().all(|&x|x==ids[0]);
        let at=self.prepare_insert(o,dense)?;
        let data=Data::from_ids(ids)?;
        self.insert_at(at,o,data);Ok(())
    }
    /// Exact MCSR export for resident sections only; no filesystem operations.
    pub fn export_mcsr(&self,o:Origin)->R<Vec<u8>>{
        if !valid_origin(o){return Err(Error::Origin)}
        let at=self.slot(o).map_err(|_|Error::Missing)?;
        let ids=self.slots[at].data.as_vec()?;
        let section=StateSection::new(o,ids).map_err(Error::Mcsr)?;
        Ok(section.save())
    }
    /// MCSW v1, canonical logical snapshot, sorted section origins. Uniform
    /// records are one byte even if a logically uniform section was left dense.
    /// No persisted cache/revision or allocator metadata.
    pub fn save(&self)->R<Vec<u8>>{
        let mut n=HEADER+4;
        for s in &self.slots{n+=13+if s.data.uniform_value().is_some(){1}else{SECTION_CELLS}}
        let mut out=Vec::new();out.try_reserve_exact(n).map_err(|_|Error::Allocation)?;
        out.extend_from_slice(b"MCSW");out.extend_from_slice(&[VERSION,REGISTRY_VERSION,0,0]);
        out.extend_from_slice(&(self.slots.len() as u32).to_le_bytes());
        for s in &self.slots{
            for x in s.origin{out.extend_from_slice(&x.to_le_bytes());}
            if let Some(id)=s.data.uniform_value(){out.push(0);out.push(id.byte());}
            else if let Data::Dense(c)=&s.data{out.push(1);out.extend(c.iter().map(|id|id.byte()));}
            else{unreachable!()}
        }
        let crc=crc32(&out);out.extend_from_slice(&crc.to_le_bytes());Ok(out)
    }
    /// Validate header/count/total length/CRC/order/origins/IDs/both budgets.
    /// Return a new World only when complete; failed loads do not touch callers' world.
    pub fn load(bytes:&[u8],section_limit:usize,dense_limit:usize)->R<Self>{
        let mut w=Self::with_limits(section_limit,dense_limit)?;
        if bytes.len()<HEADER+4||bytes.len()>HEADER+4+MAX_SECTIONS*(13+SECTION_CELLS){return Err(Error::Length)}
        if bytes[..8]!=[b'M',b'C',b'S',b'W',VERSION,REGISTRY_VERSION,0,0]{return Err(Error::Header)}
        let count=u32::from_le_bytes(bytes[8..12].try_into().unwrap())as usize;
        if count>section_limit{return Err(Error::SectionBudget)}
        if bytes.len()<HEADER+4+count*14||bytes.len()>HEADER+4+count*(13+SECTION_CELLS){return Err(Error::Length)}
        let end=bytes.len()-4;
        if crc32(&bytes[..end])!=u32::from_le_bytes(bytes[end..].try_into().unwrap()){return Err(Error::Checksum)}
        // First pass checks all records without allocation.
        let mut cursor=HEADER;let mut last=None;let mut dense=0;
        for _ in 0..count{
            let(o,tag,payload)=record(bytes,end,&mut cursor)?;
            if last.is_some_and(|p|o<=p){return Err(Error::Order)}
            last=Some(o);
            if tag==1{
                if payload.iter().all(|&x|x==payload[0]){return Err(Error::NonCanonical)}
                dense+=1;if dense>dense_limit{return Err(Error::DenseBudget)}
            }
            if payload.iter().any(|&x|StateId::from_byte(x).is_none()){return Err(Error::State)}
        }
        if cursor!=end{return Err(Error::Length)}
        w.slots.try_reserve_exact(count).map_err(|_|Error::Allocation)?;
        w.note_peak();cursor=HEADER;
        for _ in 0..count{
            let(o,tag,payload)=record(bytes,end,&mut cursor)?;
            let first=StateId::from_byte(payload[0]).ok_or(Error::State)?;
            let data=if tag==0{Data::Uniform(first)}else{
                let mut c=boxed_fill(first)?;
                for(i,&raw)in payload.iter().enumerate(){c[i]=StateId::from_byte(raw).ok_or(Error::State)?;}
                Data::Dense(c)
            };
            w.insert_at(w.slots.len(),o,data);
        }
        w.revision=1;Ok(w)
    }
}
fn record<'a>(bytes:&'a [u8],end:usize,cursor:&mut usize)->R<(Origin,u8,&'a [u8])>{
    if end.saturating_sub(*cursor)<13{return Err(Error::Length)}
    let mut o=[0;3];
    for (i,v) in o.iter_mut().enumerate(){let p=*cursor+4*i;*v=i32::from_le_bytes(bytes[p..p+4].try_into().unwrap());}
    if !valid_origin(o){return Err(Error::Origin)}
    let tag=bytes[*cursor+12];*cursor+=13;
    let n=match tag{0=>1,1=>SECTION_CELLS,_=>return Err(Error::Tag)};
    if end.saturating_sub(*cursor)<n{return Err(Error::Length)}
    let payload=&bytes[*cursor..*cursor+n];*cursor+=n;Ok((o,tag,payload))
}
fn crc32(bytes:&[u8])->u32{
    let mut s=!0u32;
    for &b in bytes{s^=u32::from(b);for _ in 0..8{s=(s>>1)^(0xedb8_8320&0u32.wrapping_sub(s&1));}}
    !s
}
