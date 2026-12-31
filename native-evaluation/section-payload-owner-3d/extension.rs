// Original 3D actual payload binding appended to the pinned metadata study.
// No game/world IO, async code, renderer, or production replacement.
use codec::{ColdSection,DecodePath};
pub use codec::registry::Registry;
pub const HOT_CELLS:usize=4096;
pub const HOT_BYTES:usize=HOT_CELLS*2;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct OwnerLimits{pub max_payloads:usize,pub max_payload_bytes:usize}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum OwnerError{Budget,Allocation,Invariant,Origin,Missing,Stale,Incomplete,Duplicate,Index,CurrentMismatch,SaveMismatch,RegistryMismatch,UnknownCode,Planner(Error),Codec(codec::Error),Registry(codec::registry::Error)}
impl From<Error>for OwnerError{fn from(e:Error)->Self{Self::Planner(e)}}
impl From<codec::Error>for OwnerError{fn from(e:codec::Error)->Self{Self::Codec(e)}}
impl From<codec::registry::Error>for OwnerError{fn from(e:codec::registry::Error)->Self{Self::Registry(e)}}
type OResult<T>=Result<T,OwnerError>;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct BoundCode{pub fingerprint:[u8;32],pub raw:u16}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct OwnerMemory{pub resident_payloads:usize,pub staged_payloads:usize,pub resident_bytes:usize,pub staged_bytes:usize,pub peak_retained_bytes:usize,pub peak_reserved_payloads:usize,pub peak_reserved_bytes:usize,pub metadata_bytes:usize,pub peak_metadata_bytes:usize,pub limits:OwnerLimits}
struct OwnedHot{key:Key,cells:Box<[u16;HOT_CELLS]>}
struct OwnedPending{ticket:Ticket,staged:Vec<Option<OwnedHot>>,count:usize}
pub struct OwnedView<'a>{pub stamp:Entry,pub origin:[i32;3],pub fingerprint:[u8;32],pub cells:&'a [u16;HOT_CELLS]}
pub struct PayloadOwner<'r>{registry:&'r Registry,window:Window,hot:Vec<Option<OwnedHot>>,pending:Option<OwnedPending>,limits:OwnerLimits,peak_retained:usize,peak_reserved_count:usize,peak_reserved:usize,peak_metadata:usize}
fn owned_origin(k:Key)->[i32;3]{[k.x*16,k.y*16,k.z*16]} // ONLY validated frame keys
fn owned_vec(n:usize)->OResult<Vec<Option<OwnedHot>>>{
    let mut v=Vec::new();v.try_reserve_exact(n).map_err(|_|OwnerError::Allocation)?;
    if v.capacity()>392{return Err(OwnerError::Budget)}v.resize_with(n,||None);Ok(v)
}
fn owned_decode(reg:&Registry,key:Key,bytes:&[u8])->OResult<OwnedHot>{
    let cold=ColdSection::parse(reg,bytes)?;
    if cold.origin()!=owned_origin(key){return Err(OwnerError::Origin)}
    // Bounded codec retained copy and hot array coexist. Exact hot
    // backing size is checked before publishing ownership. Codec itself
    // may fail by allocator process termination (not an OS memory promise).
    let mut values=Vec::new();values.try_reserve_exact(HOT_CELLS).map_err(|_|OwnerError::Allocation)?;
    if values.capacity()!=HOT_CELLS{return Err(OwnerError::Budget)}
    values.resize(HOT_CELLS,0);let mut cells:Box<[u16;HOT_CELLS]>=values.into_boxed_slice().try_into().map_err(|_|OwnerError::Invariant)?;
    cold.decode_into(reg,&mut cells,DecodePath::Adaptive)?;Ok(OwnedHot{key,cells})
}
impl<'r>PayloadOwner<'r>{
    /// Fully initialized exact frame. Each input is caller-borrowed MCC1,
    /// paired positionally with sorted Frame::keys; missing/incorrect
    /// origin, noncanonical data, CRC or foreign registry fail closed.
    /// No partial owner is returned. One codec copy reserved throughout.
    pub fn new(registry:&'r Registry,frame:Frame,limits:OwnerLimits,initial:&[&[u8]])->OResult<Self>{
        let n=frame.shape.count();if initial.len()!=n{return Err(OwnerError::Incomplete)}
        let min=n*HOT_BYTES+codec::MAX_BYTES;let max=2*n*HOT_BYTES+codec::MAX_BYTES;
        if limits.max_payloads<n+1||limits.max_payloads>2*n+1||limits.max_payload_bytes<min||limits.max_payload_bytes>max{return Err(OwnerError::Budget)}
        let mut hot=owned_vec(n)?;
        for(k,&bytes)in frame.keys().zip(initial){let i=frame.shape.index(k);if hot[i].is_some(){return Err(OwnerError::Invariant)}hot[i]=Some(owned_decode(registry,k,bytes)?)}
        // Tag is a synthetic change marker, never payload integrity or
        // authentication. Actual bytes/stamps verified in this owner.
        let tags=[0u32;392];let window=Window::new(frame,&tags[..n],limits.max_payloads-1)?;
        let peak_metadata=window.backing()+hot.capacity()*size_of::<Option<OwnedHot>>();
        Ok(Self{registry,window,hot,pending:None,limits,peak_retained:n*HOT_BYTES,peak_reserved_count:n+1,peak_reserved:min,peak_metadata})
    }
    pub fn frame(&self)->Frame{self.window.frame()}
    pub fn epoch(&self)->u64{self.window.epoch()}
    pub fn registry(&self)->&Registry{self.registry}
    pub fn entry(&self,k:Key)->Option<Entry>{self.window.get(k)}
    fn idx(&self,k:Key)->usize{self.frame().shape.index(k)}
    pub fn pending_ticket(&self)->Option<Ticket>{self.pending.as_ref().map(|p|p.ticket)}
    fn staged_count(&self)->usize{self.pending.as_ref().map_or(0,|p|p.count)}
    fn retained(&self)->usize{self.hot.len()+self.staged_count()}
    fn within(&self,count:usize,bytes:usize)->OResult<()>{if count>self.limits.max_payloads||bytes>self.limits.max_payload_bytes{Err(OwnerError::Budget)}else{Ok(())}}
    fn reserve(&mut self,extra:usize,scratch:usize)->OResult<()>{
        let count=self.retained().checked_add(extra).ok_or(OwnerError::Budget)?;
        let bytes=self.retained().checked_mul(HOT_BYTES).and_then(|x|x.checked_add(scratch)).ok_or(OwnerError::Budget)?;
        self.within(count,bytes)?;self.peak_reserved_count=self.peak_reserved_count.max(count);self.peak_reserved=self.peak_reserved.max(bytes);Ok(())
    }
    fn metadata(&self)->usize{self.window.backing()+self.hot.capacity()*size_of::<Option<OwnedHot>>()+self.window.pending_backing()+self.pending.as_ref().map_or(0,|p|p.staged.capacity()*size_of::<Option<OwnedHot>>())}
    pub fn memory(&self)->OwnerMemory{OwnerMemory{resident_payloads:self.hot.len(),staged_payloads:self.staged_count(),resident_bytes:self.hot.len()*HOT_BYTES,staged_bytes:self.staged_count()*HOT_BYTES,peak_retained_bytes:self.peak_retained,peak_reserved_payloads:self.peak_reserved_count,peak_reserved_bytes:self.peak_reserved,metadata_bytes:self.metadata(),peak_metadata_bytes:self.peak_metadata,limits:self.limits}}
    fn checked_pending(&self,t:Ticket)->OResult<&OwnedPending>{self.pending.as_ref().filter(|p|p.ticket==t).ok_or(OwnerError::Stale)}
    /// All resident + prior staged + full incoming + one codec copy
    /// coexist for conservative supersession preflight. On failed begin
    /// both old pending and old owner are preserved. Metadata allocated
    /// before planner mutation, with independently bounded slot count.
    pub fn begin(&mut self,target:Frame)->OResult<Ticket>{
        let current=self.frame();if target.shape!=current.shape{return Err(Error::Bounds.into())}if target==current{return Err(Error::NoChange.into())}
        // Preserve planner's dirty/pinned refusal precedence.
        for e in self.window.slots.iter().flatten(){if !target.contains(e.key){if e.dirty{return Err(Error::Dirty.into())}if e.pinned{return Err(Error::Pinned.into())}}}
        let n=target.keys().filter(|&k|!current.contains(k)).count();
        let reserved=self.retained()+n;
        self.within(reserved+1,reserved*HOT_BYTES+codec::MAX_BYTES)?;
        let staged=owned_vec(n)?;
        let old_metadata=self.metadata();let old_plan=self.window.pending_backing();let new_stage=staged.capacity()*size_of::<Option<OwnedHot>>();
        let t=self.window.begin(target)?;
        // Both old and new metadata arrays coexisted during successful
        // planner allocation. Actual staged payloads old only; no new
        // allocated until stage, but full max was preflighted.
        let new_plan=self.window.pending_backing();debug_assert_eq!(self.window.incoming(t).expect("planner pending").len(),n);
        self.peak_metadata=self.peak_metadata.max(old_metadata+new_stage+new_plan);
        debug_assert!(old_plan<=old_metadata);
        self.peak_reserved=self.peak_reserved.max(reserved*HOT_BYTES+codec::MAX_BYTES);
        self.peak_reserved_count=self.peak_reserved_count.max(reserved+1);
        self.pending=Some(OwnedPending{ticket:t,staged,count:0});Ok(t)
    }
    pub fn incoming(&self,t:Ticket)->OResult<&[Key]>{self.checked_pending(t)?;Ok(self.window.incoming(t)?)}
    pub fn cancel(&mut self,t:Ticket)->OResult<()>{self.checked_pending(t)?;self.window.cancel(t)?;self.pending=None;Ok(())}
    /// Exact ticket/key and duplicate checks precede any decode/allocate.
    /// One new hot array + worst-case codec copy charged; late CRC failure
    /// leaves old pending and all resident payloads unchanged.
    pub fn stage(&mut self,t:Ticket,k:Key,bytes:&[u8])->OResult<()>{
        let p=self.checked_pending(t)?;let i=self.window.incoming(t)?.binary_search(&k).map_err(|_|OwnerError::Origin)?;
        if p.staged[i].is_some(){return Err(OwnerError::Duplicate)}
        self.reserve(2,HOT_BYTES+codec::MAX_BYTES)?;let h=owned_decode(self.registry,k,bytes)?;
        self.window.stage(t,k,0)?;let p=self.pending.as_mut().expect("validated same pending");p.staged[i]=Some(h);p.count+=1;
        self.peak_retained=self.peak_retained.max(self.retained()*HOT_BYTES);Ok(())
    }
    /// Validate complete pending and exact old/new modular association;
    /// metadata commit refuses atomically. No new allocation, I/O or
    /// fallible operations after successful planner commit, only moves
    /// and destruction of prevalidated unique leaving hot objects.
    pub fn commit(&mut self,t:Ticket)->OResult<()>{
        let p=self.checked_pending(t)?;if p.count!=p.staged.len()||p.staged.iter().any(Option::is_none){return Err(OwnerError::Incomplete)}
        let plan=self.window.pending.as_ref().ok_or(OwnerError::Invariant)?;
        if plan.ticket!=t||plan.staged.iter().any(Option::is_none)||plan.enter.len()!=p.staged.len()||!self.window.invariant(){return Err(OwnerError::Invariant)}
        for(i,h)in self.hot.iter().enumerate(){let h=h.as_ref().ok_or(OwnerError::Invariant)?;if self.window.slots[i].is_none_or(|e|e.key!=h.key){return Err(OwnerError::Invariant)}}
        for(&k,h)in plan.enter.iter().zip(&p.staged){
            if h.as_ref().is_none_or(|v|v.key!=k)||self.hot[self.idx(k)].as_ref().is_none_or(|v|plan.target.contains(v.key)){return Err(OwnerError::Invariant)}
        }
        self.window.commit(t)?;
        let p=self.pending.take().expect("validated complete pending");
        for h in p.staged.into_iter(){let key=h.as_ref().expect("validated stage").key;let i=self.idx(key);self.hot[i]=h;}
        Ok(())
    }
    /// Exact full metadata stamp for writes/derived retention. Immutable
    /// registry fingerprint and validated payload exposed by borrowed view.
    pub fn view(&self,k:Key)->Option<OwnedView<'_>>{let e=self.window.get(k)?;let h=self.hot[self.idx(k)].as_ref().expect("committed hot");assert_eq!(h.key,k);Some(OwnedView{stamp:e,origin:owned_origin(k),fingerprint:self.registry.fingerprint(),cells:&h.cells})}
    /// Direct one modular lookup plus exact signed key. No pending hot
    /// exposure, metadata stamp copy or missing-as-air substitution.
    #[inline]pub fn view_cells(&self,k:Key)->Option<&[u16;HOT_CELLS]>{let v=self.hot[self.idx(k)].as_ref()?;(v.key==k).then_some(&*v.cells)}
    #[inline]pub fn cell(&self,k:Key,index:usize)->OResult<Option<u16>>{if index>=HOT_CELLS{return Err(OwnerError::Index)}Ok(self.view_cells(k).map(|v|v[index]))}
    #[inline]pub fn block_cell(&self,x:i32,y:i32,z:i32)->Option<u16>{let k=Key{x:x.div_euclid(16),y:y.div_euclid(16),z:z.div_euclid(16)};let i=(x.rem_euclid(16)+16*z.rem_euclid(16)+256*y.rem_euclid(16))as usize;self.view_cells(k).map(|v|v[i])}
    fn verified(&self,s:Entry)->OResult<usize>{let e=self.window.get(s.key).ok_or(OwnerError::Missing)?;if e!=s{return Err(OwnerError::Stale)}let i=self.idx(s.key);if self.hot[i].as_ref().is_none_or(|x|x.key!=s.key){return Err(OwnerError::Invariant)}Ok(i)}
    pub fn bound_line(&self,line:&str)->OResult<BoundCode>{Ok(BoundCode{fingerprint:self.registry.fingerprint(),raw:self.registry.parse_line(line)?.raw()})}
    /// Current/stamp/registry/domain checks before metadata mutation.
    /// Incoming bound code must refer to this exact registry. Numeric tag
    /// increment triggers planner revision only; raw payload comparison
    /// determines changes; wrap of tag is NOT authority (full stamp checks).
    pub fn edit(&mut self,s:Entry,index:usize,expected:u16,new:BoundCode)->OResult<Entry>{
        if index>=HOT_CELLS{return Err(OwnerError::Index)}let i=self.verified(s)?;
        if new.fingerprint!=self.registry.fingerprint(){return Err(OwnerError::RegistryMismatch)}if self.registry.from_raw(new.raw).is_none(){return Err(OwnerError::UnknownCode)}
        let current=self.hot[i].as_ref().unwrap().cells[index];if current!=expected{return Err(OwnerError::CurrentMismatch)}if current==new.raw{return Ok(s)}
        let next=self.window.edit_payload(s,s.payload_tag.wrapping_add(1))?;
        self.hot[i].as_mut().unwrap().cells[index]=new.raw;self.pending=None;Ok(next)
    }
    pub fn set_pin(&mut self,s:Entry,pin:bool)->OResult<Entry>{self.verified(s)?;let next=self.window.set_pin(s,pin)?;if next!=s{self.pending=None}Ok(next)}
    /// Caller-owned canonical snapshot; no clean state change on export.
    /// Charges one codec output; caller memory after return not tracked.
    pub fn snapshot(&mut self,s:Entry)->OResult<ColdSection>{let i=self.verified(s)?;self.reserve(1,codec::MAX_BYTES)?;Ok(ColdSection::encode(self.registry,self.registry.fingerprint(),owned_origin(s.key),&self.hot[i].as_ref().unwrap().cells)?)}
    /// Readback is caller-declared, not evidence of physical durability.
    /// Byte-for-byte canonical current MCC1 with exact stamp is required
    /// even for already-clean payload; no raw tag-only public ack path.
    pub fn acknowledge_saved(&mut self,s:Entry,read_back:&[u8])->OResult<Entry>{
        let current=self.snapshot(s)?;if read_back!=current.bytes(){return Err(OwnerError::SaveMismatch)}
        let next=self.window.acknowledge(s,s.payload_tag)?;if next!=s{self.pending=None}Ok(next)
    }
}
