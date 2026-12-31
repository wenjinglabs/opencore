// SPDX-License-Identifier: Apache-2.0
// Child of exact WindowSession module. Narrow optional edit state in same Game.
use crate::{delta::{self,Delta},generator};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum EditError{ReadOnly,Pending,Dirty,Stale,Material,Barrier,Invariant,Delta(delta::Error),Budget(BudgetError)}
impl From<delta::Error> for EditError{fn from(e:delta::Error)->Self{Self::Delta(e)}}
impl From<BudgetError> for EditError{fn from(e:BudgetError)->Self{Self::Budget(e)}}
type ER<T>=Result<T,EditError>;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct EditReceipt{pub key:delta::Key,pub before:u8,pub after:u8,pub delta_revision:u64,pub stamp:Entry}
struct EditState{delta:Delta,saved_revision:u64,last:Option<EditReceipt>,#[cfg(test)]refuse_owner:bool,#[cfg(test)]fail_ack_after:Option<usize>}
impl Policy{
 fn ids(&self)->[u16;8]{let mut ids=[self.air;8];ids[1..].copy_from_slice(&self.solid);ids}
}
impl OwnedWorld<'_>{
 fn edit_owned(&mut self,c:Cell,value:u8)->ER<bool>{
  if self.owner.pending_ticket().is_some(){return Err(EditError::Pending)}
  let ed=self.editor.as_mut().ok_or(EditError::ReadOnly)?;
  let [x,y,z]=self.frame.global_cell(c).ok_or(EditError::Barrier)?;
  let k=Key{x:x.div_euclid(16),y:y.div_euclid(16),z:z.div_euclid(16)};
  let i=(x.rem_euclid(16)+16*z.rem_euclid(16)+256*y.rem_euclid(16))as usize;
  let view=self.owner.view(k).ok_or(EditError::Barrier)?;let stamp=view.stamp;let raw=view.cells[i];let ids=self.policy.ids();
  let before=ids.iter().position(|&v|v==raw).ok_or(EditError::Barrier)? as u8;
  if value>7{return Err(EditError::Material)}
  // Actual controller ray/placement body checks already apply. This layer
  // also refuses invalid remove/place classification; no transparent barrier.
  if (value==0&&before==0)||(value!=0&&before!=0){return Ok(false)}
  let key=delta::Key{x:k.x,y:k.y,z:k.z,cell:i as u16};
  let bound=self.owner.bound_line(ORIGINAL[value as usize])?;
  if bound.raw!=ids[value as usize]{return Err(EditError::Invariant)}
  let plan=ed.delta.prepare_edit(ed.delta.revision(),key,before,value,&generator::base)?;
  if !plan.changed(){return Ok(false)}
  #[cfg(test)]let raw=if std::mem::take(&mut ed.refuse_owner){raw^1}else{raw};
  let next=self.owner.edit(stamp,i,raw,bound)?; // any failure drops exclusive plan
  let committed=plan.commit();debug_assert!(committed&&next!=stamp&&next.dirty);
  ed.last=Some(EditReceipt{key,before,after:value,delta_revision:ed.delta.revision(),stamp:next});Ok(true)
 }
}
impl<'r> WindowSession<'r>{
 pub(crate) fn new_editable(owner:BudgetedOwner<'r>,local:Vec3,delta:Delta)->TR<Self>{
  let saved_revision=delta.revision();Self::new_with_delta(owner,local,Some(EditState{delta,saved_revision,last:None,#[cfg(test)]refuse_owner:false,#[cfg(test)]fail_ack_after:None}))
 }
 pub(crate) fn overlay_delta(&self,k:Key,out:&mut[u16;crate::owner::HOT_CELLS])->ER<bool>{
  if let Some(ed)=&self.game.world.editor{generator::materialized(&ed.delta,k,&self.game.world.policy.ids(),out)?;Ok(true)}else{Ok(false)}
 }
 pub(crate) fn delta(&self)->ER<&Delta>{Ok(&self.game.world.editor.as_ref().ok_or(EditError::ReadOnly)?.delta)}
 pub(crate) fn saved_revision(&self)->ER<u64>{Ok(self.game.world.editor.as_ref().ok_or(EditError::ReadOnly)?.saved_revision)}
 pub(crate) fn select_edit(&mut self,id:u8)->ER<()>{
  if self.pending.is_some(){return Err(EditError::Pending)}
  self.delta()?;if !(1..=7).contains(&id){return Err(EditError::Material)}
  self.game.set_validated_selection(id);Ok(())
 }
 pub(crate) fn edit_ray(&mut self,expected:u64,action:u32)->ER<Option<EditReceipt>>{
  if self.pending.is_some(){return Err(EditError::Pending)}if ![1,2].contains(&action){return Err(EditError::Material)}
  if self.delta()?.revision()!=expected{return Err(EditError::Stale)}
  self.game.world.editor.as_mut().unwrap().last=None;
  let changed=self.game.apply_action(action)?; // no zero-dt yaw normalization
  let r=self.game.world.editor.as_mut().unwrap().last.take();debug_assert_eq!(r.is_some(),changed);Ok(r)
 }
 pub(crate) fn verify_resident(&self)->ER<()>{
  let d=self.delta()?;let ids=self.game.world.policy.ids();let mut material=[0u16;crate::owner::HOT_CELLS];
  for k in self.frame().keys(){generator::materialized(d,k,&ids,&mut material)?;let v=self.view(k).ok_or(EditError::Invariant)?;
   if v.cells!=&material{return Err(EditError::Invariant)}
  }Ok(())
 }
 pub(crate) fn clean(&self)->ER<()>{
  if self.pending.is_some(){return Err(EditError::Pending)}
  if self.saved_revision()?!=self.delta()?.revision()||self.frame().keys().any(|k|self.entry(k).is_none_or(|s|s.dirty)){return Err(EditError::Dirty)}Ok(())
 }
 /// Called only by sealed whole-SWD2 exact authoritative readback path
 /// after identity/delta/owner proof. Per-entry exact canonical MCC1 ack.
 /// If any section ack fails, global saved_revision remains old; caller
 /// blocks edit/shift/close until explicit reconciliation, even if some
 /// already durable section metadata flags were cleared.
 pub(crate) fn ack_exact_delta(&mut self,revision:u64)->ER<()>{
  if self.pending.is_some(){return Err(EditError::Pending)}
  if self.delta()?.revision()!=revision{return Err(EditError::Stale)}
  self.verify_resident()?;
  let w=&mut self.game.world;let frame=w.owner.frame();
  #[cfg(test)]let fail=w.editor.as_mut().unwrap().fail_ack_after.take();
  #[cfg(test)]let mut acked=0usize;
  for k in frame.keys(){let s=w.owner.entry(k).ok_or(EditError::Invariant)?;if s.dirty{
   let snapshot=w.owner.snapshot(s)?;w.owner.acknowledge_saved(s,&snapshot)?;
   #[cfg(test)]{acked+=1;if fail==Some(acked){return Err(EditError::Invariant)}}
  }}
  w.editor.as_mut().unwrap().saved_revision=revision;Ok(())
 }
 #[cfg(test)]pub(crate) fn fail_ack_test_only(&mut self,n:usize){self.game.world.editor.as_mut().unwrap().fail_ack_after=Some(n);}
 #[cfg(test)]pub(crate) fn force_owner_refusal_test_only(&mut self){self.game.world.editor.as_mut().unwrap().refuse_owner=true;}
 #[cfg(test)]pub(crate) fn edit_cell_test_only(&mut self,c:Cell,value:u8)->ER<bool>{self.game.world.edit_owned(c,value)}
}
