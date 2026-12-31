// SPDX-License-Identifier: Apache-2.0
//! Narrow adapter from exact NWP2 Durable to frozen D224 owner/renderer
//! route semantics. "live"/"saved" are PAIR generations, not SWD2 rev.
use crate::{pair_durable::{self,Durable as PairDurable,Error,Block,DiscardToken,Reconcile},
 owner::{Registry,BudgetLimits},original::{OriginalSession,Center,Shift,MoveToken},adapter::EditReceipt,
 delta::Limits,manifest::{self,Pack},crafting::{self,Inventory,Stack}};
use std::{fs::File,sync::OnceLock};
type R<T>=Result<T,Error>;
pub(crate) const RECIPE:&str="native_demo:make_amber_tile";
const AMBER:&str="native_demo:amber_tile";const SLATE:&str="native_demo:slate_chunk";
const SLOT_COUNT:usize=8;
static PACK:OnceLock<Result<Pack,manifest::Error>>=OnceLock::new();
pub(crate) fn pack()->R<&'static Pack>{
 PACK.get_or_init(||manifest::assemble(&[include_str!("native-mod-manifest/samples/native-demo.nmod")]))
 .as_ref().map_err(|_|Error::Invariant)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub(crate) struct Stock{pub amber:u16,pub slate:u16,pub revision:u64,pub slots:usize}
