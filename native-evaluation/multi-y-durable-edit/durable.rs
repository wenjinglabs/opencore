// SPDX-License-Identifier: Apache-2.0
//! Single trusted anchored SWD2 store lease + actual shared multi-Y scene.
use crate::{original::{OriginalSession,Center,Shift,MoveToken,Phase,SessionError,EditSceneError},
 adapter::EditReceipt,owner::{Registry,BudgetLimits},delta::{self,Delta,Identity,Limits},generator::{self,MAX_SAVE_WIRE},
 filesdir::{self,AdapterError},store::{self,DeltaStore,Loaded,Status},digest::Sha256};
use std::fs::File;
type Store=DeltaStore<fn(Identity,delta::Key)->u8>;
const _:()=assert!(store::MAX_BYTES==MAX_SAVE_WIRE);
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{Scene(SessionError),Edit(EditSceneError),Delta(delta::Error),Adapter(AdapterError),Store(store::Error),Stale,Busy,Blocked,Readback,Confirm,Invariant}
impl From<SessionError> for Error{fn from(e:SessionError)->Self{Self::Scene(e)}}
impl From<EditSceneError> for Error{fn from(e:EditSceneError)->Self{Self::Edit(e)}}
impl From<delta::Error> for Error{fn from(e:delta::Error)->Self{Self::Delta(e)}}
impl From<AdapterError> for Error{fn from(e:AdapterError)->Self{Self::Adapter(e)}}
impl From<store::Error> for Error{fn from(e:store::Error)->Self{Self::Store(e)}}
type R<T>=Result<T,Error>;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Block{Store,Readback,Ack}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Reconcile{CandidateCommitted,OldAuthoritative{dirty:bool}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Info{
 pub lease:u64,pub scene_revision:u64,pub operation:u64,pub live:u64,pub saved:u64,pub entries:usize,
 pub prior_revision:u64,pub prior_digest:[u8;32],pub blocked:Option<Block>,pub candidate:Option<(u64,[u8;32])>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct SaveReceipt{
 pub revision:u64,pub digest:[u8;32],pub changed:bool,pub bytes:usize,
 pub named_external_ack_capacity:usize,pub delta_backing:usize,pub owner_budget_peak:usize,
}
struct Plan{lease:u64,identity:Identity,revision:u64,bytes:Vec<u8>,digest:[u8;32]}
pub fn sha(bytes:&[u8])->[u8;32]{let mut h=Sha256::new();h.update(bytes);h.finish()}
fn bounded(l:&Loaded)->bool{l.bytes.len()<=MAX_SAVE_WIRE&&l.bytes.capacity()<=MAX_SAVE_WIRE+1}
fn exact(l:&Loaded,id:Identity,revision:u64,entries:usize,bytes:&[u8])->R<()>{
 if !bounded(l)||l.info.identity!=id||l.info.revision!=revision||l.info.entries!=entries||l.bytes!=bytes{return Err(Error::Readback)}Ok(())
}
fn open_store(parent:File,reg:&Registry,limits:Limits,seed:i32,world:[u8;16])->R<Store>{
 generator::check_limits(limits)?;let id=generator::identity(reg,seed,world)?;
 Ok(filesdir::open_app_files_dir(parent,id,limits,generator::base as fn(Identity,delta::Key)->u8)?)
}
pub struct Durable<'r>{game:OriginalSession<'r>,store:Store,expected:Vec<u8>,expected_revision:u64,expected_digest:[u8;32],operation:u64,blocked:Option<Block>,pending:Option<Plan>}
impl<'r> Durable<'r>{
 pub fn create(parent:File,reg:&'r Registry,center:Center,feet:[f32;3],budget:BudgetLimits,limits:Limits,seed:i32,world:[u8;16])->R<Self>{
  generator::check_limits(limits)?;let delta=Delta::new(generator::identity(reg,seed,world)?,limits)?;
  // Validate all actual resident cells and body before creating namespace.
  let mut game=OriginalSession::new_editable(reg,center,feet,budget,delta)?;
  let plan=Self::prepare(&game,1)?;
  let mut store=open_store(parent,reg,limits,seed,world)?;
  let c=store.create(&plan.bytes)?;if c.revision!=1||!c.changed{return Err(Error::Readback)}
  let x=store.load()?;exact(&x,plan.identity,1,0,&plan.bytes)?;
  game.acknowledge_edit_readback(1)?;
  Ok(Self::assembled(game,store,x))
 }
 pub fn open(parent:File,reg:&'r Registry,center:Center,feet:[f32;3],budget:BudgetLimits,limits:Limits,seed:i32,world:[u8;16])->R<Self>{
  let store=open_store(parent,reg,limits,seed,world)?;let x=store.load()?;
  if !bounded(&x)||x.info.identity!=store.identity(){return Err(Error::Readback)}
  // Explicit open also re-establishes sync for a Ready primary that may
  // have been published before an earlier process exit. No content write.
  let sync=store.resync_ready_exact(&x.bytes)?;drop(x);let x=sync;
  let delta=Delta::decode(&x.bytes,store.identity(),limits,&generator::base)?;
  let game=OriginalSession::new_editable(reg,center,feet,budget,delta)?;
  exact(&x,game.delta()?.identity(),game.delta()?.revision(),game.delta()?.entries().len(),&x.bytes)?;
  game.verify_edit_resident()?;Ok(Self::assembled(game,store,x))
 }
 fn assembled(game:OriginalSession<'r>,store:Store,x:Loaded)->Self{
  Self{game,store,expected_digest:sha(&x.bytes),expected_revision:x.info.revision,expected:x.bytes,operation:1,blocked:None,pending:None}
 }
 pub fn game(&self)->&OriginalSession<'r>{&self.game}
 pub fn info(&self)->Info{let d=self.game.delta().expect("editable constructor");
  Info{lease:self.game.owner_id(),scene_revision:self.game.revision(),operation:self.operation,live:d.revision(),saved:self.game.saved_revision().expect("editable"),entries:d.entries().len(),
   prior_revision:self.expected_revision,prior_digest:self.expected_digest,blocked:self.blocked,candidate:self.pending.as_ref().map(|p|(p.revision,p.digest))}
 }
 pub fn disk_status(&self)->R<Status>{Ok(self.store.status()?)}
 pub fn verify_resident(&self)->R<()>{Ok(self.game.verify_edit_resident()?)}
 pub fn materialize(&self,key:crate::owner::Key)->R<[u8;delta::CELLS]>{Ok(self.game.delta()?.materialize(key.x,key.y,key.z,&generator::base)?)}
 fn ready(&self)->R<()>{if self.blocked.is_some(){Err(Error::Blocked)}else{Ok(())}}
 fn exact_scene(&self,r:u64)->R<()>{if self.game.revision()==r{Ok(())}else{Err(Error::Stale)}}
 fn next_op(&mut self)->R<()>{self.operation=self.operation.checked_add(1).ok_or(Error::Invariant)?;Ok(())}
 pub fn step(&mut self,dt:f32,s:f32,f:f32)->R<()>{Ok(self.game.step(dt,s,f)?)}
 pub fn look(&mut self,yaw:f32,pitch:f32)->R<()>{Ok(self.game.look(yaw,pitch)?)}
 pub fn jump(&mut self,dt:f32,s:f32,f:f32)->R<()>{Ok(self.game.jump(dt,s,f)?)}
 pub fn select(&mut self,id:u8)->R<()>{Ok(self.game.select_edit(id)?)}
 pub fn edit_ray(&mut self,expected_scene:u64,expected_delta:u64,action:u32)->R<Option<EditReceipt>>{
  self.ready()?;self.exact_scene(expected_scene)?;Ok(self.game.edit_ray(expected_delta,action)?)
 }
 // No dirty window move at all, even if edited section is in overlap.
 pub fn begin_shift(&mut self,expected_scene:u64,d:Shift)->R<MoveToken>{self.ready()?;self.exact_scene(expected_scene)?;self.game.clean()?;Ok(self.game.begin_shift(d)?)}
 pub fn begin_teleport(&mut self,expected_scene:u64,center:Center,feet:[f32;3])->R<MoveToken>{self.ready()?;self.exact_scene(expected_scene)?;self.game.clean()?;Ok(self.game.begin_teleport(center,feet)?)}
 pub fn stage_next(&mut self,t:MoveToken)->R<bool>{self.ready()?;Ok(self.game.stage_next(t)?)}
 pub fn commit(&mut self,t:MoveToken)->R<()>{self.ready()?;Ok(self.game.commit(t)?)}
 pub fn cancel(&mut self,t:MoveToken)->R<()>{self.ready()?;Ok(self.game.cancel(t)?)}
 pub fn teleport_current(&mut self,expected_scene:u64,feet:[f32;3])->R<()>{self.exact_scene(expected_scene)?;Ok(self.game.teleport_current(feet)?)}
 fn prepare(game:&OriginalSession<'_>,expected:u64)->R<Plan>{
  if game.phase()!=Phase::Ready{return Err(Error::Busy)}
  let d=game.delta()?;if d.revision()!=expected{return Err(Error::Stale)}
  game.verify_edit_resident()?;let bytes=d.encode(&generator::base)?;
  if bytes.capacity()>MAX_SAVE_WIRE{return Err(Error::Invariant)}
  let digest=sha(&bytes);Ok(Plan{lease:game.owner_id(),identity:d.identity(),revision:expected,bytes,digest})
 }
 fn finish(&mut self,x:Loaded,changed:bool)->R<SaveReceipt>{
  self.blocked=Some(Block::Ack);
  let p=self.pending.as_ref().ok_or(Error::Invariant)?;
  let d=self.game.delta()?;if exact(&x,d.identity(),p.revision,d.entries().len(),&p.bytes).is_err()||sha(&x.bytes)!=p.digest||p.lease!=self.game.owner_id()||p.identity!=d.identity()||d.revision()!=p.revision{
   self.blocked=Some(Block::Readback);return Err(Error::Readback)
  }
  let delta_backing=d.backing();let named_external_ack_capacity=self.expected.capacity().checked_add(p.bytes.capacity()).and_then(|v|v.checked_add(x.bytes.capacity())).ok_or(Error::Invariant)?;
  self.game.acknowledge_edit_readback(p.revision)?; // all materialized cells exact + stamped owner ack; fail closed
  let receipt=SaveReceipt{revision:p.revision,digest:p.digest,changed,bytes:x.bytes.len(),named_external_ack_capacity,delta_backing,owner_budget_peak:self.game.budget().peak_bytes};
  self.expected=x.bytes;self.expected_digest=p.digest;self.expected_revision=p.revision;
  self.blocked=None;self.pending=None;Ok(receipt)
 }
 pub fn save(&mut self,expected:u64,expected_old:[u8;32])->R<SaveReceipt>{
  self.ready()?;if expected_old!=self.expected_digest||self.game.delta()?.revision()!=expected{return Err(Error::Stale)}
  let plan=Self::prepare(&self.game,expected)?;self.next_op()?;self.pending=Some(plan);self.blocked=Some(Block::Store);
  let p=self.pending.as_ref().unwrap();let c=self.store.update(&self.expected,&p.bytes)?;
  if c.revision!=expected||c.changed!=(self.expected!=p.bytes){self.blocked=Some(Block::Readback);return Err(Error::Readback)}
  self.blocked=Some(Block::Readback);let x=self.store.load()?;self.finish(x,c.changed)
 }
 /// Exact actual authoritative CAS candidate vs exact old, no retry/write,
 /// no previous fallback; stale/unrelated primary leaves blocked.
 pub fn reconcile(&mut self,expected:u64,operation:u64)->R<Reconcile>{
  if self.blocked.is_none(){return Err(Error::Invariant)}
  if expected!=self.game.delta()?.revision()||operation!=self.operation{return Err(Error::Stale)}self.next_op()?;
  let x=self.store.load()?;
  if self.pending.as_ref().is_some_and(|p|p.bytes==x.bytes){
   let changed=self.expected!=x.bytes;drop(x);let x=self.store.resync_ready_exact(&self.pending.as_ref().unwrap().bytes)?;
   self.finish(x,changed)?;return Ok(Reconcile::CandidateCommitted)
  }
  if bounded(&x)&&x.info.identity==self.game.delta()?.identity()&&x.info.revision==self.expected_revision&&x.bytes==self.expected&&sha(&x.bytes)==self.expected_digest{
   drop(x);let _=self.store.resync_ready_exact(&self.expected)?;
   self.pending=None;self.blocked=None;return Ok(Reconcile::OldAuthoritative{dirty:self.game.clean().is_err()})
  }
  self.blocked=Some(Block::Readback);Err(Error::Readback)
 }
 pub fn can_close(&self)->R<()>{
  self.ready()?;self.game.clean()?;let x=self.store.load()?;
  exact(&x,self.game.delta()?.identity(),self.expected_revision,self.game.delta()?.entries().len(),&self.expected)?;if sha(&x.bytes)!=self.expected_digest{return Err(Error::Readback)}Ok(())
 }
 pub fn close(self)->Result<(),(Self,Error)>{match self.can_close(){Ok(())=>Ok(()),Err(e)=>Err((self,e))}}
 /// Explicit discard of volatile state only to release held lease. No
 /// deletion, write, retry, fallback or claim of successful save.
 pub fn abandon(self,confirmed:bool,expected:u64,operation:u64)->Result<(),(Self,Error)>{
  if !confirmed{return Err((self,Error::Confirm))}if self.info().live!=expected||self.operation!=operation{return Err((self,Error::Stale))}
  if self.game.phase()!=Phase::Ready{return Err((self,Error::Busy))}
  if self.blocked.is_none()&&self.game.clean().is_ok(){return Err((self,Error::Invariant))}Ok(())
 }
 #[cfg(test)]pub fn inject_store(&mut self,p:&'static str,exit:bool){self.store.inject(p,exit)}
 #[cfg(test)]pub fn fail_ack_test_only(&mut self,n:usize){self.game.fail_ack_test_only(n);}
 #[cfg(test)]pub fn force_owner_refusal_test_only(&mut self){self.game.force_owner_refusal_test_only();}
 #[cfg(all(test,service_fault))]pub fn corrupt_stage_test_only(&mut self,t:MoveToken)->R<()>{Ok(self.game.corrupt_stage_for_test(t)?)}
 #[cfg(test)]pub fn edit_cell_test_only(&mut self,c:[i32;3],value:u8)->R<bool>{self.ready()?;Ok(self.game.edit_cell_test_only(c,value)?)}
}
