// SPDX-License-Identifier: Apache-2.0
// Included in generated private Presenter module only. Safe bounded export
// from a complete exact current front to an explicitly created caller-owned
// same-context offscreen target. No raw handles accepted or normal exposed.
use std::sync::atomic::{AtomicU64,Ordering};
const READ_FB:u32=0x8ca8;const DRAW_FB:u32=0x8ca9;const READ_BINDING:u32=0x8caa;const DRAW_BINDING:u32=0x8ca6;
const COLOR:u32=0x8ce0;const DEPTH:u32=0x8d00;const TXT_BINDING:u32=0x8069;const SCISSOR:u32=0x0c11;const DITHER:u32=0x0bd0;
const COLOR_BIT:u32=0x4000;const DEPTH_BIT:u32=0x0100;const NEAREST:u32=0x2600;
unsafe extern "C"{
 fn glGetIntegerv(p:u32,out:*mut i32);fn glIsEnabled(p:u32)->u8;fn glEnable(p:u32);
 fn glIsFramebuffer(f:u32)->u8;fn glIsTexture(t:u32)->u8;
 fn glGetFramebufferAttachmentParameteriv(target:u32,attachment:u32,pname:u32,params:*mut i32);
 fn glReadBuffer(src:u32);fn glDrawBuffers(n:i32,bufs:*const u32);
 fn glBlitFramebuffer(sx0:i32,sy0:i32,sx1:i32,sy1:i32,dx0:i32,dy0:i32,dx1:i32,dy1:i32,mask:u32,filter:u32);
}
static NEXT_TARGET:AtomicU64=AtomicU64::new(1);
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum CopyError{Context,Closed,Fault,NoFront,Stale,Target,Size,Budget,SourceAttachment,TargetAttachment,Gl,Overflow}
type CopyR<T>=Result<T,CopyError>;
/// Caller-owned EGL lifetime identifier, created exactly once per known new
/// EGL context. Rotate after actual loss/destroy/recreation. Like all GLES
/// APIs, numeric handles alone cannot prove an externally recreated context.
/// !Send inherited from the underlying token.
pub struct CopyContext{token:ContextToken}
impl CopyContext{
 pub fn new()->CopyR<Self>{Ok(Self{token:ContextToken::new().map_err(|_|CopyError::Context)?})}
 fn id(&self)->u64{self.token.transfer_id()}
 pub(crate) fn current(&self)->bool{self.token.transfer_current()}
}
/// Opaque authority tied to latest complete receipt, exact presenter and
/// caller context lifetime. A historical Receipt alone cannot authorize copy.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct FrontCopyToken{presenter:u64,context:u64,surface:Surface,receipt:Receipt}
impl FrontCopyToken{pub fn receipt(self)->Receipt{self.receipt}}
/// Caller must accompany the private target object with its exact lifecycle
/// token; stale token from retired/replaced/resized target cannot authorize.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct CopyTargetToken{presenter:u64,context:u64,id:u64,surface:Surface}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct CopyReceipt{pub source:Receipt,pub target_id:u64,pub target_copy_sequence:u64,pub surface:Surface,pub attachment_logical_bytes:usize,pub copy_logical_read_write_bytes:usize}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct CopyStatus{pub receipt:CopyReceipt,pub current:bool}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct CopyMemory{pub attachment_logical_bytes:usize,pub copy_logical_read_write_bytes:usize}
/// Explicit caller-owned single FBO and its private immutable RGBA8/D24
/// textures; not arbitrary framebuffer names. No automatic resize or Drop
/// GL operations. Caller retires via close or known context destruction.
pub struct CopyTarget{token:CopyTargetToken,actual_context:(E,E),names:Target,bytes:usize,sequence:u64,last:Option<CopyReceipt>,faulted:bool,closed:bool,_thread:std::marker::PhantomData<std::rc::Rc<()>>}
#[derive(Clone,Copy)]struct State{read:u32,draw:u32,texture:u32,scissor:bool,dither:bool}
fn no_error()->CopyR<()>{gl_ok().map_err(|_|CopyError::Gl)}
impl State{
 fn get()->CopyR<Self>{let(mut read,mut draw,mut texture)=(0,0,0);let(scissor,dither)=unsafe{glGetIntegerv(READ_BINDING,&mut read);glGetIntegerv(DRAW_BINDING,&mut draw);glGetIntegerv(TXT_BINDING,&mut texture);(glIsEnabled(SCISSOR)!=0,glIsEnabled(DITHER)!=0)};no_error()?;Ok(Self{read:read as u32,draw:draw as u32,texture:texture as u32,scissor,dither})}
 fn restore(self)->CopyR<()>{unsafe{glBindFramebuffer(READ_FB,self.read);glBindFramebuffer(DRAW_FB,self.draw);glBindTexture(TEX,self.texture);if self.scissor{glEnable(SCISSOR)}else{glDisable(SCISSOR)}if self.dither{glEnable(DITHER)}else{glDisable(DITHER)}}no_error()}
}
fn delete_names(t:Target){unsafe{if t.fb!=0{glDeleteFramebuffers(1,&t.fb)}if t.color!=0{glDeleteTextures(1,&t.color)}if t.depth!=0{glDeleteTextures(1,&t.depth)}}}
fn attachments_ok(binding:u32,t:Target)->CopyR<bool>{
 // Only privately created immutable 2D storage. ES3.0 attachment queries
 // prove actual names, type, level and component sizes; size/format from
 // validated immutable allocation. No arbitrary external FBO size/security
 // attestation or malicious external same-context name mutation guarantee.
 if t.fb==0||t.color==0||t.depth==0||t.color==t.depth{return Ok(false)}
 let objects=unsafe{glIsFramebuffer(t.fb)!=0&&glIsTexture(t.color)!=0&&glIsTexture(t.depth)!=0};no_error()?;if !objects{return Ok(false)}
 let status=unsafe{glCheckFramebufferStatus(binding)};no_error()?;if status!=0x8cd5{return Ok(false)}
 let query=|a:u32,p:u32|->i32{let mut x=0;unsafe{glGetFramebufferAttachmentParameteriv(binding,a,p,&mut x)}x};
 let good=(query(COLOR,0x8cd0)==0x1702&&query(COLOR,0x8cd1)as u32==t.color&&query(COLOR,0x8cd2)==0&&
  query(DEPTH,0x8cd0)==0x1702&&query(DEPTH,0x8cd1)as u32==t.depth&&query(DEPTH,0x8cd2)==0&&
  [0x8212,0x8213,0x8214,0x8215].into_iter().all(|p|query(COLOR,p)==8)&&query(DEPTH,0x8216)==24&&query(DEPTH,0x8217)==0);
 no_error()?;Ok(good)
}
fn target_bytes(surface:Surface,budget:usize)->CopyR<usize>{
 if surface.width<=0||surface.height<=0||surface.width>512||surface.height>512{return Err(CopyError::Size)}
 let bytes=(surface.width as usize).checked_mul(surface.height as usize).and_then(|v|v.checked_mul(8)).ok_or(CopyError::Overflow)?;
 if budget<bytes||budget>512*512*8{return Err(CopyError::Budget)}Ok(bytes)
}
impl CopyTarget{
 fn allocate(ctx:&CopyContext,presenter:u64,surface:Surface,budget:usize)->CopyR<Self>{
  let bytes=target_bytes(surface,budget)?;if !ctx.current(){return Err(CopyError::Context)}let actual_context=context().ok_or(CopyError::Context)?;
  let id=NEXT_TARGET.fetch_update(Ordering::Relaxed,Ordering::Relaxed,|v|v.checked_add(1)).map_err(|_|CopyError::Overflow)?;
  no_error()?;let state=State::get()?;let mut t=Target::default();
  let create=(||->CopyR<()>{unsafe{glGenTextures(1,&mut t.color);glGenTextures(1,&mut t.depth);glGenFramebuffers(1,&mut t.fb)}no_error()?;if t.fb==0||t.color==0||t.depth==0{return Err(CopyError::Gl)}
   unsafe{for(tex,format)in [(t.color,0x8058),(t.depth,0x81a6)]{glBindTexture(TEX,tex);glTexStorage2D(TEX,1,format,surface.width,surface.height);glTexParameteri(TEX,0x2801,0x2600);glTexParameteri(TEX,0x2800,0x2600);glTexParameteri(TEX,0x2802,0x812f);glTexParameteri(TEX,0x2803,0x812f);}glBindTexture(TEX,t.depth);glTexParameteri(TEX,0x884c,0);glBindFramebuffer(FB,t.fb);glFramebufferTexture2D(FB,COLOR,TEX,t.color,0);glFramebufferTexture2D(FB,DEPTH,TEX,t.depth,0);}no_error()?;
   if !attachments_ok(FB,t)?{return Err(CopyError::TargetAttachment)}Ok(())})();
  if create.is_err(){delete_names(t);let _=state.restore();return create.and(Err(CopyError::Gl))}
  if state.restore().is_err(){delete_names(t);let _=no_error();return Err(CopyError::Gl)}
  Ok(Self{token:CopyTargetToken{presenter,context:ctx.id(),id,surface},actual_context,names:t,bytes,sequence:0,last:None,faulted:false,closed:false,_thread:std::marker::PhantomData})
 }
 pub fn token(&self)->CopyTargetToken{self.token}
 pub fn memory(&self)->CopyMemory{CopyMemory{attachment_logical_bytes:self.bytes,copy_logical_read_write_bytes:self.bytes*2}}
 fn valid(&self,ctx:&CopyContext,token:CopyTargetToken)->CopyR<()>{if self.closed{return Err(CopyError::Closed)}if self.faulted{return Err(CopyError::Fault)}if token!=self.token||ctx.id()!=self.token.context{return Err(CopyError::Target)}if !ctx.current()||context()!=Some(self.actual_context){return Err(CopyError::Context)}Ok(())}
 pub fn last_copy(&self,ctx:&CopyContext,token:CopyTargetToken)->Option<CopyReceipt>{self.valid(ctx,token).ok()?;self.last}
 pub fn close(&mut self,ctx:&CopyContext,token:CopyTargetToken)->CopyR<()>{
  if token!=self.token||ctx.id()!=self.token.context{return Err(CopyError::Target)}if self.closed{return Ok(())}if self.faulted{return Err(CopyError::Fault)}if !ctx.current()||context()!=Some(self.actual_context){return Err(CopyError::Context)}
  if no_error().is_err(){self.faulted=true;self.last=None;return Err(CopyError::Gl)}delete_names(self.names);self.names=Target::default();self.bytes=0;self.last=None;
  if no_error().is_err(){self.faulted=true;return Err(CopyError::Gl)}self.closed=true;Ok(())
 }
 #[cfg(service_fault)]pub(crate) fn copy_handles(&self)->(u32,u32,u32){(self.names.fb,self.names.color,self.names.depth)}
}
impl Presenter{
 pub(crate) fn bind_copy_context(&mut self,ctx:&CopyContext)->CopyR<()>{
  if self.copy_context.is_some()||!ctx.current()||!self.targets.valid()||!self.token.transfer_current(){return Err(CopyError::Context)}self.copy_context=Some(ctx.id());Ok(())
 }
 fn copy_context_ok(&self,ctx:&CopyContext)->CopyR<()>{
  if self.closed{return Err(CopyError::Closed)}if self.copy_fault||self.fault||self.cleanup_uncertain{return Err(CopyError::Fault)}
  if self.copy_context!=Some(ctx.id())||!ctx.current()||!self.targets.valid()||!self.token.transfer_current(){return Err(CopyError::Context)}Ok(())
 }
 fn latch_copy_fault(&mut self){self.copy_fault=true;self.copy_ready=false;self.fault=true;self.cleanup_uncertain=true;}
 pub(crate) fn new_copy_target(&mut self,ctx:&CopyContext,s:Surface,budget:usize)->CopyR<CopyTarget>{
  self.copy_context_ok(ctx)?;target_bytes(s,budget)?;
  match CopyTarget::allocate(ctx,self.token.transfer_id(),s,budget){Ok(t)=>Ok(t),Err(e)=>{if matches!(e,CopyError::Gl|CopyError::TargetAttachment){self.latch_copy_fault()}Err(e)}}
 }
 pub(crate) fn front_copy_token(&self,ctx:&CopyContext,s:&OriginalSession<'_>)->CopyR<FrontCopyToken>{
  self.copy_context_ok(ctx)?;if !self.copy_ready{return Err(CopyError::NoFront)}
  let status=self.front_status(s).ok_or(CopyError::NoFront)?;if !status.current{return Err(CopyError::Stale)}
  Ok(FrontCopyToken{presenter:self.token.transfer_id(),context:ctx.id(),surface:self.targets.surface,receipt:status.receipt})
 }
 pub(crate) fn copy_status(&self,ctx:&CopyContext,s:&OriginalSession<'_>,target:&CopyTarget,token:CopyTargetToken)->Option<CopyStatus>{
  if target.token.presenter!=self.token.transfer_id()||self.copy_context!=Some(ctx.id()){return None}
  let receipt=target.last_copy(ctx,token)?;let current=self.front_copy_token(ctx,s).is_ok_and(|front|front.receipt==receipt.source&&front.surface==receipt.surface);Some(CopyStatus{receipt,current})
 }
 pub(crate) fn copy_front(&mut self,ctx:&CopyContext,s:&OriginalSession<'_>,front:FrontCopyToken,target:&mut CopyTarget,token:CopyTargetToken)->CopyR<CopyReceipt>{
  // No GL operations or destination mutation for preflight refusal.
  let expected=self.front_copy_token(ctx,s)?;if front!=expected{return Err(CopyError::Stale)}
  target.valid(ctx,token)?;if target.token.presenter!=self.token.transfer_id()||target.actual_context!=self.targets.context{return Err(CopyError::Target)}
  if target.token.surface!=front.surface{return Err(CopyError::Size)}
  let next=target.sequence.checked_add(1).ok_or(CopyError::Overflow)?;let src=self.targets.targets[self.targets.front.ok_or(CopyError::NoFront)?];let dst=target.names;
  if src.fb==dst.fb||[src.color,src.depth].iter().any(|x|*x==dst.color||*x==dst.depth){return Err(CopyError::Target)}
  // Transfer touches read/draw FBO and raster enable state only. Preserve
  // caller bindings/scissor/dither on normal or validation-error route.
  if no_error().is_err(){target.faulted=true;target.last=None;self.latch_copy_fault();return Err(CopyError::Gl)}
  let state=match State::get(){Ok(v)=>v,Err(e)=>{target.faulted=true;target.last=None;self.latch_copy_fault();return Err(e)}};
  let result=(||->CopyR<()>{
   unsafe{glBindFramebuffer(READ_FB,src.fb);glBindFramebuffer(DRAW_FB,dst.fb)}no_error()?;
   if !attachments_ok(READ_FB,src)?{return Err(CopyError::SourceAttachment)}if !attachments_ok(DRAW_FB,dst)?{return Err(CopyError::TargetAttachment)}
   let sz=front.surface;
   unsafe{glReadBuffer(COLOR);glDrawBuffers(1,&COLOR);glDisable(SCISSOR);glDisable(DITHER);}no_error()?;
   // Never expose destination as complete while transfer in flight.
   target.last=None;
   unsafe{glBlitFramebuffer(0,0,sz.width,sz.height,0,0,sz.width,sz.height,COLOR_BIT|DEPTH_BIT,NEAREST);}
   #[cfg(service_fault)]if std::mem::replace(&mut self.copy_inject,false){unsafe{glBindBuffer(0xdead,0)}}
   unsafe{glFinish()};no_error()
  })();let restored=state.restore();
  if restored.is_err()||matches!(result,Err(CopyError::Gl|CopyError::SourceAttachment)){target.faulted=true;target.last=None;self.latch_copy_fault();return Err(if restored.is_err(){CopyError::Gl}else{result.unwrap_err()})}
  if result==Err(CopyError::TargetAttachment){target.faulted=true;target.last=None;return result.and(Err(CopyError::TargetAttachment))}result?;
  let receipt=CopyReceipt{source:front.receipt,target_id:target.token.id,target_copy_sequence:next,surface:front.surface,attachment_logical_bytes:target.bytes,copy_logical_read_write_bytes:target.bytes*2};target.sequence=next;target.last=Some(receipt);Ok(receipt)
 }
 #[cfg(service_fault)]pub(crate) fn inject_copy_error(&mut self){self.copy_inject=true;}
}
