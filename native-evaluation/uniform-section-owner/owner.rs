//! Optional memory-pressure typed resident owner. Reuses the exact current
//! dense owner's registry, checked MCC1 codec and metadata planner. Single
//! Y layer. No dense owner changes, renderer, APK, disk or implied durability.
#[allow(dead_code)]#[path="../section-payload-owner/owner.rs"]pub mod dense;
pub use dense::{Registry,StateId,Key,Stamp,Entry,Limits,Error,Request,CELLS,HOT_BYTES};
pub use dense::{codec,residency};
use codec::{ColdSection,DecodePath,HEADER,MAX_BYTES};
use residency::{Window,Plan,LoadAck,MAX_COORD,MAX_RADIUS};
const UNIFORM_BYTES:usize=HEADER+2+4;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum CellsView<'a>{Uniform(u16),Dense(&'a [u16;CELLS])}
impl CellsView<'_>{
    #[inline]pub fn get(self,i:usize)->Option<u16>{
        if i>=CELLS{return None}
        Some(match self{Self::Uniform(raw)=>raw,Self::Dense(data)=>data[i]})
    }
    #[inline]pub fn copy_into(self,out:&mut [u16;CELLS]){
        match self{Self::Uniform(raw)=>out.fill(raw),Self::Dense(data)=>out.copy_from_slice(data)}
    }
}
enum Cells{Uniform(u16),Dense(Box<[u16;CELLS]>)}
impl Cells{
    #[inline]fn view(&self)->CellsView<'_>{match self{Self::Uniform(raw)=>CellsView::Uniform(*raw),Self::Dense(data)=>CellsView::Dense(data)}}
    fn is_dense(&self)->bool{matches!(self,Self::Dense(_))}
}
struct Hot{key:Key,cells:Cells}
struct Pending{plan:Plan,staged:Vec<Option<Hot>>,count:usize,dense_count:usize,dense_limit:usize}
impl Pending{fn id(&self)->Request{Request{window:self.plan.window(),request:self.plan.request()}}}
pub struct View<'a>{pub stamp:Stamp,pub origin:[i32;3],pub fingerprint:[u8;32],pub cells:CellsView<'a>}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Memory{
    pub resident_count:usize,pub resident_dense_count:usize,pub staged_count:usize,pub staged_dense_count:usize,
    pub resident_payload_bytes:usize,pub staged_payload_bytes:usize,pub peak_retained_payload_bytes:usize,
    pub peak_reserved_payload_bytes:usize,pub peak_reserved_payloads:usize,
    pub peak_plan_reserved_bytes:usize,pub peak_plan_reserved_payloads:usize,
    pub metadata_backing_bytes:usize,pub peak_commit_scratch_metadata_bytes:usize,pub limits:Limits,
}
/// Exact narrow borrowed specialization of existing canonical MCC1 width0
/// parser. Same file format/header/fingerprint/coordinate/CRC/code rules;
/// accepts only one sorted-used palette entry and zero packed bytes.
/// No heap allocation or dense array (nor retained source byte copy).
fn parse_uniform(reg:&Registry,b:&[u8])->Result<([i32;3],u16),codec::Error>{
    use codec::Error::*;
    if b.len()<HEADER+4||b.len()>MAX_BYTES{return Err(Length)}
    if &b[..6]!=b"MCC1\x01\x02"||b[7]!=0||b[54..56]!=[0,0]{return Err(Header)}
    if b[6]!=0||b[52..54]!=[1,0]{return Err(NonCanonical)}
    if b.len()!=UNIFORM_BYTES{return Err(Length)}
    if b[8..40]!=reg.fingerprint(){return Err(RegistryMismatch)}
    let origin=std::array::from_fn(|i|i32::from_le_bytes(b[40+i*4..44+i*4].try_into().unwrap()));
    if !origin.iter().all(|&x|(-30_000_000..=30_000_000).contains(&x)&&x%16==0){return Err(Origin)}
    if codec::crc32(&b[..UNIFORM_BYTES-4])!=u32::from_le_bytes(b[UNIFORM_BYTES-4..].try_into().unwrap()){return Err(Checksum)}
    let raw=u16::from_le_bytes(b[HEADER..HEADER+2].try_into().unwrap());
    if reg.from_raw(raw).is_none(){return Err(UnknownCode)}
    Ok((origin,raw))
}
/// Existing exact canonical wire form, without materializing a 4096-cell
/// array. Validate with the same ColdSection parser before returning.
fn encode_uniform(reg:&Registry,origin:[i32;3],raw:u16)->Result<ColdSection,codec::Error>{
    let mut b=[0u8;UNIFORM_BYTES];
    b[..8].copy_from_slice(b"MCC1\x01\x02\x00\x00");
    b[8..40].copy_from_slice(&reg.fingerprint());
    for(i,x)in origin.into_iter().enumerate(){b[40+i*4..44+i*4].copy_from_slice(&x.to_le_bytes())}
    b[52..54].copy_from_slice(&1u16.to_le_bytes());b[HEADER..HEADER+2].copy_from_slice(&raw.to_le_bytes());
    let crc=codec::crc32(&b[..UNIFORM_BYTES-4]);b[UNIFORM_BYTES-4..].copy_from_slice(&crc.to_le_bytes());
    ColdSection::parse(reg,&b)
}
pub struct UniformOwner<'r,const S:bool>{
    registry:&'r Registry,window:Window<S>,radius:u8,side:i32,layer:i32,hot:Vec<Option<Hot>>,
    resident_count:usize,resident_dense:usize,pending:Option<Pending>,limits:Limits,
    peak_retained:usize,peak_reserved:usize,peak_reserved_count:usize,
    peak_plan_reserved:usize,peak_plan_count:usize,peak_commit_scratch:usize,
}
impl<'r,const S:bool> UniformOwner<'r,S>{
    pub fn new(registry:&'r Registry,radius:u8,layer:i32,limits:Limits)->Result<Self,Error>{
        if radius>MAX_RADIUS||!(-MAX_COORD..=MAX_COORD).contains(&layer){return Err(Error::Coordinate)}
        let side=i32::from(radius)*2+1;let area=(side*side)as usize;
        // A zero byte cap is valid for uniform-only read-only use. Any
        // dense staging, promotion or snapshot that cannot fit is refused.
        if limits.max_owned_payloads<area||limits.max_owned_payloads>2*area+1||
           limits.max_owned_payload_bytes>2*area*HOT_BYTES+MAX_BYTES{return Err(Error::Budget)}
        Ok(Self{registry,window:Window::<S>::new(radius,layer)?,radius,side,layer,
            hot:(0..area).map(|_|None).collect(),resident_count:0,resident_dense:0,pending:None,limits,
            peak_retained:0,peak_reserved:0,peak_reserved_count:0,peak_plan_reserved:0,peak_plan_count:0,peak_commit_scratch:0})
    }
    pub fn center(&self)->Option<Key>{self.window.center()}
    pub fn epoch(&self)->u64{self.window.epoch()}
    pub fn entry(&self,k:Key)->Option<Entry>{self.window.entry(k)}
    pub fn pending_request(&self)->Option<Request>{self.pending.as_ref().map(Pending::id)}
    pub fn pending_dense_limit(&self)->Option<usize>{self.pending.as_ref().map(|p|p.dense_limit)}
    fn idx(&self,k:Key)->usize{(k.x.rem_euclid(self.side)*self.side+k.z.rem_euclid(self.side))as usize}
    fn origin(&self,k:Key)->[i32;3]{[k.x*16,self.layer*16,k.z*16]}
    fn staged_count(&self)->usize{self.pending.as_ref().map(|p|p.count).unwrap_or(0)}
    fn staged_dense(&self)->usize{self.pending.as_ref().map(|p|p.dense_count).unwrap_or(0)}
    fn retained_count(&self)->usize{self.resident_count+self.staged_count()}
    fn retained_bytes(&self)->usize{(self.resident_dense+self.staged_dense())*HOT_BYTES}
    fn within(&self,count:usize,bytes:usize)->Result<(),Error>{
        if count>self.limits.max_owned_payloads||bytes>self.limits.max_owned_payload_bytes{Err(Error::Budget)}else{Ok(())}
    }
    fn reserve(&mut self,extra_count:usize,extra_bytes:usize)->Result<(),Error>{
        let n=self.retained_count().checked_add(extra_count).ok_or(Error::Budget)?;
        let b=self.retained_bytes().checked_add(extra_bytes).ok_or(Error::Budget)?;
        self.within(n,b)?;self.peak_reserved=self.peak_reserved.max(b);self.peak_reserved_count=self.peak_reserved_count.max(n);Ok(())
    }
    fn note_retained(&mut self){self.peak_retained=self.peak_retained.max(self.retained_bytes())}
    pub fn memory(&self)->Memory{
        let p=self.pending.as_ref().map(|p|p.plan.capacity_bytes()+p.staged.capacity()*size_of::<Option<Hot>>()).unwrap_or(0);
        Memory{resident_count:self.resident_count,resident_dense_count:self.resident_dense,staged_count:self.staged_count(),staged_dense_count:self.staged_dense(),
            resident_payload_bytes:self.resident_dense*HOT_BYTES,staged_payload_bytes:self.staged_dense()*HOT_BYTES,peak_retained_payload_bytes:self.peak_retained,
            peak_reserved_payload_bytes:self.peak_reserved,peak_reserved_payloads:self.peak_reserved_count,peak_plan_reserved_bytes:self.peak_plan_reserved,
            peak_plan_reserved_payloads:self.peak_plan_count,metadata_backing_bytes:self.window.capacity_bytes()+self.hot.capacity()*size_of::<Option<Hot>>()+p,
            peak_commit_scratch_metadata_bytes:self.peak_commit_scratch,limits:self.limits}
    }
    /// Pure incoming count useful for a conservative declaration. Exact
    /// enter keys are returned by incoming() only after successful plan.
    pub fn incoming_count(&self,target:Key)->Result<usize,Error>{
        let r=i32::from(self.radius);let bound=MAX_COORD-r;
        if !(-bound..=bound).contains(&target.x)||!(-bound..=bound).contains(&target.z){return Err(Error::Coordinate)}
        let side=self.side as u32;let area=(side*side)as usize;
        let Some(c)=self.center()else{return Ok(area)};
        let dx=c.x.abs_diff(target.x);let dz=c.z.abs_diff(target.z);
        if dx>=side||dz>=side{return Ok(area)}
        Ok(area-((side-dx)*(side-dz))as usize)
    }
    /// MCC1-only loading. Caller declares an upper bound on incoming
    /// nonuniform (width!=0) sections, not an authorization or trust of
    /// contents. Checked against exact enter count and actual stages.
    /// Conservative declaration of incoming_count works; tighter validated
    /// source index can allow a move under a lower byte cap. If declaration
    /// is too low, stage invalidates the entire pending request and leaves
    /// old resident intact; caller may prepare a new valid declaration.
    /// Entire old resident + future dense + one worst codec temp preflight;
    /// successful prepare discards prior pending bytes before staging anew.
    pub fn begin_move(&mut self,target:Key,max_incoming_dense:usize)->Result<Request,Error>{
        let n=self.incoming_count(target)?;
        if max_incoming_dense>n{return Err(Error::Budget)}
        let extra=usize::from(max_incoming_dense!=0);
        let count=self.resident_count+n+extra;
        let bytes=(self.resident_dense+max_incoming_dense)*HOT_BYTES+extra*MAX_BYTES;
        self.within(count,bytes)?;
        let plan=self.window.prepare(target)?;
        debug_assert_eq!(plan.enter().len(),n);self.pending=None;
        self.peak_plan_reserved=self.peak_plan_reserved.max(bytes);self.peak_plan_count=self.peak_plan_count.max(count);
        let id=Request{window:plan.window(),request:plan.request()};
        self.pending=Some(Pending{plan,staged:(0..n).map(|_|None).collect(),count:0,dense_count:0,dense_limit:max_incoming_dense});Ok(id)
    }
    fn pending(&self,req:Request)->Result<&Pending,Error>{self.pending.as_ref().filter(|p|p.id()==req).ok_or(Error::Stale)}
    pub fn incoming(&self,req:Request)->Result<&[Key],Error>{Ok(self.pending(req)?.plan.enter())}
    pub fn cancel(&mut self,req:Request)->Result<(),Error>{self.pending(req)?;self.pending=None;Ok(())}
    pub fn stage(&mut self,req:Request,key:Key,bytes:&[u8])->Result<(),Error>{
        let p=self.pending(req)?;
        let i=p.plan.enter().binary_search(&key).map_err(|_|Error::WrongOrigin)?;
        if p.staged[i].is_some(){return Err(Error::Duplicate)}
        let expected=self.origin(key);
        let cells=if bytes.get(6)==Some(&0){
            let (origin,raw)=parse_uniform(self.registry,bytes)?;
            if origin!=expected{return Err(Error::WrongOrigin)}
            self.reserve(1,0)?;
            Cells::Uniform(raw)
        }else{
            // Validate the declared nonuniform bound before any allocation.
            if p.dense_count>=p.dense_limit{self.pending=None;return Err(Error::Budget)}
            self.reserve(2,HOT_BYTES+MAX_BYTES)?;
            let cold=ColdSection::parse(self.registry,bytes)?;
            if cold.origin()!=expected{return Err(Error::WrongOrigin)}
            debug_assert_ne!(cold.width(),0);
            let mut data=Box::new([0u16;CELLS]);cold.decode_into(self.registry,&mut data,DecodePath::Adaptive)?;
            Cells::Dense(data)
        };
        let p=self.pending.as_mut().expect("request retained during synchronous stage");
        p.dense_count+=usize::from(cells.is_dense());p.staged[i]=Some(Hot{key,cells});p.count+=1;self.note_retained();Ok(())
    }
    pub fn commit(&mut self,req:Request)->Result<(),Error>{
        let p=self.pending(req)?;
        if p.count!=p.staged.len()||p.staged.iter().any(Option::is_none){return Err(Error::Incomplete)}
        let mut leave=Vec::with_capacity(p.plan.leave().len());
        for &key in p.plan.leave(){
            let i=self.idx(key);let e=self.window.entry(key).ok_or(Error::Invariant)?;
            if e.dirty{return Err(Error::Planner(residency::Error::Dirty))}
            if e.pinned{return Err(Error::Planner(residency::Error::Pin))}
            if !self.hot[i].as_ref().is_some_and(|x|x.key==key){return Err(Error::Invariant)}leave.push(i);
        }
        let mut acks=Vec::with_capacity(p.plan.enter().len());
        for (&key,staged)in p.plan.enter().iter().zip(&p.staged){
            if !staged.as_ref().is_some_and(|x|x.key==key){return Err(Error::Invariant)}
            let i=self.idx(key);
            if self.hot[i].as_ref().is_some_and(|old|p.plan.leave().binary_search(&old.key).is_err()){return Err(Error::Invariant)}
            acks.push(LoadAck{window:req.window,request:req.request,key});
        }
        self.peak_commit_scratch=self.peak_commit_scratch.max(leave.capacity()*size_of::<usize>()+acks.capacity()*size_of::<LoadAck>());
        let p=self.pending.take().expect("request retained after preflight");
        self.window.commit(p.plan,&acks)?;
        // No allocation/fallible checks after successful planner commit.
        for i in leave{
            let old=self.hot[i].take().expect("verified leaving slot");
            self.resident_count-=1;self.resident_dense-=usize::from(old.cells.is_dense());
        }
        for(stage,ack)in p.staged.into_iter().zip(acks){
            let i=self.idx(ack.key);debug_assert!(self.hot[i].is_none());self.hot[i]=stage;self.resident_count+=1;
        }
        self.resident_dense+=p.dense_count;
        debug_assert_eq!(self.resident_count,self.hot.len());self.note_retained();Ok(())
    }
    pub fn view(&self,key:Key)->Option<View<'_>>{
        let e=self.window.entry(key)?;let hot=self.hot[self.idx(key)].as_ref().expect("resident payload invariant");
        assert_eq!(hot.key,key);
        Some(View{stamp:e.stamp,origin:self.origin(key),fingerprint:self.registry.fingerprint(),cells:hot.cells.view()})
    }
    /// Fast immutable whole-section view of exact committed key. Uniform
    /// is a present raw value, not missing or necessarily air.
    #[inline]pub fn view_cells(&self,key:Key)->Option<CellsView<'_>>{
        let hot=self.hot[self.idx(key)].as_ref()?;if hot.key!=key{return None}Some(hot.cells.view())
    }
    // Direct scalar path: same exact hot key check as view_cells, no
    // temporary view representation and no second index validation.
    #[inline]fn read_valid_index(&self,key:Key,index:usize)->Option<u16>{
        let hot=self.hot[self.idx(key)].as_ref()?;if hot.key!=key{return None}
        Some(match &hot.cells{Cells::Uniform(raw)=>*raw,Cells::Dense(data)=>data[index]})
    }
    #[inline]pub fn cell(&self,key:Key,index:usize)->Result<Option<u16>,Error>{
        if index>=CELLS{return Err(Error::Coordinate)}
        Ok(self.read_valid_index(key,index))
    }
    #[inline]pub fn block_cell(&self,x:i32,y:i32,z:i32)->Option<u16>{
        if y.div_euclid(16)!=self.layer{return None}
        let key=Key{x:x.div_euclid(16),z:z.div_euclid(16)};
        let index=(x.rem_euclid(16)+16*z.rem_euclid(16)+256*y.rem_euclid(16))as usize;
        self.read_valid_index(key,index)
    }
    fn verify_stamp(&self,s:Stamp)->Result<usize,Error>{
        let e=self.window.entry(s.key).ok_or(Error::Missing)?;if e.stamp!=s{return Err(Error::Stale)}
        let i=self.idx(s.key);
        if !self.hot[i].as_ref().is_some_and(|h|h.key==s.key){return Err(Error::Invariant)}Ok(i)
    }
    /// Explicit uniform->dense promotion on actual changed cell only.
    /// Reserve new backing and one temporary object while pending bytes
    /// still coexist, then allocate candidate before the fallible metadata
    /// dirty/revision update. A failed cap or stamp leaves old bytes, dirty
    /// flag and pending request intact. Successful edit cancels pending.
    /// Dense never implicitly compacts while hot, even if all cells match.
    pub fn edit_line(&mut self,s:Stamp,index:usize,line:&str)->Result<Stamp,Error>{
        if index>=CELLS{return Err(Error::Coordinate)}
        let i=self.verify_stamp(s)?;let value=self.registry.parse_line(line)?.raw();
        let old=self.hot[i].as_ref().unwrap().cells.view();
        if old.get(index)==Some(value){return Ok(s)}
        let promote=match old{
            CellsView::Uniform(raw)=>{
                self.reserve(1,HOT_BYTES)?;
                let mut data=Box::new([raw;CELLS]);data[index]=value;Some(data)
            },
            CellsView::Dense(_)=>None,
        };
        let next=self.window.mark_dirty(s)?;
        let hot=self.hot[i].as_mut().unwrap();
        if let Some(data)=promote{hot.cells=Cells::Dense(data);self.resident_dense+=1}
        else if let Cells::Dense(data)=&mut hot.cells{data[index]=value}else{unreachable!("prevalidated dense")}
        self.pending=None;self.note_retained();Ok(next)
    }
    pub fn set_pinned(&mut self,s:Stamp,pinned:bool)->Result<(),Error>{
        self.verify_stamp(s)?;let epoch=self.window.epoch();self.window.set_pinned(s,pinned)?;
        if epoch!=self.window.epoch(){self.pending=None}Ok(())
    }
    /// Return canonical caller-owned MCC1 bytes; this is not a durable save.
    /// For a uniform value charge only exact encoded 62 bytes (plus fixed
    /// 62B local stack array) instead of allocating a dense temporary.
    pub fn snapshot(&mut self,s:Stamp)->Result<ColdSection,Error>{
        let i=self.verify_stamp(s)?;let origin=self.origin(s.key);
        let is_dense=self.hot[i].as_ref().unwrap().cells.is_dense();
        self.reserve(1,if is_dense{MAX_BYTES}else{UNIFORM_BYTES})?;
        match self.hot[i].as_ref().unwrap().cells.view(){
            CellsView::Uniform(raw)=>Ok(encode_uniform(self.registry,origin,raw)?),
            CellsView::Dense(data)=>Ok(ColdSection::encode(self.registry,self.registry.fingerprint(),origin,data)?),
        }
    }
    /// Exact current stamped read-back only. No claim of disk durability.
    pub fn acknowledge_saved(&mut self,s:Stamp,read_back:&[u8])->Result<(),Error>{
        let current=self.snapshot(s)?;if current.bytes()!=read_back{return Err(Error::SaveMismatch)}
        let epoch=self.window.epoch();self.window.acknowledge_saved(s)?;
        if epoch!=self.window.epoch(){self.pending=None}Ok(())
    }
}
#[cfg(test)]#[path="tests.rs"]mod tests;
