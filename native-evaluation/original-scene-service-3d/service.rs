// SPDX-License-Identifier: Apache-2.0
//! Typed isolated scene service façade. No mutable owner/render target
//! escape; explicit transaction and renderer lifecycle.
use crate::{original::{OriginalSession,Center,Shift,MoveToken,Phase,Counters,SessionError},
    presenter::{Presenter,Surface,RenderBudget,Receipt,FrontStatus,RenderError,RenderCounters,Memory},
    owner::{Registry,BudgetLimits}};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum ServiceError{Closed,Pending,Session(SessionError),Render(RenderError)}
impl From<SessionError>for ServiceError{fn from(e:SessionError)->Self{Self::Session(e)}}
impl From<RenderError>for ServiceError{fn from(e:RenderError)->Self{Self::Render(e)}}
type R<T>=Result<T,ServiceError>;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Lifecycle{Ready,Pending{staged:usize,total:usize},Closed}
pub struct SceneService<'r>{session:Option<OriginalSession<'r>>,presenter:Presenter,last_cpu:Counters}
impl<'r>SceneService<'r>{
 pub fn new(r:&'r Registry,seed:u32,center:Center,feet:[f32;3],payload:BudgetLimits,surface:Surface,render:RenderBudget)->R<Self>{
  let session=OriginalSession::new(r,seed,center,feet,payload)?;
  let presenter=Presenter::new(r,surface,render)?;
  Ok(Self{session:Some(session),presenter,last_cpu:Counters::default()})
 }
 pub fn lifecycle(&self)->Lifecycle{match self.session.as_ref().map(OriginalSession::phase){
  None=>Lifecycle::Closed,Some(Phase::Ready)=>Lifecycle::Ready,Some(Phase::Pending{staged,total})=>Lifecycle::Pending{staged,total},
 }}
 pub fn session(&self)->R<&OriginalSession<'r>>{self.session.as_ref().ok_or(ServiceError::Closed)}
 fn session_mut(&mut self)->R<&mut OriginalSession<'r>>{self.session.as_mut().ok_or(ServiceError::Closed)}
 pub fn step(&mut self,dt:f32,s:f32,f:f32)->R<()>{Ok(self.session_mut()?.step(dt,s,f)?)}
 pub fn look(&mut self,x:f32,y:f32)->R<()>{Ok(self.session_mut()?.look(x,y)?)}
 pub fn jump(&mut self,dt:f32,s:f32,f:f32)->R<()>{Ok(self.session_mut()?.jump(dt,s,f)?)}
 pub fn begin_shift(&mut self,d:Shift)->R<MoveToken>{Ok(self.session_mut()?.begin_shift(d)?)}
 pub fn begin_teleport(&mut self,c:Center,feet:[f32;3])->R<MoveToken>{Ok(self.session_mut()?.begin_teleport(c,feet)?)}
 pub fn stage_next(&mut self,t:MoveToken)->R<bool>{Ok(self.session_mut()?.stage_next(t)?)}
 pub fn commit(&mut self,t:MoveToken)->R<()>{Ok(self.session_mut()?.commit(t)?)}
 pub fn cancel(&mut self,t:MoveToken)->R<()>{Ok(self.session_mut()?.cancel(t)?)}
 pub fn teleport_current(&mut self,p:[f32;3])->R<()>{Ok(self.session_mut()?.teleport_current(p)?)}
 pub fn draw(&mut self)->R<Receipt>{
  let s=self.session.as_ref().ok_or(ServiceError::Closed)?;Ok(self.presenter.draw(s)?)
 }
 pub fn front(&self)->Option<FrontStatus>{self.session.as_ref().and_then(|s|self.presenter.front_status(s))}
 pub fn counters(&self)->(Counters,RenderCounters){(self.session.as_ref().map_or(self.last_cpu,OriginalSession::counters),self.presenter.counters())}
 pub fn memory(&self)->Memory{self.presenter.memory()}
 pub fn renderer_faulted(&self)->bool{self.presenter.faulted()}
 pub fn reset_renderer(&mut self)->R<()>{
  if self.session.is_none(){return Err(ServiceError::Closed)}
  Ok(self.presenter.reset_renderer()?)
 }
 pub fn close(&mut self)->R<()>{
  if self.session.is_none(){return Ok(())}
  if self.lifecycle()!=Lifecycle::Ready{return Err(ServiceError::Pending)}
  self.presenter.close()?;
  self.last_cpu=self.session.as_ref().expect("live").counters();self.session=None;Ok(())
 }
 #[cfg(service_fault)]pub(crate) fn corrupt_stage_for_test(&mut self,t:MoveToken)->R<()>{Ok(self.session_mut()?.corrupt_stage_for_test(t)?)}
 #[cfg(service_fault)]pub(crate) fn inject_gl_error_next(&mut self){self.presenter.inject_gl_error_next()}
 #[cfg(service_fault)]pub(crate) fn inject_gl_error_during_draw(&mut self){self.presenter.inject_gl_error_during_draw()}
 #[cfg(service_fault)]pub(crate) fn front_handles(&self)->Option<(u32,u32,u32)>{self.presenter.front_handles()}
}