#[derive(Clone,Copy)]pub(crate) struct Info{
 pub lease:u64,pub scene_revision:u64,pub live:u64,pub saved:u64,pub delta_revision:u64,pub saved_delta:u64,pub operation:u64,pub entries:usize,
 pub prior_revision:u64,pub prior_digest:[u8;32],pub blocked:Option<Block>,pub candidate:Option<(u64,[u8;32])>,
}
#[derive(Clone,Copy)]pub(crate) struct SaveReceipt{
 pub changed:bool,pub bytes:usize,pub named_external_ack_capacity:usize,pub delta_backing:usize,pub owner_budget_peak:usize,
}
pub(crate) enum Action{Ray(EditReceipt),Craft{output:u8,consumed:u16},Miss}
pub(crate) struct Durable<'r>{inner:PairDurable<'r>,pack:&'r Pack}
impl<'r> Durable<'r>{
 pub(crate) fn create(parent:File,reg:&'r Registry,c:Center,feet:[f32;3],budget:BudgetLimits,l:Limits,seed:i32,w:[u8;16])->R<Self>{
  let p=pack()?;let slate=p.item_by_name(SLATE).ok_or(Error::Invariant)?;
  let mut initial=[None;SLOT_COUNT];initial[0]=Some(Stack{item:slate,count:8});
  let inv=Inventory::from_slots(p,&initial).map_err(|e|Error::Finite(crate::finite::Error::Inventory(e)))?;
  let inner=PairDurable::create(parent,p,reg,seed,w,c,feet,budget,l,inv)?;
  Ok(Self{inner,pack:p})
 }
 pub(crate) fn open(parent:File,reg:&'r Registry,c:Center,feet:[f32;3],budget:BudgetLimits,l:Limits,seed:i32,w:[u8;16])->R<Self>{
  let p=pack()?;let inner=PairDurable::open(parent,p,reg,seed,w,c,feet,budget,l)?;
  let this=Self{inner,pack:p};this.validate_fixed_demo()?;Ok(this)
 }
 /// Exact initial sample grants 8 slate only. Actual sole recipe costs2
 /// slate/1 amber, place consumes one, remove never grants. Every non-base
 /// amber still in the sparse overlay cost at least one crafted amber.
 /// Restoring naturally generated amber or removing an amber can only
 /// reduce this upper-bound sum. This is a compatibility guard, not
 /// authentication/history proof; generic NWP2 remains unchanged.
 fn validate_fixed_demo(&self)->R<()>{
  let s=self.stock()?;if s.slots!=SLOT_COUNT{return Err(Error::Readback)}
  let d=self.inner.game().delta().map_err(|_|Error::Readback)?;
  let mut extra=0u32;
  for e in d.entries(){
   if e.value!=0&&e.value!=7{return Err(Error::Readback)}
   if e.value==7&&e.base!=7{extra+=1;}
  }
  if u32::from(s.slate)+2*u32::from(s.amber)+2*extra>8{return Err(Error::Readback)}Ok(())
 }
 pub(crate) fn game(&self)->&OriginalSession<'r>{self.inner.game()}
 pub(crate) fn info(&self)->Info{let v=self.inner.info();let h=v.finite.horizon;Info{lease:h.owner,scene_revision:h.scene_revision,
   live:h.generation,saved:v.saved_generation,delta_revision:h.delta_revision,saved_delta:v.saved_delta,operation:v.operation,entries:self.inner.game().delta().expect("editable").entries().len(),
   prior_revision:v.saved_generation,prior_digest:v.prior_digest,blocked:v.blocked,candidate:v.candidate}}
 pub(crate) fn stock(&self)->R<Stock>{
  let a=self.pack.item_by_name(AMBER).ok_or(Error::Invariant)?;let s=self.pack.item_by_name(SLATE).ok_or(Error::Invariant)?;
  let i=self.inner.inventory();let get=|item|i.total(self.pack,item).map_err(|e|Error::Finite(crate::finite::Error::Inventory(e)));
  Ok(Stock{amber:get(a)?,slate:get(s)?,revision:i.revision(),slots:i.len()})
 }
 fn scene(&self,s:u64)->R<crate::finite::Horizon>{let h=self.inner.horizon();if h.scene_revision!=s{Err(Error::Stale)}else{Ok(h)}}
 fn live(&self,d:u64)->R<crate::finite::Horizon>{let h=self.inner.horizon();if h.generation!=d{Err(Error::Stale)}else{Ok(h)}}
 pub(crate) fn step(&mut self,dt:f32,x:f32,z:f32)->R<()>{self.inner.step(self.inner.horizon(),dt,x,z)}
 pub(crate) fn jump(&mut self,dt:f32,x:f32,z:f32)->R<()>{self.inner.jump(self.inner.horizon(),dt,x,z)}
 pub(crate) fn look(&mut self,y:f32,p:f32)->R<()>{self.inner.look(self.inner.horizon(),y,p)}
 pub(crate) fn begin_shift(&mut self,r:u64,d:Shift)->R<MoveToken>{self.inner.begin_shift(self.scene(r)?,d)}
 pub(crate) fn begin_teleport(&mut self,r:u64,c:Center,f:[f32;3])->R<MoveToken>{self.inner.begin_teleport(self.scene(r)?,c,f)}
 pub(crate) fn stage_next(&mut self,t:MoveToken)->R<bool>{self.inner.stage_next(self.inner.horizon(),t)}
 pub(crate) fn commit(&mut self,t:MoveToken)->R<()>{self.inner.commit(self.inner.horizon(),t)}
 pub(crate) fn cancel(&mut self,t:MoveToken)->R<()>{self.inner.cancel(self.inner.horizon(),t)}
 pub(crate) fn teleport_current(&mut self,r:u64,f:[f32;3])->R<()>{self.inner.teleport_current(self.scene(r)?,f)}
 pub(crate) fn apply(&mut self,r:u64,d:u64,action:u32)->R<Action>{
  let h=self.scene(r)?;if self.live(d)?!=h{return Err(Error::Stale)}
  match action{
   1=>Ok(self.inner.remove_ray_no_drop(h)?.map_or(Action::Miss,|x|Action::Ray(x.edit))),
   2=>{let item=self.pack.item_by_name(AMBER).ok_or(Error::Invariant)?;Ok(self.inner.place_ray(h,item)?.map_or(Action::Miss,|x|Action::Ray(x.edit)))},
   3=>{let c=self.inner.craft_named(h,RECIPE)?;
     // Actual immutable pack recipe result; bridge independently checks
     // all stock/generation deltas and returns exact receipt. No grants.
     Ok(Action::Craft{output:c.result.count,consumed:c.result.consumed})},
   _=>Err(Error::Invariant),
  }
 }
 pub(crate) fn save(&mut self,d:u64,prior:[u8;32])->R<SaveReceipt>{
  let h=self.live(d)?;let s=self.inner.save(h,self.inner.info().operation,prior)?;
  Ok(SaveReceipt{changed:s.changed,bytes:s.bytes,named_external_ack_capacity:s.named_proof_peak,delta_backing:s.fresh_proof.delta_backing,owner_budget_peak:self.inner.game().budget().peak_bytes})
 }
 pub(crate) fn reconcile(&mut self,d:u64,op:u64)->R<Reconcile>{self.inner.reconcile(self.live(d)?,op)}
 pub(crate) fn can_close(&self)->R<()>{self.inner.can_close(self.inner.horizon(),self.inner.info().operation)}
 pub(crate) fn close(self)->Result<(),(Self,Error)>{
  let h=self.inner.horizon();let op=self.inner.info().operation;let p=self.pack;
  match self.inner.close(h,op){Ok(())=>Ok(()),Err((inner,e))=>Err((Self{inner,pack:p},e))}
 }
 pub(crate) fn prepare_discard(&mut self,d:u64,op:u64)->R<DiscardToken>{self.inner.prepare_discard(self.live(d)?,op)}
 pub(crate) fn confirm_discard(self,t:DiscardToken,yes:bool)->Result<(),(Self,Error)>{
  let p=self.pack;match self.inner.confirm_discard(t,yes){Ok(())=>Ok(()),Err((inner,e))=>Err((Self{inner,pack:p},e))}
 }
 #[cfg(scene_edit_jni_test)]pub(crate) fn inject_store(&mut self,p:&'static str,exit:bool){self.inner.inject_store(p,exit)}
}
