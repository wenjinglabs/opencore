// SPDX-License-Identifier: Apache-2.0
// Narrow generated SceneService façade, no production API or raw surface names.
use crate::presenter::{DefaultSurface,DrawSurfaceToken,SwapReceipt,SwapError,SwapStatus};
impl<'r>SceneService<'r>{
 pub fn acquire_default_surface(&mut self,ctx:&CopyContext,expected:Surface)->Result<DefaultSurface,SwapError>{if self.session.is_none(){return Err(CopyError::Closed.into())}self.presenter.acquire_default_surface(ctx,expected)}
 pub fn present_default(&mut self,ctx:&CopyContext,front:FrontCopyToken,target:&mut DefaultSurface,token:DrawSurfaceToken)->Result<SwapReceipt,SwapError>{let s=self.session.as_ref().ok_or(CopyError::Closed)?;self.presenter.present_default(ctx,s,front,target,token)}
 pub fn default_status(&self,ctx:&CopyContext,target:&DefaultSurface,token:DrawSurfaceToken)->Option<SwapStatus>{self.session.as_ref().and_then(|s|self.presenter.default_status(ctx,s,target,token))}
}
