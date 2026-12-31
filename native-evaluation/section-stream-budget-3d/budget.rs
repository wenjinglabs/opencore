// SPDX-License-Identifier: Apache-2.0
//! Conservative logical payload reservations around the exact 3D MCC1
//! owner. Authoritative owner remains synchronous/single mutable borrower.
//! Encoded worker leases may live on other threads. Cancel never claims
//! their buffers were freed until actual Drop. No renderer/IO/production.
use super::*;
use std::sync::{Arc,Mutex,MutexGuard};

pub const JOB_CAP:usize=8;
pub const BUDGET_MAX_BYTES:usize=16*1024*1024;
pub const BUDGET_MAX_SLOTS:usize=1024;
pub const WIRE_BYTES:usize=codec::MAX_BYTES;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct BudgetLimits{pub bytes:usize,pub slots:usize,pub jobs:usize}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct BudgetStats{
    pub current_bytes:usize,pub current_slots:usize,pub current_jobs:usize,
    pub peak_bytes:usize,pub peak_slots:usize,pub peak_jobs:usize,pub limits:BudgetLimits,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum BudgetError{Budget,DuplicateJob,ForeignJob,EmptyJob,JobFilled,Allocation,Invariant,Owner(OwnerError)}
impl From<OwnerError> for BudgetError{fn from(e:OwnerError)->Self{Self::Owner(e)}}
impl From<Error> for BudgetError{fn from(e:Error)->Self{Self::Owner(OwnerError::Planner(e))}}
impl From<codec::Error> for BudgetError{fn from(e:codec::Error)->Self{Self::Owner(OwnerError::Codec(e))}}
type BR<T>=Result<T,BudgetError>;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct JobTag{ticket:Ticket,key:Key}
struct Ledger{stats:BudgetStats,jobs:[Option<JobTag>;JOB_CAP]}
#[derive(Clone)]
struct Pool(Arc<Mutex<Ledger>>);
impl Pool{
    fn new(limits:BudgetLimits)->BR<Self>{
        if limits.bytes==0||limits.bytes>BUDGET_MAX_BYTES||limits.slots==0||limits.slots>BUDGET_MAX_SLOTS||!(1..=JOB_CAP).contains(&limits.jobs){return Err(BudgetError::Budget)}
        Ok(Self(Arc::new(Mutex::new(Ledger{stats:BudgetStats{current_bytes:0,current_slots:0,current_jobs:0,peak_bytes:0,peak_slots:0,peak_jobs:0,limits},jobs:[None;JOB_CAP]}))))
    }
    fn lock(&self)->MutexGuard<'_,Ledger>{self.0.lock().unwrap_or_else(|e|e.into_inner())}
    fn stats(&self)->BudgetStats{self.lock().stats}
    fn same(&self,other:&Self)->bool{Arc::ptr_eq(&self.0,&other.0)}
    fn reserve(&self,bytes:usize,slots:usize,job:Option<JobTag>)->BR<Lease>{
        let mut l=self.lock();
        let slot=if let Some(tag)=job{
            if l.jobs.iter().any(|x|*x==Some(tag)){return Err(BudgetError::DuplicateJob)}
            Some(l.jobs.iter().position(Option::is_none).ok_or(BudgetError::Budget)?)
        }else{None};
        let old=l.stats;
        let b=old.current_bytes.checked_add(bytes).ok_or(BudgetError::Budget)?;
        let s=old.current_slots.checked_add(slots).ok_or(BudgetError::Budget)?;
        let j=old.current_jobs.checked_add(usize::from(job.is_some())).ok_or(BudgetError::Budget)?;
        if b>old.limits.bytes||s>old.limits.slots||j>old.limits.jobs{return Err(BudgetError::Budget)}
        if let Some(i)=slot{l.jobs[i]=job}
        l.stats.current_bytes=b;l.stats.current_slots=s;l.stats.current_jobs=j;
        l.stats.peak_bytes=old.peak_bytes.max(b);l.stats.peak_slots=old.peak_slots.max(s);l.stats.peak_jobs=old.peak_jobs.max(j);
        drop(l);Ok(Lease{pool:self.clone(),bytes,slots,job})
    }
}
/// Non-clonable lease, private construction. Payload fields must be dropped
/// BEFORE lease field (declaration order or explicit scope).
struct Lease{pool:Pool,bytes:usize,slots:usize,job:Option<JobTag>}
impl Drop for Lease{
    fn drop(&mut self){
        let mut l=self.pool.lock();
        if let Some(tag)=self.job{
            let i=l.jobs.iter().position(|x|*x==Some(tag)).expect("owned live job");
            l.jobs[i]=None;l.stats.current_jobs=l.stats.current_jobs.checked_sub(1).expect("job accounting");
        }
        l.stats.current_bytes=l.stats.current_bytes.checked_sub(self.bytes).expect("byte accounting");
        l.stats.current_slots=l.stats.current_slots.checked_sub(self.slots).expect("slot accounting");
    }
}
/// Read-only observer may outlive owner/worker; cannot reserve/release.
#[derive(Clone)]
pub struct BudgetObserver{pool:Pool}
impl BudgetObserver{pub fn stats(&self)->BudgetStats{self.pool.stats()}}
enum Input{Canonical(ColdSection),Raw(Box<[u8]>)}
/// Each admitted in-flight job holds worst-case encoded wire backing even
/// before input exists. It is not a cancellation token that refunds memory.
/// Must not clone/forget buffers behind the coordinator. Dropping a stale
/// job releases its own private data *then* reservation.
pub struct EncodedJob{
    input:Option<Input>,lease:Lease,tag:JobTag,fingerprint:[u8;32],
}
impl EncodedJob{
    pub fn ticket(&self)->Ticket{self.tag.ticket}
    pub fn key(&self)->Key{self.tag.key}
    pub fn actual_bytes(&self)->usize{self.bytes().map_or(0,<[u8]>::len)}
    fn bytes(&self)->Option<&[u8]>{match self.input.as_ref()?{Input::Canonical(x)=>Some(x.bytes()),Input::Raw(x)=>Some(x)}}
    /// Trusted original worker may render/generate cells into bounded
    /// caller scratch; registry and expected origin are pinned here.
    /// All encoded retained bytes are covered by the preexisting lease.
    pub fn encode(&mut self,registry:&Registry,cells:&[u16;HOT_CELLS])->BR<()>{
        if self.input.is_some(){return Err(BudgetError::JobFilled)}
        if registry.fingerprint()!=self.fingerprint{return Err(OwnerError::RegistryMismatch.into())}
        let x=ColdSection::encode(registry,self.fingerprint,owned_origin(self.tag.key),cells)?;
        if x.backing_bytes()>WIRE_BYTES{return Err(BudgetError::Invariant)}
        self.input=Some(Input::Canonical(x));Ok(())
    }
    /// Copy one bounded untrusted encoded result. External caller backing
    /// is NOT owned by this gate. Exact full validation occurs in stage.
    pub fn fill_bytes(&mut self,bytes:&[u8])->BR<()>{
        if self.input.is_some(){return Err(BudgetError::JobFilled)}
        if bytes.len()>WIRE_BYTES{return Err(BudgetError::Budget)}
        let mut v=Vec::new();v.try_reserve_exact(bytes.len()).map_err(|_|BudgetError::Allocation)?;
        if v.capacity()!=bytes.len(){return Err(BudgetError::Budget)}
        v.extend_from_slice(bytes);self.input=Some(Input::Raw(v.into_boxed_slice()));Ok(())
    }
}
struct PendingLease{ticket:Ticket,_lease:Lease}
/// Snapshot is charged until actual drop; exact bytes, not a durable receipt.
pub struct LeasedSnapshot{snapshot:ColdSection,lease:Lease,stamp:Entry}
impl LeasedSnapshot{pub fn bytes(&self)->&[u8]{self.snapshot.bytes()}pub fn stamp(&self)->Entry{self.stamp}}
/// Only this wrapper exposes mutation. Owner field drops all resident and
/// staged payloads before resident/pending reservations release.
pub struct BudgetedOwner<'r>{
    owner:PayloadOwner<'r>,_resident:Lease,pending:Option<PendingLease>,pool:Pool,
}
impl<'r> BudgetedOwner<'r>{
    /// Original-only sequential bootstrap. Same exact pinned owner
    /// owned_decode/Window/new slot initialization/metadata checks. Each
    /// trusted source fills one stack raw section, encode creates one
    /// private MCC1, actual decode validates and creates its hot box.
    /// Reserve all final resident hot + one encoded + one codec copy up
    /// front; no full-frame encoded Vec batch or untracked job input.
    pub fn new_original<F:FnMut(Key,&mut [u16;HOT_CELLS])>(
        registry:&'r Registry,frame:Frame,limits:BudgetLimits,mut source:F
    )->BR<Self>{
        let n=frame.shape.count();let pool=Pool::new(limits)?;
        let resident=pool.reserve(n.checked_mul(HOT_BYTES).ok_or(BudgetError::Budget)?,n,None)?;
        let init=pool.reserve(2*WIRE_BYTES,2,None)?;
        let mut hot=owned_vec(n)?;
        for key in frame.keys(){
            let mut cells=[0u16;HOT_CELLS];source(key,&mut cells);
            let input=ColdSection::encode(registry,registry.fingerprint(),owned_origin(key),&cells)?;
            let i=frame.shape.index(key);if hot[i].is_some(){return Err(BudgetError::Invariant)}
            hot[i]=Some(owned_decode(registry,key,input.bytes())?);
            // input and codec parse copy are gone by next iteration.
        }
        let tags=[0u32;392];let owner_limits=OwnerLimits{
            max_payloads:2*n+1,max_payload_bytes:2*n*HOT_BYTES+WIRE_BYTES,
        };
        let window=Window::new(frame,&tags[..n],owner_limits.max_payloads-1)?;
        let peak_metadata=window.backing()+hot.capacity()*size_of::<Option<OwnedHot>>();
        let owner=PayloadOwner{registry,window,hot,pending:None,limits:owner_limits,
            peak_retained:n*HOT_BYTES,peak_reserved_count:n+1,peak_reserved:n*HOT_BYTES+WIRE_BYTES,peak_metadata};
        drop(init);
        Ok(Self{owner,_resident:resident,pending:None,pool})
    }
    pub fn observer(&self)->BudgetObserver{BudgetObserver{pool:self.pool.clone()}}
    pub fn budget(&self)->BudgetStats{self.pool.stats()}
    pub fn owner_memory(&self)->OwnerMemory{self.owner.memory()}
    pub fn frame(&self)->Frame{self.owner.frame()}
    pub fn epoch(&self)->u64{self.owner.epoch()}
    pub fn entry(&self,k:Key)->Option<Entry>{self.owner.entry(k)}
    pub fn view(&self,k:Key)->Option<OwnedView<'_>>{self.owner.view(k)}
    pub fn pending_ticket(&self)->Option<Ticket>{self.owner.pending_ticket()}
    pub fn incoming(&self,t:Ticket)->BR<&[Key]>{Ok(self.owner.incoming(t)?)}
    fn pending_check(&self,t:Ticket)->BR<()>{
        if self.pending.as_ref().is_none_or(|p|p.ticket!=t){return Err(OwnerError::Stale.into())}
        Ok(())
    }
    /// Preserve old plan and all resident/staged data if new reservation or
    /// exact planner begin fails. Conservative old + new reservation during
    /// supersession; caller may explicitly cancel old first, but any live
    /// external job for it remains charged.
    pub fn begin(&mut self,target:Frame)->BR<Ticket>{
        let current=self.owner.frame();
        if target.shape!=current.shape{return Err(Error::Bounds.into())}
        if target==current{return Err(Error::NoChange.into())}
        // Same exact refusal order as actual owner; no new allocation.
        for e in self.owner.window.slots.iter().flatten(){
            if !target.contains(e.key){
                if e.dirty{return Err(Error::Dirty.into())}
                if e.pinned{return Err(Error::Pinned.into())}
            }
        }
        let n=target.keys().filter(|&k|!current.contains(k)).count();
        let lease=self.pool.reserve(n.checked_mul(HOT_BYTES).ok_or(BudgetError::Budget)?,n,None)?;
        let ticket=self.owner.begin(target)?;
        // Old actual staged payloads dropped by owner before old lease.
        self.pending=Some(PendingLease{ticket,_lease:lease});Ok(ticket)
    }
    /// Cancellation returns only internal staged/hot reservation. It does
    /// not zero live job counts, revoke memory, or wait for worker completion.
    pub fn cancel(&mut self,t:Ticket)->BR<()>{
        self.pending_check(t)?;self.owner.cancel(t)?;self.pending=None;Ok(())
    }
    /// Reserve the wire backing before worker obtains/encodes the result.
    /// One job per exact ticket/key, distinct canceled tickets may coexist.
    pub fn reserve_job(&self,t:Ticket,k:Key)->BR<EncodedJob>{
        self.pending_check(t)?;
        let plan=self.owner.checked_pending(t)?;
        let i=self.owner.incoming(t)?.binary_search(&k).map_err(|_|OwnerError::Origin)?;
        if plan.staged[i].is_some(){return Err(OwnerError::Duplicate.into())}
        let tag=JobTag{ticket:t,key:k};
        let lease=self.pool.reserve(WIRE_BYTES,1,Some(tag))?;
        Ok(EncodedJob{input:None,lease,tag,fingerprint:self.owner.registry.fingerprint()})
    }
    /// Actual exact owner stage: pre-reserved incoming hot + retained
    /// worker input + separate one codec copy. Job remains physically/live
    /// logically charged until caller drops it, success or failure.
    pub fn stage(&mut self,job:&EncodedJob)->BR<()>{
        if !self.pool.same(&job.lease.pool){return Err(BudgetError::ForeignJob)}
        self.pending_check(job.tag.ticket)?;
        let p=self.owner.checked_pending(job.tag.ticket)?;
        let i=self.owner.incoming(job.tag.ticket)?.binary_search(&job.tag.key).map_err(|_|OwnerError::Origin)?;
        if p.staged[i].is_some(){return Err(OwnerError::Duplicate.into())}
        let bytes=job.bytes().ok_or(BudgetError::EmptyJob)?;
        let scratch=self.pool.reserve(WIRE_BYTES,1,None)?;
        self.owner.stage(job.tag.ticket,job.tag.key,bytes)?;
        drop(scratch);Ok(())
    }
    pub fn commit(&mut self,t:Ticket)->BR<()>{
        self.pending_check(t)?;self.owner.commit(t)?;
        // Actual old hot objects dropped by commit; incoming moved to
        // fixed resident reservation before pending lease releases.
        self.pending=None;Ok(())
    }
    fn sync_canceled(&mut self){if self.owner.pending_ticket().is_none(){self.pending=None}}
    pub fn bound_line(&self,line:&str)->BR<BoundCode>{Ok(self.owner.bound_line(line)?)}
    pub fn edit(&mut self,s:Entry,index:usize,expected:u16,new:BoundCode)->BR<Entry>{
        let next=self.owner.edit(s,index,expected,new)?;
        self.sync_canceled();Ok(next)
    }
    pub fn set_pin(&mut self,s:Entry,pin:bool)->BR<Entry>{
        let next=self.owner.set_pin(s,pin)?;
        self.sync_canceled();Ok(next)
    }
    pub fn snapshot(&mut self,s:Entry)->BR<LeasedSnapshot>{
        self.owner.verified(s)?;let lease=self.pool.reserve(WIRE_BYTES,1,None)?;
        let snapshot=self.owner.snapshot(s)?;
        Ok(LeasedSnapshot{snapshot,lease,stamp:s})
    }
    /// Caller-declared exact synthetic readback; no physical durability.
    /// Readback owned encoded bytes charged independently of codec output
    /// re-created by actual owner acknowledgment.
    pub fn acknowledge_saved(&mut self,s:Entry,readback:&LeasedSnapshot)->BR<Entry>{
        if !self.pool.same(&readback.lease.pool){return Err(BudgetError::ForeignJob)}
        if readback.stamp!=s{return Err(OwnerError::SaveMismatch.into())}
        self.owner.verified(s)?;let scratch=self.pool.reserve(WIRE_BYTES,1,None)?;
        let next=self.owner.acknowledge_saved(s,readback.bytes())?;
        self.sync_canceled();drop(scratch);Ok(next)
    }
}
#[cfg(test)]#[path="tests.rs"]mod budget_tests;
