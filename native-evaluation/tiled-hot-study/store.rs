//! Bounded storage-only experiment: uniform interned tiles with exact safe
//! page indices and copy-on-write on first differing edit. No actual owner,
//! game, renderer, async I/O, implicit compaction or APK changes.
#[allow(dead_code)]#[path="../cold-section-codec/codec.rs"]pub mod codec;
pub use codec::registry::Registry;
use codec::{ColdSection,DecodePath,CELLS,HEADER};
pub const DENSE_BYTES:usize=CELLS*2;
pub const MAX_SECTIONS:usize=4096;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{Shape,Bounds,Foreign,Unknown,Budget,Revision,Codec}
pub type R<T>=Result<T,Error>;
#[derive(Clone,Copy)]pub struct Code<'r>{registry:&'r Registry,raw:u16}
impl<'r> Code<'r>{
    pub fn new(registry:&'r Registry,raw:u16)->R<Self>{registry.from_raw(raw).ok_or(Error::Unknown)?;Ok(Self{registry,raw})}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Limits{
    pub max_payload_bytes:usize,pub max_metadata_bytes:usize,pub max_pages:usize,pub max_intern_entries:usize,
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct Stats{
    pub changes:u64,pub noops:u64,pub copies:u64,pub copied_bytes:u64,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Memory{
    pub payload_bytes:usize,pub metadata_bytes:usize,pub peak_payload_bytes:usize,
    pub pages:usize,pub intern_entries:usize,pub source_decode_scratch_bytes:usize,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Stamp{pub origin:[i32;3],pub revision:u64,pub dirty:bool}
fn checked_sources(reg:&Registry,sources:&[ColdSection])->R<()>{
    if sources.is_empty()||sources.len()>MAX_SECTIONS{return Err(Error::Shape)}
    let mut prev=None;
    for s in sources{
        if s.fingerprint()!=reg.fingerprint(){return Err(Error::Foreign)}
        let o=s.origin();if prev.is_some_and(|p|p>=o){return Err(Error::Shape)}prev=Some(o)
    }Ok(())
}
fn uniform_raw(source:&ColdSection)->Option<u16>{
    // Input is already immutable and fully validated ColdSection, not an
    // untrusted raw byte array. Width0 canonical contains a single code.
    (source.width()==0).then(||u16::from_le_bytes(source.bytes()[HEADER..HEADER+2].try_into().unwrap()))
}
fn tick(s:&mut u64){*s=s.saturating_add(1)}
fn changed(stats:&mut Stats,copied:usize){
    tick(&mut stats.changes);if copied!=0{tick(&mut stats.copies);stats.copied_bytes=stats.copied_bytes.saturating_add(copied as u64);}
}
fn bind<'r>(reg:&'r Registry,code:Code<'r>)->R<u16>{
    if !std::ptr::eq(reg,code.registry){return Err(Error::Foreign)}Ok(code.raw)
}
/// Baseline same canonical typed u16 cells, whole-section uniform optional.
/// Shape is immutable fixed batch, not a residency world.
enum WholeCells{Uniform(u16),Dense(Box<[u16;CELLS]>)}
struct WholeSection{origin:[i32;3],revision:u64,dirty:bool,cells:WholeCells}
pub struct Whole<'r,const UNIFORM:bool>{registry:&'r Registry,sections:Vec<WholeSection>,limit:Limits,dense:usize,peak:usize,stats:Stats}
impl<'r,const U:bool> Whole<'r,U>{
    pub fn load(reg:&'r Registry,sources:&[ColdSection],limit:Limits)->R<Self>{
        checked_sources(reg,sources)?;
        if limit.max_payload_bytes>sources.len()*DENSE_BYTES||limit.max_metadata_bytes<sources.len()*size_of::<WholeSection>(){return Err(Error::Budget)}
        let sections=Vec::with_capacity(sources.len());
        let mut w=Self{registry:reg,sections,limit,dense:0,peak:0,stats:Stats::default()};
        for s in sources{
            let cells=if U&&s.width()==0{WholeCells::Uniform(uniform_raw(s).unwrap())}
            else{
                w.reserve()?;let mut data=Box::new([0;CELLS]);s.decode_into(reg,&mut data,DecodePath::Adaptive).map_err(|_|Error::Codec)?;
                w.dense+=1;w.peak=w.peak.max(w.dense*DENSE_BYTES);WholeCells::Dense(data)
            };
            w.sections.push(WholeSection{origin:s.origin(),revision:0,dirty:false,cells});
        }Ok(w)
    }
    fn reserve(&self)->R<()>{
        if (self.dense+1)*DENSE_BYTES>self.limit.max_payload_bytes{return Err(Error::Budget)}Ok(())
    }
    #[inline]pub fn get(&self,section:usize,i:usize)->Option<u16>{
        if i>=CELLS{return None}let s=self.sections.get(section)?;
        Some(match &s.cells{WholeCells::Uniform(raw)=>*raw,WholeCells::Dense(a)=>a[i]})
    }
    pub fn stamp(&self,s:usize)->Option<Stamp>{let x=self.sections.get(s)?;Some(Stamp{origin:x.origin,revision:x.revision,dirty:x.dirty})}
    pub fn edit(&mut self,s:usize,i:usize,code:Code<'r>)->R<bool>{
        let value=bind(self.registry,code)?;let old=self.get(s,i).ok_or(Error::Bounds)?;
        if old==value{tick(&mut self.stats.noops);return Ok(false)}
        let rev=self.sections[s].revision.checked_add(1).ok_or(Error::Revision)?;
        let mut copied=0;
        match self.sections[s].cells{
            WholeCells::Uniform(raw)=>{
                self.reserve()?;let mut data=Box::new([raw;CELLS]);data[i]=value;self.sections[s].cells=WholeCells::Dense(data);
                self.dense+=1;self.peak=self.peak.max(self.dense*DENSE_BYTES);copied=DENSE_BYTES;
            },
            WholeCells::Dense(ref mut a)=>a[i]=value,
        }
        self.sections[s].revision=rev;self.sections[s].dirty=true;changed(&mut self.stats,copied);Ok(true)
    }
    pub fn copy_into(&self,s:usize,out:&mut[u16;CELLS])->R<()>{
        let s=self.sections.get(s).ok_or(Error::Bounds)?;
        match &s.cells{WholeCells::Uniform(raw)=>out.fill(*raw),WholeCells::Dense(data)=>out.copy_from_slice(&**data)}Ok(())
    }
    pub fn memory(&self)->Memory{Memory{payload_bytes:self.dense*DENSE_BYTES,
        metadata_bytes:self.sections.capacity()*size_of::<WholeSection>(),peak_payload_bytes:self.peak,pages:self.dense,intern_entries:0,source_decode_scratch_bytes:0}}
    pub fn stats(&self)->Stats{self.stats}
}
/// A truly canonical dense baseline uses no representation tag in read
/// path. Equal validated typed source and exact mutation/revision rules.
struct DenseSection{origin:[i32;3],revision:u64,dirty:bool,data:Box<[u16;CELLS]>}
pub struct Dense<'r>{registry:&'r Registry,sections:Vec<DenseSection>,stats:Stats}
impl<'r> Dense<'r>{
    pub fn load(reg:&'r Registry,sources:&[ColdSection],limit:Limits)->R<Self>{
        checked_sources(reg,sources)?;
        if sources.len()*DENSE_BYTES>limit.max_payload_bytes||sources.len()*size_of::<DenseSection>()>limit.max_metadata_bytes{return Err(Error::Budget)}
        let mut sections=Vec::with_capacity(sources.len());
        for s in sources{let mut data=Box::new([0;CELLS]);s.decode_into(reg,&mut data,DecodePath::Adaptive).map_err(|_|Error::Codec)?;
            sections.push(DenseSection{origin:s.origin(),revision:0,dirty:false,data})}
        Ok(Self{registry:reg,sections,stats:Stats::default()})
    }
    #[inline]pub fn get(&self,s:usize,i:usize)->Option<u16>{self.sections.get(s)?.data.get(i).copied()}
    pub fn stamp(&self,s:usize)->Option<Stamp>{let x=self.sections.get(s)?;Some(Stamp{origin:x.origin,revision:x.revision,dirty:x.dirty})}
    pub fn edit(&mut self,s:usize,i:usize,code:Code<'r>)->R<bool>{
        let value=bind(self.registry,code)?;
        let section=self.sections.get_mut(s).ok_or(Error::Bounds)?;let a=section.data.get_mut(i).ok_or(Error::Bounds)?;
        if *a==value{tick(&mut self.stats.noops);return Ok(false)}
        let rev=section.revision.checked_add(1).ok_or(Error::Revision)?;
        *a=value;section.revision=rev;section.dirty=true;changed(&mut self.stats,0);Ok(true)
    }
    pub fn copy_into(&self,s:usize,out:&mut[u16;CELLS])->R<()>{
        out.copy_from_slice(&*self.sections.get(s).ok_or(Error::Bounds)?.data);Ok(())
    }
    pub fn memory(&self)->Memory{let n=self.sections.len();Memory{payload_bytes:n*DENSE_BYTES,
        metadata_bytes:self.sections.capacity()*size_of::<DenseSection>(),peak_payload_bytes:n*DENSE_BYTES,pages:n,intern_entries:0,source_decode_scratch_bytes:0}}
    pub fn stats(&self)->Stats{self.stats}
}
struct TileSection<const N:usize>{origin:[i32;3],revision:u64,dirty:bool,pages:[u32;N]}
struct Page<const P:usize>{cells:Box<[u16;P]>,refs:u32,intern:Option<u16>}
#[derive(Clone,Copy)]struct Intern{raw:u16,page:u32}
/// P=tile size, N=tiles per section; P*N=4096 and powers of two.
/// All pages have the same storage shape, so scalar read does not branch
/// on uniform/dense representation. One extra bounded page lookup.
/// A single fixed batch owns its pages, no cross-instance sharing or
/// raw pointers; exact input registry and stable source ordinal.
pub struct Tiles<'r,const P:usize,const N:usize>{
    registry:&'r Registry,sections:Vec<TileSection<N>>,pages:Vec<Page<P>>,intern:Vec<Intern>,
    limit:Limits,metadata:usize,peak:usize,stats:Stats,
}
impl<'r,const P:usize,const N:usize> Tiles<'r,P,N>{
    pub fn load(reg:&'r Registry,sources:&[ColdSection],limit:Limits)->R<Self>{
        checked_sources(reg,sources)?;
        if P<64||P>CELLS||!P.is_power_of_two()||P.checked_mul(N)!=Some(CELLS){return Err(Error::Shape)}
        let max=sources.len()*N;
        if limit.max_pages==0||limit.max_pages>max||limit.max_intern_entries>limit.max_pages||
            limit.max_payload_bytes>sources.len()*DENSE_BYTES{return Err(Error::Budget)}
        let meta=sources.len()*size_of::<TileSection<N>>()+limit.max_pages*size_of::<Page<P>>()+limit.max_intern_entries*size_of::<Intern>();
        if meta>limit.max_metadata_bytes{return Err(Error::Budget)}
        let mut s=Self{registry:reg,sections:Vec::with_capacity(sources.len()),pages:Vec::with_capacity(limit.max_pages),
            intern:Vec::with_capacity(limit.max_intern_entries),limit,metadata:meta,peak:0,stats:Stats::default()};
        // Count actual retained Vec capacities (metadata backing only).
        s.metadata=s.sections.capacity()*size_of::<TileSection<N>>()+s.pages.capacity()*size_of::<Page<P>>()+s.intern.capacity()*size_of::<Intern>();
        if s.metadata>limit.max_metadata_bytes{return Err(Error::Budget)}
        for source in sources{
            let mut pages=[0u32;N];
            if let Some(raw)=uniform_raw(source){
                for page in &mut pages{*page=s.intern_page(raw)?}
            }else{
                // Fixed caller-local decode scratch, not retained.
                let mut data=[0u16;CELLS];source.decode_into(reg,&mut data,DecodePath::Adaptive).map_err(|_|Error::Codec)?;
                for (slot,cells) in pages.iter_mut().zip(data.chunks_exact(P)){
                    let first=cells[0];
                    *slot=if cells.iter().all(|&v|v==first){s.intern_page(first)?}
                    else{s.new_page(BoxInput::Slice(cells.try_into().expect("P cells")),None)?};
                }
            }
            s.sections.push(TileSection{origin:source.origin(),revision:0,dirty:false,pages});
        }Ok(s)
    }
    fn reserve_page(&self)->R<()>{
        let n=self.pages.len()+1;
        if n>self.limit.max_pages||n*P*2>self.limit.max_payload_bytes{return Err(Error::Budget)}
        Ok(())
    }
    fn new_page(&mut self,input:BoxInput<'_,P>,intern:Option<u16>)->R<u32>{
        self.reserve_page()?;
        let cells=match input{BoxInput::Uniform(raw)=>Box::new([raw;P]),BoxInput::Slice(a)=>Box::new(*a)};
        Ok(self.publish_page(cells,intern))
    }
    // Only called after cap preflight; pages Vec fixed maximum capacity.
    fn publish_page(&mut self,cells:Box<[u16;P]>,intern:Option<u16>)->u32{
        let i=self.pages.len();debug_assert!(i<self.limit.max_pages&&i<self.pages.capacity());
        self.pages.push(Page{cells,refs:1,intern});self.peak=self.peak.max(self.pages.len()*P*2);i as u32
    }
    fn intern_page(&mut self,raw:u16)->R<u32>{
        match self.intern.binary_search_by_key(&raw,|x|x.raw){
            Ok(i)=>{
                let p=self.intern[i].page;self.pages[p as usize].refs=self.pages[p as usize].refs.checked_add(1).ok_or(Error::Budget)?;Ok(p)
            },
            Err(i)=>{
                // Exhausted intern metadata: allocate a unique page if
                // total page/byte budgets allow. No table growth.
                let share=self.intern.len()<self.limit.max_intern_entries;
                let p=self.new_page(BoxInput::Uniform(raw),share.then_some(raw))?;
                if share{self.intern.insert(i,Intern{raw,page:p})}Ok(p)
            }
        }
    }
    #[inline]pub fn get(&self,s:usize,i:usize)->Option<u16>{
        if i>=CELLS{return None}
        let section=self.sections.get(s)?;
        let page=section.pages[i/P]as usize;
        Some(self.pages[page].cells[i%P])
    }
    pub fn stamp(&self,s:usize)->Option<Stamp>{let x=self.sections.get(s)?;Some(Stamp{origin:x.origin,revision:x.revision,dirty:x.dirty})}
    pub fn edit(&mut self,s:usize,i:usize,code:Code<'r>)->R<bool>{
        let value=bind(self.registry,code)?;let old=self.get(s,i).ok_or(Error::Bounds)?;
        if old==value{tick(&mut self.stats.noops);return Ok(false)}
        let rev=self.sections[s].revision.checked_add(1).ok_or(Error::Revision)?;
        let pi=self.sections[s].pages[i/P]as usize;let off=i%P;
        let copied=if self.pages[pi].refs>1{
            // All fallible checks before allocation and publication.
            // Old shared page retains >=1 ref; page count only grows.
            self.reserve_page()?;
            let mut page=Box::new(*self.pages[pi].cells);page[off]=value;
            let new=self.publish_page(page,None);
            self.pages[pi].refs-=1;self.sections[s].pages[i/P]=new;P*2
        }else{
            if let Some(raw)=self.pages[pi].intern.take(){
                let j=self.intern.binary_search_by_key(&raw,|x|x.raw).expect("exact intern entry");
                debug_assert_eq!(self.intern[j].page,pi as u32);self.intern.remove(j);
            }
            self.pages[pi].cells[off]=value;0
        };
        self.sections[s].revision=rev;self.sections[s].dirty=true;changed(&mut self.stats,copied);Ok(true)
    }
    pub fn copy_into(&self,s:usize,out:&mut[u16;CELLS])->R<()>{
        let section=self.sections.get(s).ok_or(Error::Bounds)?;
        for(dest,&p)in out.chunks_exact_mut(P).zip(&section.pages){dest.copy_from_slice(&*self.pages[p as usize].cells)}Ok(())
    }
    pub fn memory(&self)->Memory{Memory{payload_bytes:self.pages.len()*P*2,metadata_bytes:self.metadata,peak_payload_bytes:self.peak,
        pages:self.pages.len(),intern_entries:self.intern.len(),source_decode_scratch_bytes:DENSE_BYTES}}
    pub fn stats(&self)->Stats{self.stats}
}
enum BoxInput<'a,const P:usize>{Uniform(u16),Slice(&'a [u16;P])}
#[cfg(test)]#[path="tests.rs"]mod tests;
