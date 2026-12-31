// SPDX-License-Identifier: Apache-2.0
// Isolated generated service façade extension; no production source changes.
use crate::presenter::{CopyContext,CopyError,CopyTarget,CopyTargetToken,CopyReceipt,CopyStatus,FrontCopyToken};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum PresentError{Service(ServiceError),Copy(CopyError)}
impl From<ServiceError>for PresentError{fn from(e:ServiceError)->Self{Self::Service(e)}}
impl From<CopyError>for PresentError{fn from(e:CopyError)->Self{Self::Copy(e)}}
impl<'r>SceneService<'r>{
 /// Explicit binding happens at service creation, never on an old service
 /// after EGL loss/recreation. Legacy service::new remains no-copy.
 pub fn new_presentable(r:&'r Registry,seed:u32,center:Center,feet:[f32;3],payload:BudgetLimits,surface:Surface,render:RenderBudget,ctx:&CopyContext)->Result<Self,PresentError>{
  if !ctx.current(){return Err(CopyError::Context.into())}let mut s=Self::new(r,seed,center,feet,payload,surface,render)?;s.presenter.bind_copy_context(ctx)?;Ok(s)
 }
 pub fn new_copy_target(&mut self,ctx:&CopyContext,surface:Surface,budget:usize)->Result<CopyTarget,CopyError>{if self.session.is_none(){return Err(CopyError::Closed)}self.presenter.new_copy_target(ctx,surface,budget)}
 pub fn front_copy_token(&self,ctx:&CopyContext)->Result<FrontCopyToken,CopyError>{let s=self.session.as_ref().ok_or(CopyError::Closed)?;self.presenter.front_copy_token(ctx,s)}
 pub fn copy_front(&mut self,ctx:&CopyContext,front:FrontCopyToken,target:&mut CopyTarget,token:CopyTargetToken)->Result<CopyReceipt,CopyError>{let s=self.session.as_ref().ok_or(CopyError::Closed)?;self.presenter.copy_front(ctx,s,front,target,token)}
 pub fn copy_status(&self,ctx:&CopyContext,target:&CopyTarget,token:CopyTargetToken)->Option<CopyStatus>{self.session.as_ref().and_then(|s|self.presenter.copy_status(ctx,s,target,token))}
 #[cfg(service_fault)]pub(crate) fn inject_copy_error_next(&mut self){self.presenter.inject_copy_error()}
}
