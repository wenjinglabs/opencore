// SPDX-License-Identifier: Apache-2.0
// Exact original scene with private editable construction, same renderer type.
use crate::{delta::Delta,adapter::{EditError,EditReceipt},generator};
impl<'r> OriginalSession<'r>{
 pub(crate) fn new_editable(registry:&'r Registry,center:Center,feet:[f32;3],limits:BudgetLimits,delta:Delta)->Result<Self,EditSceneError>{
  let terrain=Terrain::new(registry,delta.identity().seed as u32)?;
  if generator::identity(registry,delta.identity().seed,delta.identity().world)?!=delta.identity(){return Err(EditSceneError::Delta(crate::delta::Error::Identity))}
  let frame=center.frame()?;let mut fail=None;
  // Existing budgeted bootstrap still reserves only one MCC1/raw section
  // at a time. Materializer failure cannot publish a fallback owner.
  let owner=BudgetedOwner::new_original(registry,frame,limits,|key,cells|{
   if let Err(e)=generator::materialized(&delta,key,&terrain.ids,cells){fail=Some(e);terrain.cells(key,cells)}
  });
  if let Some(e)=fail{return Err(e.into())}
  let owner=owner.map_err(|e|EditSceneError::Scene(SessionError::Transition(TransitionError::Budget(e))))?;
  let session=WindowSession::new_editable(owner,feet,delta).map_err(SessionError::from)?;
  session.verify_resident()?;
  Ok(Self{session,registry,terrain,center,pending:None,revision:1,counters:Counters::default()})
 }
 pub(crate) fn delta(&self)->Result<&Delta,EditSceneError>{Ok(self.session.delta()?)}
 pub(crate) fn saved_revision(&self)->Result<u64,EditSceneError>{Ok(self.session.saved_revision()?)}
 pub(crate) fn edit_ray(&mut self,expected:u64,action:u32)->Result<Option<EditReceipt>,EditSceneError>{
  let next=self.fresh_revision()?;let r=self.session.edit_ray(expected,action)?;
  if r.is_some(){self.revision=next}Ok(r)
 }
 pub(crate) fn select_edit(&mut self,id:u8)->Result<(),EditSceneError>{Ok(self.session.select_edit(id)?)}
 pub(crate) fn clean(&self)->Result<(),EditSceneError>{Ok(self.session.clean()?)}
 pub(crate) fn verify_edit_resident(&self)->Result<(),EditSceneError>{Ok(self.session.verify_resident()?)}
 pub(crate) fn acknowledge_edit_readback(&mut self,revision:u64)->Result<(),EditSceneError>{Ok(self.session.ack_exact_delta(revision)?)}
 #[cfg(test)]pub(crate) fn fail_ack_test_only(&mut self,n:usize){self.session.fail_ack_test_only(n);}
 #[cfg(test)]pub(crate) fn force_owner_refusal_test_only(&mut self){self.session.force_owner_refusal_test_only();}
 #[cfg(test)]pub(crate) fn edit_cell_test_only(&mut self,c:[i32;3],value:u8)->Result<bool,EditSceneError>{
  let next=self.fresh_revision()?;let r=self.session.edit_cell_test_only(c,value)?;if r{self.revision=next}Ok(r)
 }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum EditSceneError{Scene(SessionError),Delta(crate::delta::Error),Edit(EditError)}
impl From<SessionError> for EditSceneError{fn from(e:SessionError)->Self{Self::Scene(e)}}
impl From<crate::delta::Error> for EditSceneError{fn from(e:crate::delta::Error)->Self{Self::Delta(e)}}
impl From<EditError> for EditSceneError{fn from(e:EditError)->Self{Self::Edit(e)}}
