//! Original isolated owner for bounded registry-validated hot section payloads.
//! Existing metadata planner + checked MCS2/MCC1 codecs. No disk, game
//! engine, async worker, implied durability or APK integration.
#[allow(dead_code)]#[path="../section-residency/residency.rs"]pub mod residency;
#[allow(dead_code)]#[path="../cold-section-codec/codec.rs"]pub mod codec;
pub use codec::registry::{Registry,StateId,Section};
use codec::{ColdSection,DecodePath};
pub use residency::{Key,Stamp,Entry};
use residency::{Window,Plan,LoadAck,MAX_COORD,MAX_RADIUS};
pub const CELLS:usize=4096;
pub const HOT_BYTES:usize=CELLS*2;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Limits{pub max_owned_payloads:usize,pub max_owned_payload_bytes:usize}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Format{Mcs2,Mcc1}
impl Format{
    fn scratch(self)->usize{match self{Self::Mcs2=>HOT_BYTES,Self::Mcc1=>codec::MAX_BYTES}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{
    Budget,Coordinate,Missing,Stale,Duplicate,Incomplete,WrongOrigin,WrongFormat,SaveMismatch,
    Planner(residency::Error),Registry(codec::registry::Error),Codec(codec::Error),Invariant,
}
impl From<residency::Error> for Error{fn from(e:residency::Error)->Self{Self::Planner(e)}}
impl From<codec::registry::Error> for Error{fn from(e:codec::registry::Error)->Self{Self::Registry(e)}}
impl From<codec::Error> for Error{fn from(e:codec::Error)->Self{Self::Codec(e)}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Request{pub window:u64,pub request:u64}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Memory{
    pub resident_count:usize,pub staged_count:usize,pub resident_payload_bytes:usize,pub staged_payload_bytes:usize,
    pub peak_retained_payload_bytes:usize,pub peak_reserved_payload_bytes:usize,pub peak_reserved_payloads:usize,
    pub metadata_backing_bytes:usize,pub peak_commit_scratch_metadata_bytes:usize,
    pub limits:Limits,
}
// Registry binding is owner-wide and immutable. Raw u16 array is private,
// only populated by actual validated registry codecs; no mutable raw API.
struct Hot{key:Key,cells:Box<[u16;CELLS]>}
struct Pending{plan:Plan,format:Format,staged:Vec<Option<Hot>>,count:usize}
impl Pending{fn id(&self)->Request{Request{window:self.plan.window(),request:self.plan.request()}}}
pub struct View<'a>{
    pub stamp:Stamp,pub origin:[i32;3],pub fingerprint:[u8;32],pub cells:&'a [u16;CELLS],
}
pub struct Owner<'r,const STRIPS:bool>{
    registry:&'r Registry,window:Window<STRIPS>,radius:u8,side:i32,layer:i32,
    hot:Vec<Option<Hot>>,resident_count:usize,pending:Option<Pending>,limits:Limits,
    peak_retained:usize,peak_reserved:usize,peak_reserved_count:usize,peak_commit_scratch:usize,
}
impl<'r,const STRIPS:bool> Owner<'r,STRIPS>{
    pub fn new(registry:&'r Registry,radius:u8,layer:i32,limits:Limits)->Result<Self,Error>{
        if radius>MAX_RADIUS||!(-MAX_COORD..=MAX_COORD).contains(&layer){return Err(Error::Coordinate)}
        let side=i32::from(radius)*2+1;let area=(side*side)as usize;
        // Cap includes both old and all incoming hot payloads and one
        // temporary codec/save representation. Reject unusable/totally
        // unbounded configuration before allocating slot metadata.
        let max_scratch=codec::MAX_BYTES.max(HOT_BYTES);
        if limits.max_owned_payloads<area+1||limits.max_owned_payloads>2*area+1||
            limits.max_owned_payload_bytes<area*HOT_BYTES+max_scratch||
            limits.max_owned_payload_bytes>2*area*HOT_BYTES+max_scratch{return Err(Error::Budget)}
        let window=Window::<STRIPS>::new(radius,layer)?;
        Ok(Self{registry,window,radius,side,layer,hot:(0..area).map(|_|None).collect(),resident_count:0,
            pending:None,limits,peak_retained:0,peak_reserved:0,peak_reserved_count:0,peak_commit_scratch:0})
    }
    pub fn center(&self)->Option<Key>{self.window.center()}
    pub fn epoch(&self)->u64{self.window.epoch()}
    pub fn entry(&self,k:Key)->Option<Entry>{self.window.entry(k)}
    pub fn pending_request(&self)->Option<Request>{self.pending.as_ref().map(Pending::id)}
    fn idx(&self,k:Key)->usize{(k.x.rem_euclid(self.side)*self.side+k.z.rem_euclid(self.side))as usize}
    fn origin(&self,k:Key)->[i32;3]{[k.x*16,self.layer*16,k.z*16]} // only validated resident/plan keys
    fn staged_count(&self)->usize{self.pending.as_ref().map(|p|p.count).unwrap_or(0)}
    fn retained_count(&self)->usize{self.resident_count+self.staged_count()}
    fn within(&self,n:usize,bytes:usize)->Result<(),Error>{
        if n>self.limits.max_owned_payloads||bytes>self.limits.max_owned_payload_bytes{Err(Error::Budget)}else{Ok(())}
    }
    fn reserve(&mut self,extra_n:usize,extra_bytes:usize)->Result<(),Error>{
        let n=self.retained_count().checked_add(extra_n).ok_or(Error::Budget)?;
        let bytes=self.retained_count().checked_mul(HOT_BYTES).and_then(|x|x.checked_add(extra_bytes)).ok_or(Error::Budget)?;
        self.within(n,bytes)?;
        self.peak_reserved=self.peak_reserved.max(bytes);self.peak_reserved_count=self.peak_reserved_count.max(n);Ok(())
    }
    fn note_retained(&mut self){self.peak_retained=self.peak_retained.max(self.retained_count()*HOT_BYTES)}
    pub fn memory(&self)->Memory{
        let pn=self.pending.as_ref().map(|p|p.plan.capacity_bytes()+p.staged.capacity()*size_of::<Option<Hot>>()).unwrap_or(0);
        Memory{resident_count:self.resident_count,staged_count:self.staged_count(),resident_payload_bytes:self.resident_count*HOT_BYTES,
            staged_payload_bytes:self.staged_count()*HOT_BYTES,peak_retained_payload_bytes:self.peak_retained,
            peak_reserved_payload_bytes:self.peak_reserved,peak_reserved_payloads:self.peak_reserved_count,
            metadata_backing_bytes:self.window.capacity_bytes()+self.hot.capacity()*size_of::<Option<Hot>>()+pn,
            peak_commit_scratch_metadata_bytes:self.peak_commit_scratch,limits:self.limits}
    }
    fn enter_count(&self,target:Key)->Result<usize,Error>{
        let r=i32::from(self.radius);let bound=MAX_COORD-r;
        if !(-bound..=bound).contains(&target.x)||!(-bound..=bound).contains(&target.z){return Err(Error::Coordinate)}
        let side=self.side as u32;let area=(side*side)as usize;
        let Some(c)=self.center() else{return Ok(area)};
        let dx=c.x.abs_diff(target.x);let dz=c.z.abs_diff(target.z);
        if dx>=side||dz>=side{return Ok(area)}
        Ok(area-((side-dx)*(side-dz))as usize)
    }
    /// Preflight whole incoming set + one codec scratch representation.
    /// Prior pending staging is retained on failure; dropped only after
    /// successful planner request supersession. No new payload allocated
    /// at prepare. Count/byte budget includes old resident+all incoming,
    /// so a teleport that cannot coexist is refused, not silently evicted.
    pub fn begin_move(&mut self,target:Key,format:Format)->Result<Request,Error>{
        let n=self.enter_count(target)?;let scratch=if n==0{0}else{format.scratch()};
        self.within(self.resident_count+n+usize::from(n!=0),(self.resident_count+n)*HOT_BYTES+scratch)?;
        let plan=self.window.prepare(target)?;
        debug_assert_eq!(plan.enter().len(),n);
        self.pending=None; // drop superseded staged data before new stage array
        let id=Request{window:plan.window(),request:plan.request()};
        self.pending=Some(Pending{plan,format,staged:(0..n).map(|_|None).collect(),count:0});
        Ok(id)
    }
    fn pending(&self,req:Request)->Result<&Pending,Error>{
        self.pending.as_ref().filter(|p|p.id()==req).ok_or(Error::Stale)
    }
    pub fn incoming(&self,req:Request)->Result<&[Key],Error>{Ok(self.pending(req)?.plan.enter())}
    pub fn cancel(&mut self,req:Request)->Result<(),Error>{self.pending(req)?;self.pending=None;Ok(())}
    /// Borrowed input bytes owned by caller, not retained. Codec validates
    /// exact origin/fingerprint/state IDs/CRC/canonical shape. Internal
    /// temporary parsed representation + new hot array charged beforehand.
    /// Duplicate key or stale generation refused before allocating.
    pub fn stage(&mut self,req:Request,key:Key,bytes:&[u8])->Result<(),Error>{
        let p=self.pending(req)?;
        let i=p.plan.enter().binary_search(&key).map_err(|_|Error::WrongOrigin)?;
        if p.staged[i].is_some(){return Err(Error::Duplicate)}
        let format=p.format;
        let expected=self.origin(key); // key comes from validated plan
        self.reserve(2,HOT_BYTES+format.scratch())?;
        let cells=match format{
            Format::Mcs2=>{
                if bytes.len()!=codec::registry::SECTION_BYTES{return Err(Error::WrongFormat)}
                let s=Section::load(bytes,self.registry)?;
                if s.origin()!=expected{return Err(Error::WrongOrigin)}
                if s.backing_bytes()!=HOT_BYTES{return Err(Error::Budget)}
                Box::new(std::array::from_fn(|i|s.cells()[i].raw()))
            }
            Format::Mcc1=>{
                let cold=ColdSection::parse(self.registry,bytes)?;
                if cold.origin()!=expected{return Err(Error::WrongOrigin)}
                let mut data=Box::new([0u16;CELLS]);
                cold.decode_into(self.registry,&mut data,DecodePath::Adaptive)?;
                data
            }
        };
        let p=self.pending.as_mut().expect("request retained during synchronous decode");
        p.staged[i]=Some(Hot{key,cells});p.count+=1;self.note_retained();Ok(())
    }
    /// All stages validated/owned before metadata commit. Preflight all
    /// old/payload slots, allocate bounded ack+leave index scratch before
    /// calling planner. No allocation/IO/fallible operation after successful
    /// planner commit: infallible payload drops/moves only. If incomplete,
    /// keep pending for retry. Unexpected planner refusal safely discards
    /// staged copy and retains old resident payloads.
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
        for (&key,stage) in p.plan.enter().iter().zip(&p.staged){
            if !stage.as_ref().is_some_and(|x|x.key==key){return Err(Error::Invariant)}
            let i=self.idx(key);
            if self.hot[i].as_ref().is_some_and(|old|p.plan.leave().binary_search(&old.key).is_err()){return Err(Error::Invariant)}
            acks.push(LoadAck{window:req.window,request:req.request,key});
        }
        self.peak_commit_scratch=self.peak_commit_scratch.max(leave.capacity()*size_of::<usize>()+acks.capacity()*size_of::<LoadAck>());
        let p=self.pending.take().expect("request retained after validation");
        self.window.commit(p.plan,&acks)?;
        for i in leave{
            let _=self.hot[i].take().expect("verified leaving slot");self.resident_count-=1;
        }
        for(stage,ack)in p.staged.into_iter().zip(acks){
            let i=self.idx(ack.key);debug_assert!(self.hot[i].is_none());
            self.hot[i]=stage;self.resident_count+=1;
        }
        debug_assert_eq!(self.resident_count,self.hot.len());self.note_retained();Ok(())
    }
    pub fn view(&self,key:Key)->Option<View<'_>>{
        let e=self.window.entry(key)?;let h=self.hot[self.idx(key)].as_ref().expect("resident payload invariant");
        assert_eq!(h.key,key);
        Some(View{stamp:e.stamp,origin:self.origin(key),fingerprint:self.registry.fingerprint(),cells:&h.cells})
    }
    /// Read-only fast path for current resident, registry-validated cells.
    /// The private Hot ring and planner describe exactly the same committed
    /// resident keys: constructor is empty, stage is separate, all fallible
    /// checks precede planner mutation, and successful commit moves only
    /// prevalidated Hot payloads synchronously before returning. No public
    /// operation exposes a partial commit. Exact stored key comparison,
    /// not just the modular slot index, rejects unloaded/aliased sections.
    ///
    /// Do not use this unstamped borrow for write authorization or any
    /// retained mesh/cache signature. It borrows the immutable live owner
    /// so mutation/eviction cannot occur while cells are borrowed.
    #[inline]
    pub fn view_cells(&self,key:Key)->Option<&[u16;CELLS]>{
        let hot=self.hot[self.idx(key)].as_ref()?;
        (hot.key==key).then_some(&*hot.cells)
    }
    /// Read a single registry-bound raw numeric state ID. Some(0) is a
    /// present value just like any other ID; None is unavailable, not air.
    /// Interpret raw IDs only with this owner's immutable registry.
    #[inline]
    pub fn cell(&self,key:Key,index:usize)->Result<Option<u16>,Error>{
        if index>=CELLS{return Err(Error::Coordinate)}
        Ok(self.view_cells(key).map(|cells|cells[index]))
    }
    /// Signed absolute block coordinates (not window-relative). Euclidean
    /// division maps negative positions exactly; wrong Y layer, unloaded
    /// or out-of-domain positions return None. Every possible i32 input is
    /// safe (no offset addition or coordinate multiplication). This does
    /// not redefine the caller's own outside/unsupported gameplay policy.
    #[inline]
    pub fn block_cell(&self,x:i32,y:i32,z:i32)->Option<u16>{
        if y.div_euclid(16)!=self.layer{return None}
        let key=Key{x:x.div_euclid(16),z:z.div_euclid(16)};
        let index=(x.rem_euclid(16)+16*z.rem_euclid(16)+256*y.rem_euclid(16))as usize;
        self.view_cells(key).map(|cells|cells[index])
    }
    /// Loaded air returns Some(registry-known air), unloaded returns None.
    pub fn get(&self,key:Key,index:usize)->Result<Option<StateId>,Error>{
        if index>=CELLS{return Err(Error::Coordinate)}
        let Some(v)=self.view(key)else{return Ok(None)};
        Ok(Some(self.registry.from_raw(v.cells[index]).expect("validated bound payload")))
    }
    fn verify_stamp(&self,s:Stamp)->Result<usize,Error>{
        let e=self.window.entry(s.key).ok_or(Error::Missing)?;
        if e.stamp!=s{return Err(Error::Stale)}
        let i=self.idx(s.key);
        if !self.hot[i].as_ref().is_some_and(|x|x.key==s.key){return Err(Error::Invariant)}
        Ok(i)
    }
    /// Validate canonical registry line and index/current stamp BEFORE
    /// dirty revision update; only changed cell updates version and cancels
    /// pending load plan. No raw mutable payload exposure.
    pub fn edit_line(&mut self,s:Stamp,index:usize,line:&str)->Result<Stamp,Error>{
        if index>=CELLS{return Err(Error::Coordinate)}
        let i=self.verify_stamp(s)?;let value=self.registry.parse_line(line)?.raw();
        if self.hot[i].as_ref().unwrap().cells[index]==value{return Ok(s)}
        let next=self.window.mark_dirty(s)?;
        self.hot[i].as_mut().unwrap().cells[index]=value;self.pending=None;Ok(next)
    }
    pub fn set_pinned(&mut self,s:Stamp,pinned:bool)->Result<(),Error>{
        self.verify_stamp(s)?;let epoch=self.window.epoch();self.window.set_pinned(s,pinned)?;
        if self.window.epoch()!=epoch{self.pending=None}Ok(())
    }
    /// Export a checked canonical MCC1 snapshot bound to the current stamp.
    /// The caller owns returned bytes and any actual durable write; no clean
    /// state change on export. Reserve worst-case encoded copy before build.
    pub fn snapshot(&mut self,s:Stamp)->Result<ColdSection,Error>{
        let i=self.verify_stamp(s)?;self.reserve(1,codec::MAX_BYTES)?;
        Ok(ColdSection::encode(self.registry,self.registry.fingerprint(),self.origin(s.key),&self.hot[i].as_ref().unwrap().cells)?)
    }
    /// Caller supplies exact read-back bytes from its own save operation.
    /// Compare to deterministic current canonical codec output, exact stamp
    /// required. No bare clean flag, old/mismatched bytes rejected. This
    /// verifies bytes, NOT physical disk durability or caller provenance.
    pub fn acknowledge_saved(&mut self,s:Stamp,read_back:&[u8])->Result<(),Error>{
        let current=self.snapshot(s)?;
        if current.bytes()!=read_back{return Err(Error::SaveMismatch)}
        let epoch=self.window.epoch();self.window.acknowledge_saved(s)?;
        if self.window.epoch()!=epoch{self.pending=None}Ok(())
    }
}
#[cfg(test)]mod tests{
    use super::*;use std::collections::BTreeMap;
    fn k(x:i32,z:i32)->Key{Key{x,z}}
    fn origin(k:Key,layer:i32)->[i32;3]{[k.x*16,layer*16,k.z*16]}
    fn raw(reg:&Registry,k:Key)->[u16;CELLS]{
        if (k.x+k.z).rem_euclid(3)==0{return [0;CELLS]}
        let mut a=[0;CELLS];for(i,v)in a.iter_mut().enumerate(){
            *v=if i%17==0{reg.parse_line("native_demo:tile").unwrap().raw()}else if i%3==0{3}else{0};
        }a
    }
    fn cold(reg:&Registry,k:Key,layer:i32)->ColdSection{ColdSection::encode(reg,reg.fingerprint(),origin(k,layer),&raw(reg,k)).unwrap()}
    fn mcs2(reg:&Registry,k:Key,layer:i32)->Vec<u8>{
        let data=raw(reg,k);let lines=data.iter().map(|&x|reg.canonical(reg.from_raw(x).unwrap()).unwrap()).collect::<Vec<_>>();
        Section::from_lines(origin(k,layer),reg,&lines).unwrap().save(reg).unwrap()
    }
    fn lim(_area:usize,n:usize)->Limits{Limits{max_owned_payloads:n,max_owned_payload_bytes:(n-1)*HOT_BYTES+codec::MAX_BYTES.max(HOT_BYTES)}}
    fn fill<const S:bool>(w:&mut Owner<S>,reg:&Registry,target:Key,layer:i32,format:Format){
        let req=w.begin_move(target,format).unwrap();let keys=w.incoming(req).unwrap().to_vec();
        for k in keys{match format{Format::Mcc1=>w.stage(req,k,cold(reg,k,layer).bytes()).unwrap(),Format::Mcs2=>w.stage(req,k,&mcs2(reg,k,layer)).unwrap()}}
        w.commit(req).unwrap();
    }
    #[test]fn real_typed_initial_and_mcs2_to_cold_stage_failures(){
        let reg=Registry::new(&["native_demo:tile"]).unwrap();let wrong=Registry::builtin_only();
        let mut w=Owner::<false>::new(&reg,1,-2,lim(9,19)).unwrap();
        assert_eq!(w.get(k(0,0),0),Ok(None));
        let req=w.begin_move(k(0,0),Format::Mcs2).unwrap();
        let keys=w.incoming(req).unwrap().to_vec();let first=keys[0];
        assert_eq!(w.commit(req),Err(Error::Incomplete));assert_eq!(w.center(),None);
        let bad=mcs2(&reg,k(99,99),-2);assert_eq!(w.stage(req,first,&bad),Err(Error::WrongOrigin));
        let mut corrupt=mcs2(&reg,first,-2);corrupt[80]^=1;assert_eq!(w.stage(req,first,&corrupt),Err(Error::Registry(codec::registry::Error::Checksum)));
        let wrong_bytes=ColdSection::encode(&wrong,wrong.fingerprint(),origin(first,-2),&[0;CELLS]).unwrap();
        assert_eq!(w.stage(req,first,wrong_bytes.bytes()),Err(Error::WrongFormat));
        for &key in &keys{w.stage(req,key,&mcs2(&reg,key,-2)).unwrap();}
        assert_eq!(w.stage(req,first,&mcs2(&reg,first,-2)),Err(Error::Duplicate));
        assert_eq!(w.memory().staged_count,9);assert_eq!(w.memory().resident_count,0);assert_eq!(w.get(first,0),Ok(None));
        w.commit(req).unwrap();assert_eq!(w.get(k(0,0),0),Ok(reg.from_raw(0)));assert_eq!(w.get(k(99,99),0),Ok(None));assert_eq!(w.get(k(0,0),CELLS),Err(Error::Coordinate));
        for key in keys{let v=w.view(key).unwrap();assert_eq!(v.cells,&raw(&reg,key));assert_eq!(v.fingerprint,reg.fingerprint());assert_eq!(v.origin,origin(key,-2));}
        let next=w.begin_move(k(1,0),Format::Mcc1).unwrap();let k2=w.incoming(next).unwrap()[0];
        let wrong_cold=ColdSection::encode(&wrong,wrong.fingerprint(),origin(k2,-2),&[0;CELLS]).unwrap();
        assert_eq!(w.stage(next,k2,wrong_cold.bytes()),Err(Error::Codec(codec::Error::RegistryMismatch)));
        assert_eq!(w.stage(req,k2,cold(&reg,k2,-2).bytes()),Err(Error::Stale));
        let retained=w.memory();assert_eq!(retained.resident_count,9);assert_eq!(retained.staged_count,0);
        w.stage(next,k2,cold(&reg,k2,-2).bytes()).unwrap();
        let fresh=w.begin_move(k(-1,0),Format::Mcc1).unwrap();assert_eq!(w.memory().staged_count,0);
        assert_eq!(w.stage(next,k2,cold(&reg,k2,-2).bytes()),Err(Error::Stale));
        w.cancel(fresh).unwrap();assert_eq!(w.center(),Some(k(0,0)));
    }
    #[test]fn budget_old_plus_incoming_and_failed_prepare_preserves_stage(){
        let reg=Registry::new(&["native_demo:tile"]).unwrap();let mut w=Owner::<true>::new(&reg,1,0,lim(9,13)).unwrap();
        fill(&mut w,&reg,k(0,0),0,Format::Mcc1);assert_eq!(w.memory().resident_payload_bytes,9*HOT_BYTES);
        let req=w.begin_move(k(1,0),Format::Mcc1).unwrap();let keys=w.incoming(req).unwrap().to_vec();assert_eq!(keys.len(),3);
        w.stage(req,keys[0],cold(&reg,keys[0],0).bytes()).unwrap();
        let m=w.memory();
        assert_eq!(w.begin_move(k(1000,1000),Format::Mcc1),Err(Error::Budget));assert_eq!(w.pending_request(),Some(req));assert_eq!(w.memory().staged_count,1);
        assert_eq!(w.begin_move(k(i32::MAX,0),Format::Mcc1),Err(Error::Coordinate));assert_eq!(w.pending_request(),Some(req));
        assert_eq!(w.memory(),m);
        for &key in &keys[1..]{w.stage(req,key,cold(&reg,key,0).bytes()).unwrap();}
        let m=w.memory();assert_eq!((m.resident_count,m.staged_count),(9,3));
        assert_eq!(m.peak_retained_payload_bytes,12*HOT_BYTES);assert_eq!(m.peak_reserved_payloads,13);
        assert!(m.peak_reserved_payload_bytes<=m.limits.max_owned_payload_bytes);
        w.commit(req).unwrap();assert_eq!(w.memory().staged_count,0);assert_eq!(w.memory().resident_count,9);
    }
    #[test]fn dirty_readback_pin_and_reload_no_silent_loss(){
        let reg=Registry::new(&["native_demo:tile"]).unwrap();let mut w=Owner::<true>::new(&reg,1,0,lim(9,19)).unwrap();
        fill(&mut w,&reg,k(0,0),0,Format::Mcc1);let leaving=k(-1,0);let overlap=k(0,0);
        let old=w.entry(leaving).unwrap().stamp;let old_bytes=w.snapshot(old).unwrap();
        let pending=w.begin_move(k(1,0),Format::Mcc1).unwrap();let pending_key=w.incoming(pending).unwrap()[0];w.stage(pending,pending_key,cold(&reg,pending_key,0).bytes()).unwrap();
        let changed=w.edit_line(old,7,"native_demo:tile").unwrap();assert_ne!(changed,old);assert_eq!(w.pending_request(),None);
        assert_eq!(w.stage(pending,pending_key,cold(&reg,pending_key,0).bytes()),Err(Error::Stale));
        assert_eq!(w.begin_move(k(1,0),Format::Mcc1),Err(Error::Planner(residency::Error::Dirty)));
        assert_eq!(w.acknowledge_saved(old,old_bytes.bytes()),Err(Error::Stale));assert_eq!(w.acknowledge_saved(changed,old_bytes.bytes()),Err(Error::SaveMismatch));
        assert!(w.entry(leaving).unwrap().dirty);
        let saved=w.snapshot(changed).unwrap();w.acknowledge_saved(changed,saved.bytes()).unwrap();
        w.set_pinned(changed,true).unwrap();assert_eq!(w.begin_move(k(1,0),Format::Mcc1),Err(Error::Planner(residency::Error::Pin)));
        w.set_pinned(changed,false).unwrap();
        let s=w.entry(overlap).unwrap().stamp;let ov=w.edit_line(s,11,"native_demo:tile").unwrap();w.set_pinned(ov,true).unwrap();
        fill(&mut w,&reg,k(1,0),0,Format::Mcc1);assert_eq!(w.get(leaving,7),Ok(None));assert_eq!(w.entry(overlap).unwrap().stamp,ov);
        assert!(w.entry(overlap).unwrap().dirty);assert!(w.entry(overlap).unwrap().pinned);
        // Explicit memory-only caller store/readback supplies exact saved
        // bytes for reloaded section; no physical durability inference.
        let req=w.begin_move(k(0,0),Format::Mcc1).unwrap();let keys=w.incoming(req).unwrap().to_vec();
        for key in keys{if key==leaving{w.stage(req,key,saved.bytes()).unwrap()}else{w.stage(req,key,cold(&reg,key,0).bytes()).unwrap()}}
        w.commit(req).unwrap();assert_eq!(w.get(leaving,7),Ok(reg.parse_line("native_demo:tile").ok()));
        assert_ne!(w.entry(leaving).unwrap().stamp.generation,changed.generation);
        assert_eq!(w.edit_line(changed,7,"minecraft:air"),Err(Error::Stale));
        let now=w.entry(leaving).unwrap().stamp;let before=w.memory();
        assert!(w.edit_line(now,7,"native_demo:invalid").is_err());assert_eq!(w.memory(),before);assert_eq!(w.entry(leaving).unwrap().stamp,now);
        assert_eq!(w.edit_line(now,7,"native_demo:tile"),Ok(now));assert_eq!(w.entry(leaving).unwrap().stamp,now);
    }
    #[test]fn randomized_real_payload_parity_and_instance_stale(){
        let reg=Registry::new(&["native_demo:tile"]).unwrap();let(mut a,mut b)=(Owner::<false>::new(&reg,2,1,lim(25,51)).unwrap(),Owner::<true>::new(&reg,2,1,lim(25,51)).unwrap());
        let mut store:BTreeMap<Key,ColdSection>=BTreeMap::new();
        let mut c=k(0,0);let mut rng=0xf9b54a02u64;
        for t in 0..100{
            rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;
            c=if t%17==0{k((rng%41)as i32-20,((rng>>16)%41)as i32-20)}else{k(c.x+(rng%3)as i32-1,c.z+((rng>>8)%3)as i32-1)};
            let x=a.begin_move(c,Format::Mcc1).unwrap();let y=b.begin_move(c,Format::Mcc1).unwrap();let keys=a.incoming(x).unwrap().to_vec();
            assert_eq!(keys,b.incoming(y).unwrap());assert_eq!(b.incoming(x),Err(Error::Stale));
            for key in keys{let v=store.entry(key).or_insert_with(||cold(&reg,key,1));
                a.stage(x,key,v.bytes()).unwrap();b.stage(y,key,v.bytes()).unwrap();}
            a.commit(x).unwrap();b.commit(y).unwrap();
            for x in c.x-2..=c.x+2{for z in c.z-2..=c.z+2{let key=k(x,z);let u=a.view(key).unwrap();let v=b.view(key).unwrap();
                assert_eq!(u.cells,v.cells);assert_eq!(u.cells,&raw(&reg,key));assert_eq!(u.stamp.generation,v.stamp.generation);assert_eq!(u.origin,v.origin);}}
            assert_eq!(a.memory().resident_count,25);assert_eq!(b.memory().resident_count,25);
            assert!(b.memory().peak_reserved_payload_bytes<=b.memory().limits.max_owned_payload_bytes);
        }
    }
}

#[cfg(test)]#[path="lookup_tests.rs"]mod lookup_tests;
