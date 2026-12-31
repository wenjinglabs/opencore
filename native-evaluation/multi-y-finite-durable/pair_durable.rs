// SPDX-License-Identifier: Apache-2.0
//! Distinct actual whole-pair store authority. No automatic retry/fallback,
//! separate NMIN/SWD2 files, legacy writes, UI or production integration.
use crate::{pair::{self,SnapshotMemory},finite::{self,Session,Horizon,Craft,Placement,Removal},manifest::{Pack,BoundItem},crafting::Inventory,
 owner::{Registry,BudgetLimits},delta::Limits,original::{OriginalSession,Center,Shift,MoveToken,Phase},
 pair_store::{self,PairStore,Loaded,Status},pair_filesdir::{self,AdapterError},digest::Sha256};
use std::fs::File;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{Finite(finite::Error),Pair(pair::Error),Adapter(AdapterError),Store(pair_store::Error),Stale,Busy,Blocked,Invariant,Readback,Confirm}
type R<T>=Result<T,Error>;
impl From<finite::Error> for Error{fn from(e:finite::Error)->Self{Self::Finite(e)}}
impl From<pair::Error> for Error{fn from(e:pair::Error)->Self{Self::Pair(e)}}
impl From<AdapterError> for Error{fn from(e:AdapterError)->Self{Self::Adapter(e)}}
impl From<pair_store::Error> for Error{fn from(e:pair_store::Error)->Self{Self::Store(e)}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Block{Store,Readback,Ack}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Reconcile{CandidateCommitted,OldAuthoritative{dirty:bool}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Info{
 pub finite:finite::Info,pub operation:u64,pub saved_generation:u64,pub saved_delta:u64,pub prior_digest:[u8;32],
 pub blocked:Option<Block>,pub candidate:Option<(u64,[u8;32])>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct SaveReceipt{
 pub generation:u64,pub delta_revision:u64,pub digest:[u8;32],pub changed:bool,pub bytes:usize,
 pub expected_candidate_readback_capacity:usize,pub fresh_proof:SnapshotMemory,pub named_proof_peak:usize,
}
struct Plan{h:Horizon,bytes:Vec<u8>,digest:[u8;32],ack_started:bool}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct DiscardToken{
 serial:u64,h:Horizon,operation:u64,prior_digest:[u8;32],block:Option<Block>,
}
pub fn sha(bytes:&[u8])->[u8;32]{let mut h=Sha256::new();h.update(bytes);h.finish()}
fn bounded(x:&Loaded)->bool{x.bytes.len()<=pair::MAX_BYTES&&x.bytes.capacity()<=pair::MAX_BYTES+1}
fn exact(x:&Loaded,expected:&[u8],generation:u64,delta_revision:u64)->R<()>{
 if !bounded(x)||x.bytes!=expected||x.info.generation!=generation||x.info.delta_revision!=delta_revision{return Err(Error::Readback)}Ok(())
}
pub struct Durable<'r>{session:Session<'r>,store:PairStore<'r>,expected:Vec<u8>,saved_generation:u64,saved_delta:u64,prior_digest:[u8;32],
 operation:u64,blocked:Option<Block>,pending:Option<Plan>,consent_serial:u64,consent:Option<DiscardToken>}
impl<'r> Durable<'r>{
 pub fn create(parent:File,p:&'r Pack,reg:&'r Registry,seed:i32,world:[u8;16],c:Center,feet:[f32;3],budget:BudgetLimits,limits:Limits,inventory:Inventory)->R<Self>{
  // Validate initial inventory + actual scene/body before filesystem.
  let mut session=Session::new(p,reg,seed,world,c,feet,budget,limits,inventory)?;
  let h=session.horizon();let (bytes,_)=session.snapshot(h)?;
  let mut store=pair_filesdir::open_app_files_dir(parent,p,reg,seed,world,limits)?;
  let commit=store.create(&bytes)?;if commit.generation!=1||!commit.changed{return Err(Error::Readback)}
  let x=store.resync_ready_exact(&bytes)?;exact(&x,&bytes,1,1)?;
  session.ack_after_durable_pair(1,1)?;
  Ok(Self::assembled(session,store,x))
 }
 pub fn open(parent:File,p:&'r Pack,reg:&'r Registry,seed:i32,world:[u8;16],c:Center,feet:[f32;3],budget:BudgetLimits,limits:Limits)->R<Self>{
  let store=pair_filesdir::open_app_files_dir(parent,p,reg,seed,world,limits)?;
  let initial=store.load()?;if !bounded(&initial){return Err(Error::Readback)}
  // Explicit Ready open re-establishes actual fsync of complete primary
  // and its directory, no content rewrite or previous/pending fallback.
  let x=store.resync_ready_exact(&initial.bytes)?;drop(initial);
  let session=Session::load(p,reg,seed,world,c,feet,budget,limits,&x.bytes)?;
  let h=session.horizon();exact(&x,&x.bytes,h.generation,h.delta_revision)?;
  let (live,_)=session.snapshot(h)?;if live!=x.bytes{return Err(Error::Readback)}drop(live);
  Ok(Self::assembled(session,store,x))
 }
 fn assembled(session:Session<'r>,store:PairStore<'r>,x:Loaded)->Self{
  Self{session,store,prior_digest:sha(&x.bytes),saved_generation:x.info.generation,saved_delta:x.info.delta_revision,expected:x.bytes,
    operation:1,blocked:None,pending:None,consent_serial:0,consent:None}
 }
 pub fn game(&self)->&OriginalSession<'r>{self.session.game()}
 pub fn inventory(&self)->&Inventory{self.session.inventory()}
 pub fn horizon(&self)->Horizon{self.session.horizon()}
 pub fn info(&self)->Info{Info{finite:self.session.info(),operation:self.operation,saved_generation:self.saved_generation,saved_delta:self.saved_delta,prior_digest:self.prior_digest,
   blocked:self.blocked,candidate:self.pending.as_ref().map(|p|(p.h.generation,p.digest))}}
 pub fn disk_status(&self)->R<Status>{Ok(self.store.status()?)}
 fn exact_scope(&self,h:Horizon,op:u64)->R<()>{if h!=self.horizon()||op!=self.operation{Err(Error::Stale)}else{Ok(())}}
 fn ready(&self)->R<()>{if self.blocked.is_some(){Err(Error::Blocked)}else{Ok(())}}
 fn next_op(&mut self)->R<()>{self.operation=self.operation.checked_add(1).ok_or(Error::Invariant)?;self.consent=None;Ok(())}
 // Explicit operations only; no mutation/readback bypass. Block all local
 // controls while disk outcome unresolved so live candidate scope is exact.
 pub fn craft_named(&mut self,h:Horizon,name:&str)->R<Craft>{self.ready()?;Ok(self.session.craft_named(h,name)?)}
 pub fn place_ray(&mut self,h:Horizon,item:BoundItem)->R<Option<Placement>>{self.ready()?;Ok(self.session.place_ray(h,item)?)}
 pub fn remove_ray_no_drop(&mut self,h:Horizon)->R<Option<Removal>>{self.ready()?;Ok(self.session.remove_ray_no_drop(h)?)}
 pub fn step(&mut self,h:Horizon,dt:f32,s:f32,f:f32)->R<()>{self.ready()?;Ok(self.session.step(h,dt,s,f)?)}
 pub fn look(&mut self,h:Horizon,yaw:f32,pitch:f32)->R<()>{self.ready()?;Ok(self.session.look(h,yaw,pitch)?)}
 pub fn jump(&mut self,h:Horizon,dt:f32,s:f32,f:f32)->R<()>{self.ready()?;Ok(self.session.jump(h,dt,s,f)?)}
 pub fn teleport_current(&mut self,h:Horizon,feet:[f32;3])->R<()>{self.ready()?;Ok(self.session.teleport_current(h,feet)?)}
 pub fn begin_shift(&mut self,h:Horizon,d:Shift)->R<MoveToken>{self.ready()?;Ok(self.session.begin_shift(h,d)?)}
 pub fn begin_teleport(&mut self,h:Horizon,c:Center,f:[f32;3])->R<MoveToken>{self.ready()?;Ok(self.session.begin_teleport(h,c,f)?)}
 pub fn stage_next(&mut self,h:Horizon,t:MoveToken)->R<bool>{self.ready()?;Ok(self.session.stage_next(h,t)?)}
 pub fn commit(&mut self,h:Horizon,t:MoveToken)->R<()>{self.ready()?;Ok(self.session.commit(h,t)?)}
 pub fn cancel(&mut self,h:Horizon,t:MoveToken)->R<()>{self.ready()?;Ok(self.session.cancel(h,t)?)}
 // Diagnostic immutable bytes; never a save receipt. Caller retains memory.
 pub fn snapshot(&self,h:Horizon)->R<Vec<u8>>{Ok(self.session.snapshot(h)?.0)}
 fn finish(&mut self,x:Loaded,changed:bool)->R<SaveReceipt>{
  self.blocked=Some(Block::Readback);
  let plan=self.pending.as_ref().ok_or(Error::Invariant)?;let h=self.horizon();
  if exact(&x,&plan.bytes,plan.h.generation,plan.h.delta_revision).is_err()||sha(&x.bytes)!=plan.digest||
    h.owner!=plan.h.owner||h.scene_revision!=plan.h.scene_revision||h.generation!=plan.h.generation||h.delta_revision!=plan.h.delta_revision||
    (!plan.ack_started&&h.owner_epoch!=plan.h.owner_epoch)||h.owner_epoch<plan.h.owner_epoch{return Err(Error::Readback)}
  // Re-prove actual *both* live payloads exact after publication and before
  // any stamped ACK. All controls/stock/edit/shift frozen while blocked.
  let (live,fresh)=self.session.snapshot(h)?;if live!=x.bytes{return Err(Error::Readback)}drop(live);
  let retained=self.expected.capacity()+plan.bytes.capacity()+x.bytes.capacity();
  let receipt=SaveReceipt{generation:h.generation,delta_revision:h.delta_revision,digest:plan.digest,changed,bytes:x.bytes.len(),
    expected_candidate_readback_capacity:retained,fresh_proof:fresh,named_proof_peak:retained+fresh.named_external_peak};
  self.pending.as_mut().unwrap().ack_started=true;self.blocked=Some(Block::Ack);
  // Frozen actual SWD2 validates whole resident state, then per-stamp exact
  // owner ACK. Partial failure cannot advance saved pair generation.
  self.session.ack_after_durable_pair(h.generation,h.delta_revision)?;
  // Only infallible publication of durable horizon remains.
  self.expected=x.bytes;self.saved_generation=receipt.generation;self.saved_delta=receipt.delta_revision;self.prior_digest=receipt.digest;
  self.pending=None;self.blocked=None;Ok(receipt)
 }
 /// Exact operation and current CPU horizon + exact prior digest from
 /// retained authoritative bytes. Actual compare-and-swap is FULL bytes,
 /// not a digest, not generation-only; one primary rename for both payloads.
 pub fn save(&mut self,h:Horizon,op:u64,prior:[u8;32])->R<SaveReceipt>{
  self.ready()?;self.exact_scope(h,op)?;
  if self.prior_digest!=prior{return Err(Error::Stale)}
  if self.session.info().opened_generation!=self.saved_generation{return Err(Error::Invariant)}
  let(bytes,_)=self.session.snapshot(h)?;let digest=sha(&bytes);self.next_op()?;
  self.pending=Some(Plan{h,bytes,digest,ack_started:false});self.blocked=Some(Block::Store);
  let plan=self.pending.as_ref().unwrap();
  let c=self.store.update(&self.expected,&plan.bytes)?;
  self.blocked=Some(Block::Readback);
  if c.generation!=h.generation||c.changed!=(self.expected!=plan.bytes){return Err(Error::Readback)}
  let read=self.store.resync_ready_exact(&plan.bytes)?;self.finish(read,c.changed)
 }
 /// Explicit uncertainty reconciliation: only exact known candidate or
 /// exact known old Ready bytes; resync without mutation. No auto retry,
 /// staging cleanup/fallback. Once any ACK started, an old-primary result
 /// is not accepted (possibly partial dirty metadata was acknowledged).
 pub fn reconcile(&mut self,h:Horizon,op:u64)->R<Reconcile>{
  if self.blocked.is_none(){return Err(Error::Invariant)}
  self.exact_scope(h,op)?;self.next_op()?;
  let x=self.store.load()?;if !bounded(&x){return Err(Error::Readback)}
  let plan=self.pending.as_ref().ok_or(Error::Invariant)?;
  if x.bytes==plan.bytes{
   let changed=self.expected!=x.bytes;drop(x);let exact=self.store.resync_ready_exact(&plan.bytes)?;
   self.finish(exact,changed)?;return Ok(Reconcile::CandidateCommitted)
  }
  if !plan.ack_started&&exact(&x,&self.expected,self.saved_generation,self.saved_delta).is_ok()&&sha(&x.bytes)==self.prior_digest{
   drop(x);let exact=self.store.resync_ready_exact(&self.expected)?;
   if !bounded(&exact)||exact.bytes!=self.expected||sha(&exact.bytes)!=self.prior_digest{return Err(Error::Readback)}
   self.pending=None;self.blocked=None;return Ok(Reconcile::OldAuthoritative{dirty:self.session.info().dirty})
  }
  self.blocked=Some(Block::Readback);Err(Error::Readback)
 }
 pub fn can_close(&self,h:Horizon,op:u64)->R<()>{
  self.exact_scope(h,op)?;self.ready()?;self.session.require_clean_pair(h)?;
  let x=self.store.load()?;exact(&x,&self.expected,self.saved_generation,self.saved_delta)?;
  if sha(&x.bytes)!=self.prior_digest{return Err(Error::Readback)}Ok(())
 }
 pub fn close(self,h:Horizon,op:u64)->Result<(),(Self,Error)>{match self.can_close(h,op){Ok(())=>Ok(()),Err(e)=>Err((self,e))}}
 /// One-use explicit current-scope consent to drop VOLATILE dirty/blocked
 /// state (including releasing cooperative lease), never write/delete/
 /// retry, repair or claim save. This source-only API is not a UI prompt.
 pub fn prepare_discard(&mut self,h:Horizon,op:u64)->R<DiscardToken>{
  self.exact_scope(h,op)?;if self.game().phase()!=Phase::Ready{return Err(Error::Busy)}
  if self.blocked.is_none()&&!self.session.info().dirty{return Err(Error::Invariant)}
  let serial=self.consent_serial.checked_add(1).ok_or(Error::Invariant)?;
  let v=DiscardToken{serial,h,operation:op,prior_digest:self.prior_digest,block:self.blocked};
  self.consent_serial=serial;self.consent=Some(v);Ok(v)
 }
 pub fn confirm_discard(mut self,t:DiscardToken,confirmed:bool)->Result<(),(Self,Error)>{
  if self.consent!=Some(t)||t.h!=self.horizon()||t.operation!=self.operation||t.prior_digest!=self.prior_digest||
    t.block!=self.blocked||self.game().phase()!=Phase::Ready||self.blocked.is_none()&&!self.session.info().dirty{return Err((self,Error::Stale))}
  // Exact canceled consent cannot later be replayed; return the owner.
  self.consent=None;if !confirmed{return Err((self,Error::Confirm))}Ok(())
 }
 #[cfg(test)]pub(crate) fn inject_store(&mut self,p:&'static str,exit:bool){self.store.inject(p,exit)}
 #[cfg(test)]pub(crate) fn fail_ack_test_only(&mut self,n:usize){self.session.fail_ack_test_only(n);}
}
