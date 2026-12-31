// SPDX-License-Identifier: Apache-2.0
//! One leased durable original world. Private bridge ack only after exact
//! authoritative store write/fsync/readback. No synthetic receipt path.
use super::{Session,Frame,MoveMode,EditReceipt,SavePlan,SaveAckMemory,Error as GameError,MAX_SAVE_WIRE};
use crate::{owner::{self,Registry,Key,Limits as OwnerLimits},delta::{self,Identity,Limits as DeltaLimits},generator,
    filesdir::{self,AdapterError},store::{self,DeltaStore,Loaded,Status,Error as StoreError},digest};
use std::fs::File;
type S=DeltaStore<fn(Identity,delta::Key)->u8>;
// Store reads size+1 to prove EOF; exact wire max remains unchanged.
const _:()=assert!(store::MAX_BYTES==MAX_SAVE_WIRE);
const MAX_READ_CAPACITY:usize=store::MAX_BYTES+1;
fn bounded_readback(l:&Loaded)->bool{l.bytes.len()<=MAX_SAVE_WIRE&&l.bytes.capacity()<=MAX_READ_CAPACITY}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Game(GameError),Adapter(AdapterError),Store(StoreError),Stale,Blocked,Readback,ConfirmRequired,RecoveryResolved,GlActive,GlContext,Invariant}
impl From<GameError> for Error{fn from(e:GameError)->Self{Self::Game(e)}}
impl From<AdapterError> for Error{fn from(e:AdapterError)->Self{Self::Adapter(e)}}
impl From<StoreError> for Error{fn from(e:StoreError)->Self{Self::Store(e)}}
type R<T>=Result<T,Error>;
pub fn sha256(bytes:&[u8])->[u8;32]{let mut h=digest::Sha256::new();h.update(bytes);h.finish()}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum BlockReason{Store,Readback,Ack}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Reconcile{CandidateCommitted,OldAuthoritative{dirty:bool}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Info{
    pub lease:u64,pub operation:u64,pub live_revision:u64,pub saved_revision:u64,
    pub last_verified_revision:u64,pub last_verified_digest:[u8;32],pub delta_entries:usize,
    pub blocked:Option<BlockReason>,pub pending_revision:Option<u64>,pub pending_digest:Option<[u8;32]>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct SaveReceipt{
    pub revision:u64,pub changed:bool,pub old_digest:[u8;32],pub digest:[u8;32],
    pub readback_bytes:usize,pub bridge_bound:SaveAckMemory,
    // Old authoritative bytes, loaded Vec extra capacity and bridge bounds
    // simultaneous in this final ack. The store's earlier inspection/stage
    // buffers and allocator/stack/PSS are separately bounded by store.
    pub prior_capacity:usize,pub loaded_capacity:usize,pub total_ack_logical_bound:usize,
}
struct Pending{plan:SavePlan,digest:[u8;32],old_digest:[u8;32]}
pub struct DurableSession<'r>{
    game:Session<'r,true>,store:S,owner_limits:OwnerLimits,delta_limits:DeltaLimits,
    expected:Vec<u8>,expected_digest:[u8;32],expected_revision:u64,
    lease:u64,operation:u64,blocked:Option<BlockReason>,pending:Option<Pending>,
}
fn check_loaded(l:&Loaded,id:Identity,revision:u64,entries:usize,exact:&[u8])->R<()>{
    if l.info.identity!=id||l.info.revision!=revision||l.info.entries!=entries||l.bytes!=exact||
       !bounded_readback(l){return Err(Error::Readback)}
    Ok(())
}
fn open_store(parent:File,reg:&Registry,dl:DeltaLimits,seed:i32,world:[u8;16])->R<S>{
    generator::check_limits(dl)?;
    let id=generator::identity(reg,seed,world)?;
    Ok(filesdir::open_app_files_dir(parent,id,dl,generator::base as fn(Identity,delta::Key)->u8)?)
}
impl<'r> DurableSession<'r>{
    /// Explicit exclusive new generated world. Validate Game/pose before
    /// touching namespace; existing/ambiguous/incompatible data not replaced.
    pub fn create(parent:File,reg:&'r Registry,frame:Frame,ol:OwnerLimits,dl:DeltaLimits,seed:i32,world:[u8;16],pose:[f32;3])->R<Self>{
        let game=Session::create(reg,frame,ol,dl,seed,world,pose)?;
        let store=open_store(parent,reg,dl,seed,world)?;
        Self::finish_create(game,store,ol,dl)
    }
    fn finish_create(mut game:Session<'r,true>,mut store:S,ol:OwnerLimits,dl:DeltaLimits)->R<Self>{
        let plan=game.prepare_save(1)?;
        let commit=store.create(plan.bytes())?;
        if commit.revision!=1||!commit.changed{return Err(Error::Readback)}
        // Store internally syncs and exact-verifies primary; then adapter
        // independently reloads authoritative Ready primary before ack.
        let loaded=store.load()?;
        check_loaded(&loaded,game.delta_identity(),1,0,plan.bytes())?;
        game.acknowledge_exact_readback(&plan,&loaded.bytes)?;
        Self::assembled(game,store,ol,dl,loaded)
    }
    /// Explicit load only Ready authoritative primary. No previous/pending
    /// fallback or implicit create. Invalid saved spawn refuses unchanged.
    pub fn open(parent:File,reg:&'r Registry,frame:Frame,ol:OwnerLimits,dl:DeltaLimits,seed:i32,world:[u8;16],pose:[f32;3])->R<Self>{
        let store=open_store(parent,reg,dl,seed,world)?;
        let loaded=store.load()?;
        if loaded.info.identity!=store.identity()||!bounded_readback(&loaded){return Err(Error::Readback)}
        let game=Session::open_checked_readback(reg,frame,ol,dl,loaded.info.identity,&loaded.bytes,pose)?;
        check_loaded(&loaded,game.delta_identity(),game.delta_revision(),game.delta_entries().len(),&loaded.bytes)?;
        game.verify_resident()?;
        Self::assembled(game,store,ol,dl,loaded)
    }
    fn assembled(game:Session<'r,true>,store:S,ol:OwnerLimits,dl:DeltaLimits,loaded:Loaded)->R<Self>{
        let lease=game.window_identity()?;let expected_digest=sha256(&loaded.bytes);let expected_revision=loaded.info.revision;
        Ok(Self{game,store,owner_limits:ol,delta_limits:dl,expected:loaded.bytes,expected_digest,expected_revision,lease,operation:1,blocked:None,pending:None})
    }
    fn next_operation(&mut self)->R<()>{self.operation=self.operation.checked_add(1).ok_or(Error::Invariant)?;Ok(())}
    fn ready(&self)->R<()>{if self.blocked.is_some(){Err(Error::Blocked)}else{Ok(())}}
    pub fn info(&self)->Info{
        Info{lease:self.lease,operation:self.operation,live_revision:self.game.delta_revision(),saved_revision:self.game.saved_revision(),
            last_verified_revision:self.expected_revision,last_verified_digest:self.expected_digest,delta_entries:self.game.delta_entries().len(),
            blocked:self.blocked,pending_revision:self.pending.as_ref().map(|p|p.plan.revision()),pending_digest:self.pending.as_ref().map(|p|p.digest)}
    }
    /// Read-only renderer access. No public mutable owner/Delta/session.
    pub fn game(&self)->&Session<'r,true>{&self.game}
    pub fn disk_status(&self)->R<Status>{Ok(self.store.status()?)}
    pub fn movement(&mut self,dt:f32,s:f32,f:f32,yaw:f32,pitch:f32,jump:bool)->R<()>{
        // Read-only movement can continue in the same committed window
        // while publication is unresolved; no new edit/shift/save.
        Ok(self.game.movement(dt,s,f,yaw,pitch,jump)?)
    }
    pub fn select(&mut self,id:i32)->R<()>{Ok(self.game.select(id)?)}
    pub fn edit_ray(&mut self,expected:u64,action:u32)->R<Option<EditReceipt>>{self.ready()?;Ok(self.game.edit_ray(expected,action)?)}
    pub fn move_window(&mut self,center:Key,mode:MoveMode)->R<()>{self.ready()?;Ok(self.game.move_window(center,mode)?)}
    fn finish_candidate(&mut self,loaded:Loaded,changed:bool)->R<SaveReceipt>{
        // Publication may already have happened: fail closed on every path.
        self.blocked=Some(BlockReason::Ack);
        let p=self.pending.as_ref().ok_or(Error::Invariant)?;
        if let Err(e)=check_loaded(&loaded,self.game.delta_identity(),p.plan.revision(),self.game.delta_entries().len(),p.plan.bytes()){
            self.blocked=Some(BlockReason::Readback);return Err(e)
        }
        if self.game.delta_revision()!=p.plan.revision()||sha256(&loaded.bytes)!=p.digest{
            self.blocked=Some(BlockReason::Readback);return Err(Error::Readback)
        }
        let bridge_bound=match self.game.save_ack_memory_bound(&p.plan,loaded.bytes.len()){
            Ok(v)=>v,Err(e)=>{self.blocked=Some(BlockReason::Ack);return Err(e.into())}
        };
        let prior_capacity=self.expected.capacity();let loaded_capacity=loaded.bytes.capacity();
        let total_ack_logical_bound=bridge_bound.total_logical_bound.checked_add(prior_capacity).and_then(|v|v.checked_add(loaded_capacity-loaded.bytes.len())).ok_or(Error::Invariant)?;
        // No synthetic receipt: exact trusted Ready readback from held lease.
        if let Err(e)=self.game.acknowledge_exact_readback(&p.plan,&loaded.bytes){
            self.blocked=Some(BlockReason::Ack);return Err(e.into())
        }
        let receipt=SaveReceipt{revision:loaded.info.revision,changed,old_digest:p.old_digest,digest:p.digest,
            readback_bytes:loaded.bytes.len(),bridge_bound,prior_capacity,loaded_capacity,total_ack_logical_bound};
        self.expected=loaded.bytes;self.expected_digest=p.digest;self.expected_revision=loaded.info.revision;
        self.pending=None;self.blocked=None;Ok(receipt)
    }
    /// Caller revision/digest guard, but store CAS always compares all prior
    /// authoritative bytes (digest is not authorization or substitute).
    pub fn save(&mut self,expected_revision:u64,expected_old_digest:[u8;32])->R<SaveReceipt>{
        self.ready()?;
        if expected_revision!=self.game.delta_revision()||expected_old_digest!=self.expected_digest{return Err(Error::Stale)}
        let plan=self.game.prepare_save(expected_revision)?;let candidate=sha256(plan.bytes());
        self.next_operation()?;
        self.pending=Some(Pending{plan,digest:candidate,old_digest:self.expected_digest});
        self.blocked=Some(BlockReason::Store);
        // Treat every store failure as publication uncertain at adapter level;
        // no edit/shift/close or automatic retry until explicit readback.
        let result=self.store.update(&self.expected,self.pending.as_ref().unwrap().plan.bytes());
        let commit=match result{Ok(v)=>v,Err(e)=>{self.blocked=Some(BlockReason::Store);return Err(e.into())}};
        if commit.revision!=expected_revision||commit.changed!=(self.expected!=self.pending.as_ref().unwrap().plan.bytes()){
            self.blocked=Some(BlockReason::Readback);return Err(Error::Readback)
        }
        let loaded=match self.store.load(){Ok(v)=>v,Err(e)=>{self.blocked=Some(BlockReason::Readback);return Err(e.into())}};
        self.finish_candidate(loaded,commit.changed)
    }
    /// Explicit reconciliation only. Exact candidate -> ack. Exact old ->
    /// retain dirty live edits and allow separately asked retry. No other
    /// byte stream, backup or staged file accepted. No store mutation.
    pub fn reconcile(&mut self,expected_revision:u64,expected_operation:u64)->R<Reconcile>{
        if self.blocked.is_none(){return Err(Error::Invariant)}
        if expected_revision!=self.game.delta_revision()||expected_operation!=self.operation{return Err(Error::Stale)}
        self.next_operation()?;
        let loaded=self.store.load()?;
        if let Some(p)=self.pending.as_ref(){
            if loaded.bytes==p.plan.bytes(){
                let changed=self.expected!=loaded.bytes;
                self.finish_candidate(loaded,changed)?;return Ok(Reconcile::CandidateCommitted)
            }
        }
        if loaded.bytes==self.expected&&loaded.info.identity==self.game.delta_identity()&&loaded.info.revision==self.expected_revision&&bounded_readback(&loaded)&&sha256(&loaded.bytes)==self.expected_digest{
            // No successful new save acknowledged. Pending candidate is
            // dropped, live dirty revision remains and must be saved anew.
            self.pending=None;self.blocked=None;return Ok(Reconcile::OldAuthoritative{dirty:self.game.can_close().is_err()})
        }
        self.blocked=Some(BlockReason::Readback);Err(Error::Readback)
    }
    /// Explicit confirmed discard -> transactionally rebuild from exact Ready
    /// primary (known old or pending candidate only). No write, no fallback
    /// safe spawn, no silent loss of current Session on failure.
    pub fn discard_reopen(&mut self,confirmed:bool,expected_revision:u64,expected_operation:u64,center:Key,pose:[f32;3])->R<()>{
        if !confirmed{return Err(Error::ConfirmRequired)}
        if expected_revision!=self.game.delta_revision()||expected_operation!=self.operation{return Err(Error::Stale)}
        self.next_operation()?;
        let loaded=match self.store.load(){Ok(v)=>v,Err(e)=>{self.blocked=Some(BlockReason::Readback);return Err(e.into())}};
        let old=loaded.bytes==self.expected&&loaded.info.revision==self.expected_revision;
        let candidate=self.pending.as_ref().is_some_and(|p|loaded.bytes==p.plan.bytes()&&loaded.info.revision==p.plan.revision());
        if loaded.info.identity!=self.game.delta_identity()||(!old&&!candidate)||!bounded_readback(&loaded){
            self.blocked=Some(BlockReason::Readback);return Err(Error::Readback)
        }
        let frame=Frame::new(center,self.game.frame().radius(),0)?;
        let reg=self.game.game.world.registry;
        let next=Session::open_checked_readback(reg,frame,self.owner_limits,self.delta_limits,loaded.info.identity,&loaded.bytes,pose)?;
        check_loaded(&loaded,next.delta_identity(),next.delta_revision(),next.delta_entries().len(),&loaded.bytes)?;
        next.verify_resident()?;
        // Only now publish replacement; old Game held during validated
        // staged rebuild, never two active gameplay controllers.
        let digest=sha256(&loaded.bytes);
        self.game=next;self.expected_digest=digest;self.expected_revision=loaded.info.revision;self.expected=loaded.bytes;
        self.pending=None;self.blocked=None;Ok(())
    }
    pub fn can_close(&self)->R<()>{
        self.ready()?;self.game.can_close()?;
        // Explicit close also verifies still-Ready exact authoritative bytes
        // under held lease. No I/O on movement or edit hot path.
        let l=self.store.load()?;
        if l.info.identity!=self.game.delta_identity()||l.info.revision!=self.expected_revision||l.bytes!=self.expected||
           !bounded_readback(&l)||sha256(&l.bytes)!=self.expected_digest{return Err(Error::Readback)}
        Ok(())
    }
    /// Ownership returned on refusal: exact same cooperative lease retained.
    /// Abrupt process death/RAII drop cannot be prevented by this core API.
    pub fn try_close(mut self)->Result<(),(Self,Error)>{
        match self.can_close(){
            Ok(())=>Ok(()),
            Err(e)=>{if matches!(e,Error::Store(_)|Error::Adapter(_)|Error::Readback){self.blocked=Some(BlockReason::Readback);}Err((self,e))}
        }
    }
}
#[path="../../streaming-edit-durable/recovery.rs"]pub mod recovery;


#[path="android.rs"]pub mod android;
