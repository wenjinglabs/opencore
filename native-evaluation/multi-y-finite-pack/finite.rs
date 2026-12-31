// SPDX-License-Identifier: Apache-2.0
//! Finite original pack authority around the exact editable SWD2 Game.
//! No mutable world or inventory escape, disk writes, save acknowledgement,
//! Minecraft import, Java/mod execution, JNI or Android production changes.
use crate::{pair::{self,Policy,SnapshotMemory},manifest::{Pack,BoundItem},crafting::{self,Inventory,CraftResult},
  owner::{Registry,BudgetLimits},original::{OriginalSession,Center,Shift,MoveToken,Phase,SessionError,EditSceneError},
  adapter::EditReceipt,delta::{self,Delta,Limits},generator};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{Stale,Pending,Dirty,Generation,Pair(pair::Error),Inventory(crafting::Error),Delta(delta::Error),Scene(SessionError),Edit(EditSceneError)}
type R<T>=Result<T,Error>;
impl From<pair::Error> for Error{fn from(e:pair::Error)->Self{Self::Pair(e)}}
impl From<crafting::Error> for Error{fn from(e:crafting::Error)->Self{Self::Inventory(e)}}
impl From<delta::Error> for Error{fn from(e:delta::Error)->Self{Self::Delta(e)}}
impl From<SessionError> for Error{fn from(e:SessionError)->Self{Self::Scene(e)}}
impl From<EditSceneError> for Error{fn from(e:EditSceneError)->Self{Self::Edit(e)}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Horizon{
 pub owner:u64,pub owner_epoch:u64,pub scene_revision:u64,pub delta_revision:u64,pub generation:u64,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Info{pub horizon:Horizon,pub opened_generation:u64,pub dirty:bool,pub inventory_revision:u64,pub phase:Phase}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Placement{pub generation:u64,pub remaining:u16,pub edit:EditReceipt}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Removal{pub generation:u64,pub edit:EditReceipt}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Craft{pub generation:u64,pub result:CraftResult}
pub struct Session<'r>{pack:&'r Pack,policy:Policy,game:OriginalSession<'r>,inventory:Inventory,generation:u64,opened_generation:u64}
impl<'r> Session<'r>{
 /// Explicit first original world and pack stock, not SWD1/SWD2/NMIN
 /// migration. This is a single initial owner, not a durable file creation.
 pub fn new(p:&'r Pack,reg:&'r Registry,seed:i32,world:[u8;16],center:Center,feet:[f32;3],budget:BudgetLimits,limits:Limits,inventory:Inventory)->R<Self>{
  generator::check_limits(limits)?;let policy=Policy::new(p,reg)?;
  if inventory.fingerprint()!=p.fingerprint(){return Err(Error::Pair(pair::Error::PackMismatch))}
  let delta=Delta::new(generator::identity(reg,seed,world)?,limits)?;
  Self::assemble(p,reg,policy,center,feet,budget,delta,inventory,1)
 }
 /// Explicit checked complete NWP2 reopen. No old-format coercion, no
 /// durable provenance claim. Pose is deliberately caller-selected.
 pub fn load(p:&'r Pack,reg:&'r Registry,seed:i32,world:[u8;16],center:Center,feet:[f32;3],budget:BudgetLimits,limits:Limits,b:&[u8])->R<Self>{
  let policy=Policy::new(p,reg)?;
  let decoded=pair::decode(p,&policy,generator::identity(reg,seed,world)?,limits,b)?;
  Self::assemble(p,reg,policy,center,feet,budget,decoded.delta,decoded.inventory,decoded.info.generation)
 }
 fn assemble(p:&'r Pack,reg:&'r Registry,policy:Policy,center:Center,feet:[f32;3],budget:BudgetLimits,delta:Delta,inventory:Inventory,generation:u64)->R<Self>{
  let mut game=OriginalSession::new_editable(reg,center,feet,budget,delta)?;
  // One original approved material, deliberately selected once during
  // construction. Failed item/stock/ray checks cannot alter selection.
  game.select_edit(pair::MATERIAL)?;
  Ok(Self{pack:p,policy,game,inventory,generation,opened_generation:generation})
 }
 pub fn game(&self)->&OriginalSession<'r>{&self.game}
 pub fn inventory(&self)->&Inventory{&self.inventory}
 pub fn horizon(&self)->Horizon{Horizon{owner:self.game.owner_id(),owner_epoch:self.game.epoch(),scene_revision:self.game.revision(),delta_revision:self.game.delta().expect("editable").revision(),generation:self.generation}}
 pub fn info(&self)->Info{Info{horizon:self.horizon(),opened_generation:self.opened_generation,dirty:self.generation!=self.opened_generation,inventory_revision:self.inventory.revision(),phase:self.game.phase()}}
 fn exact(&self,h:Horizon)->R<()>{if h!=self.horizon(){Err(Error::Stale)}else{Ok(())}}
 fn ready(&self,h:Horizon)->R<()>{self.exact(h)?;if self.game.phase()!=Phase::Ready{Err(Error::Pending)}else{Ok(())}}
 fn next(&self,h:Horizon)->R<u64>{self.ready(h)?;self.generation.checked_add(1).ok_or(Error::Generation)}
 /// Atomic stock plan before actual exact shared Game ray action. On a
 /// successful stamped owner+delta edit, only infallible local stock move
 /// and paired generation assignment remain. On miss, body overlap,
 /// barrier, invalid target/budget/stale owner etc, scratch is dropped.
 pub fn place_ray(&mut self,h:Horizon,item:BoundItem)->R<Option<Placement>>{
  let next=self.next(h)?;let bound=self.policy.bind(self.pack,item)?;
  let mut plan=self.inventory.clone();plan.remove(self.pack,bound,1)?;
  let remaining=plan.total(self.pack,bound)?;
  let Some(edit)=self.game.edit_ray(h.delta_revision,2)?else{return Ok(None)};
  self.inventory=plan;self.generation=next;
  debug_assert_eq!((edit.before,edit.after),(0,pair::MATERIAL));
  Ok(Some(Placement{generation:next,remaining,edit}))
 }
 /// Deliberate destructive removal with no drop, refund or implicit stock.
 pub fn remove_ray_no_drop(&mut self,h:Horizon)->R<Option<Removal>>{
  let next=self.next(h)?;
  let Some(edit)=self.game.edit_ray(h.delta_revision,1)?else{return Ok(None)};
  self.generation=next;
  debug_assert_eq!(edit.after,0);Ok(Some(Removal{generation:next,edit}))
 }
 /// Actual approved pack's declarative recipe and Inventory transaction;
 /// no arbitrary callbacks or handcrafted output injection.
 pub fn craft_named(&mut self,h:Horizon,name:&str)->R<Craft>{
  let next=self.next(h)?;let mut plan=self.inventory.clone();
  let result=plan.craft_named(self.pack,name)?;
  self.inventory=plan;self.generation=next;Ok(Craft{generation:next,result})
 }
 // Local control remains the same Game. It changes scene horizon/pose, not
 // pair generation. No implicit action or disk write.
 pub fn step(&mut self,h:Horizon,dt:f32,s:f32,f:f32)->R<()>{self.ready(h)?;Ok(self.game.step(dt,s,f)?)}
 pub fn look(&mut self,h:Horizon,yaw:f32,pitch:f32)->R<()>{self.ready(h)?;Ok(self.game.look(yaw,pitch)?)}
 pub fn jump(&mut self,h:Horizon,dt:f32,s:f32,f:f32)->R<()>{self.ready(h)?;Ok(self.game.jump(dt,s,f)?)}
 pub fn teleport_current(&mut self,h:Horizon,feet:[f32;3])->R<()>{self.ready(h)?;Ok(self.game.teleport_current(feet)?)}
 fn clean(&self,h:Horizon)->R<()>{self.ready(h)?;if self.generation!=self.opened_generation{return Err(Error::Dirty)}self.game.clean()?;Ok(())}
 // The source-only snapshot is not a persistence receipt: no dirty
 // clear and no post-edit window shift. Explicit fresh NWP2 reopen may
 // start a different clean window from checked complete pair bytes.
 pub fn begin_shift(&mut self,h:Horizon,d:Shift)->R<MoveToken>{self.clean(h)?;Ok(self.game.begin_shift(d)?)}
 pub fn begin_teleport(&mut self,h:Horizon,c:Center,feet:[f32;3])->R<MoveToken>{self.clean(h)?;Ok(self.game.begin_teleport(c,feet)?)}
 pub fn stage_next(&mut self,h:Horizon,t:MoveToken)->R<bool>{self.exact(h)?;Ok(self.game.stage_next(t)?)}
 pub fn commit(&mut self,h:Horizon,t:MoveToken)->R<()>{self.exact(h)?;Ok(self.game.commit(t)?)}
 pub fn cancel(&mut self,h:Horizon,t:MoveToken)->R<()>{self.exact(h)?;Ok(self.game.cancel(t)?)}
 pub fn snapshot(&self,h:Horizon)->R<(Vec<u8>,SnapshotMemory)>{
  self.ready(h)?;self.game.verify_edit_resident()?;
  Ok(pair::encode(self.pack,&self.policy,self.generation,self.game.delta()?,&self.inventory)?)
 }
 #[cfg(test)]pub(crate) fn force_owner_refusal_test_only(&mut self){self.game.force_owner_refusal_test_only();}
}
