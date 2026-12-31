// SPDX-License-Identifier: Apache-2.0
// Appended only to generated approved DefaultSurface Presenter module.
// Prior accepted call cannot authorize an edit on a foreign/resized
// actual EGL surface. Read EGL error immediately around actual getters,
// and return exact receipt without a second observational getter chain.
impl DefaultSurface{
 pub(crate) fn validated_edit_receipt(&self,ctx:&CopyContext,t:DrawSurfaceToken)->Result<SwapReceipt,SwapError>{
  if self.retired{return Err(SwapError::Retired)}if self.faulted{return Err(SwapError::Fault)}
  if t!=self.token||ctx.id()!=self.token.context{return Err(SwapError::Surface)}
  egl_ok()?;
  let display=unsafe{eglGetCurrentDisplay()};egl_ok()?;
  let context=unsafe{eglGetCurrentContext()};egl_ok()?;
  let draw=unsafe{eglGetCurrentSurface(EGL_DRAW)};egl_ok()?;
  let read=unsafe{eglGetCurrentSurface(EGL_READ)};egl_ok()?;
  let a=Actual{display,context,draw,read};
  if a!=self.actual||display.is_null()||context.is_null()||draw.is_null()||read.is_null(){return Err(SwapError::Surface)}
  let cfg=inspect_egl(a,self.token.surface)?;
  if cfg!=self.config{return Err(SwapError::Config)}
  self.last.ok_or(SwapError::Copy(CopyError::NoFront))
 }
}
