// SPDX-License-Identifier: Apache-2.0
// Generated private Presenter extension. Actual caller-owned current EGL
// draw/read surface, explicit complete front color transfer + real EGL swap.
// Narrow exact single-sample RGBA8 linear/no-depth-stencil default scope.
const EGL_DRAW:i32=0x3059;const EGL_READ:i32=0x305a;const EGL_SUCCESS:i32=0x3000;
const EGL_WIDTH:i32=0x3057;const EGL_HEIGHT:i32=0x3056;const EGL_CONFIG_ID:i32=0x3028;const EGL_RENDER_BUFFER:i32=0x3086;const EGL_BACK_BUFFER:i32=0x3084;
const GL_BACK:u32=0x0405;const GL_NONE:u32=0;const GL_DRAW_BUFFER0:u32=0x8825;const GL_READ_BUFFER:u32=0x0c02;
unsafe extern "C"{
 fn eglGetCurrentSurface(which:i32)->E;fn eglQuerySurface(d:E,s:E,attr:i32,v:*mut i32)->u32;
 fn eglQueryContext(d:E,c:E,attr:i32,v:*mut i32)->u32;fn eglChooseConfig(d:E,attrs:*const i32,cfg:*mut E,n:i32,count:*mut i32)->u32;
 fn eglGetConfigAttrib(d:E,cfg:E,attr:i32,v:*mut i32)->u32;fn eglGetError()->i32;fn eglSwapBuffers(d:E,s:E)->u32;
 #[cfg(service_fault)]fn glReadPixels(x:i32,y:i32,w:i32,h:i32,format:u32,kind:u32,dst:*mut c_void);
 #[cfg(service_fault)]fn glPixelStorei(p:u32,v:i32);
}
static NEXT_DRAW_LEASE:AtomicU64=AtomicU64::new(1);
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum SwapError{Copy(CopyError),Surface,Size,Config,Retired,Fault,Gl,Egl(i32),Overflow}
impl From<CopyError>for SwapError{fn from(e:CopyError)->Self{Self::Copy(e)}}
type SwapR<T>=Result<T,SwapError>;
fn egl_ok()->SwapR<()>{let e=unsafe{eglGetError()};if e==EGL_SUCCESS{Ok(())}else{Err(SwapError::Egl(e))}}
fn egl_call(ok:u32)->SwapR<()>{let e=unsafe{eglGetError()};if e!=EGL_SUCCESS{return Err(SwapError::Egl(e))}if ok==0{Err(SwapError::Egl(0))}else{Ok(())}}
fn gl_clean()->SwapR<()>{no_error().map_err(|_|SwapError::Gl)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct Actual{display:E,context:E,draw:E,read:E}
fn actual()->Option<Actual>{let(display,context)=context()?;let(draw,read)=unsafe{(eglGetCurrentSurface(EGL_DRAW),eglGetCurrentSurface(EGL_READ))};if draw.is_null()||read.is_null(){None}else{Some(Actual{display,context,draw,read})}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct DefaultConfig{pub config_id:i32,pub color_bits:[i32;4],pub depth_bits:i32,pub stencil_bits:i32,pub sample_buffers:i32,pub samples:i32,pub render_buffer:i32}
fn inspect_egl(a:Actual,expected:Surface)->SwapR<DefaultConfig>{
 if a.draw!=a.read{return Err(SwapError::Surface)}egl_ok()?;
 let q=|attr:i32|->SwapR<i32>{let mut v=0;egl_call(unsafe{eglQuerySurface(a.display,a.draw,attr,&mut v)})?;Ok(v)};
 if q(EGL_WIDTH)?!=expected.width||q(EGL_HEIGHT)?!=expected.height{return Err(SwapError::Size)}
 let config_id=q(EGL_CONFIG_ID)?;let render_buffer=q(EGL_RENDER_BUFFER)?;if render_buffer!=EGL_BACK_BUFFER{return Err(SwapError::Config)}
 let mut ctx_id=0;egl_call(unsafe{eglQueryContext(a.display,a.context,EGL_CONFIG_ID,&mut ctx_id)})?;if ctx_id!=config_id{return Err(SwapError::Config)}
 let mut config=std::ptr::null_mut();let mut count=0;let attrs=[EGL_CONFIG_ID,config_id,0x3038];egl_call(unsafe{eglChooseConfig(a.display,attrs.as_ptr(),&mut config,1,&mut count)})?;if config.is_null()||count!=1{return Err(SwapError::Config)}
 let get=|attr:i32|->SwapR<i32>{let mut v=0;egl_call(unsafe{eglGetConfigAttrib(a.display,config,attr,&mut v)})?;Ok(v)};
 if get(EGL_CONFIG_ID)?!=config_id||get(0x303f)?!=0x308e||get(0x3020)?!=32{return Err(SwapError::Config)}
 let color_bits=[get(0x3024)?,get(0x3023)?,get(0x3022)?,get(0x3021)?];let depth_bits=get(0x3025)?;let stencil_bits=get(0x3026)?;let sample_buffers=get(0x3032)?;let samples=get(0x3031)?;
 if color_bits!=[8;4]||depth_bits!=0||stencil_bits!=0||sample_buffers!=0||samples!=0{return Err(SwapError::Config)}
 Ok(DefaultConfig{config_id,color_bits,depth_bits,stencil_bits,sample_buffers,samples,render_buffer})
}
#[derive(Clone,Copy)]struct DefaultBuffers{draw:u32,read:u32}
fn default_config_gl()->SwapR<DefaultBuffers>{
 // Caller has bound both default framebuffer read and draw. Query *actual*
 // default color attachment and color/depth/sample bits, not only EGL config.
 let status=unsafe{glCheckFramebufferStatus(DRAW_FB)};gl_clean()?;if status!=0x8cd5{return Err(SwapError::Config)}
 let query=|p:u32|->i32{let mut n=0;unsafe{glGetFramebufferAttachmentParameteriv(DRAW_FB,GL_BACK,p,&mut n)}n};
 let good=query(0x8cd0)==0x8218&&query(0x8210)==0x2601&&query(0x8211)==0x8c17&&[0x8212,0x8213,0x8214,0x8215].into_iter().all(|x|query(x)==8);
 gl_clean()?;if !good{return Err(SwapError::Config)}
 let get=|p:u32|->i32{let mut n=0;unsafe{glGetIntegerv(p,&mut n)}n};let bits=[get(0x0d52),get(0x0d53),get(0x0d54),get(0x0d55),get(0x0d56),get(0x0d57),get(0x80a8),get(0x80a9)];let draw=get(GL_DRAW_BUFFER0)as u32;let read=get(GL_READ_BUFFER)as u32;gl_clean()?;
 if bits!=[8,8,8,8,0,0,0,0]||![GL_BACK,GL_NONE].contains(&draw)||![GL_BACK,GL_NONE].contains(&read){return Err(SwapError::Config)}Ok(DefaultBuffers{draw,read})
}
impl DefaultBuffers{fn restore(self)->SwapR<()>{unsafe{glBindFramebuffer(READ_FB,0);glBindFramebuffer(DRAW_FB,0);glReadBuffer(self.read);glDrawBuffers(1,&self.draw);}gl_clean()}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct DrawSurfaceToken{presenter:u64,context:u64,id:u64,surface:Surface}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct SwapReceipt{pub source:Receipt,pub surface_id:u64,pub swap_sequence:u64,pub surface:Surface,pub copy_color_read_write_bytes:usize}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct SwapStatus{pub receipt:SwapReceipt,pub current:bool}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct SwapCounters{pub requests:u64,pub blit_attempts:u64,pub swap_attempts:u64,pub completed:u64,pub refused:u64}
/// Lease over caller-owned current EGL surface, not framebuffer ownership or
/// a handle transfer. Caller retires this lease before known surface/context
/// retirement, then acquires fresh unique token in new known lifetime.
pub struct DefaultSurface{token:DrawSurfaceToken,actual:Actual,config:DefaultConfig,retired:bool,faulted:bool,counters:SwapCounters,last:Option<SwapReceipt>,#[cfg(service_fault)]inject:u8,#[cfg(service_fault)]capture:bool,#[cfg(service_fault)]color:Option<Vec<u8>>,_thread:std::marker::PhantomData<std::rc::Rc<()>>}
impl DefaultSurface{
 pub fn token(&self)->DrawSurfaceToken{self.token}pub fn config(&self)->DefaultConfig{self.config}pub fn counters(&self)->SwapCounters{self.counters}
 fn valid(&self,ctx:&CopyContext,t:DrawSurfaceToken)->SwapR<()>{if self.retired{return Err(SwapError::Retired)}if self.faulted{return Err(SwapError::Fault)}if t!=self.token||ctx.id()!=self.token.context{return Err(SwapError::Surface)}if !ctx.current()||actual()!=Some(self.actual){return Err(SwapError::Surface)}Ok(())}
 pub fn retire(&mut self,ctx:&CopyContext,t:DrawSurfaceToken)->SwapR<()>{if t!=self.token||ctx.id()!=self.token.context{return Err(SwapError::Surface)}self.retired=true;self.last=None;#[cfg(service_fault)]{self.color=None;}Ok(())}
 pub fn last_swap(&self,ctx:&CopyContext,t:DrawSurfaceToken)->Option<SwapReceipt>{self.valid(ctx,t).ok()?;
  // Observational size/config check; failure cannot report an old receipt
  // current. EGL calls themselves may replace previous EGL error state.
  // No claim default/back-buffer contents preserved.
  for(attr,wanted)in [(EGL_WIDTH,self.token.surface.width),(EGL_HEIGHT,self.token.surface.height),(EGL_CONFIG_ID,self.config.config_id),(EGL_RENDER_BUFFER,self.config.render_buffer)]{let mut v=0;if unsafe{eglQuerySurface(self.actual.display,self.actual.draw,attr,&mut v)}==0||v!=wanted{return None}}self.last}
 #[cfg(service_fault)]pub(crate) fn capture_color_for_test(&mut self){self.capture=true}
 #[cfg(service_fault)]pub(crate) fn take_preswap_color(&mut self)->Option<Vec<u8>>{self.color.take()}
 #[cfg(service_fault)]pub(crate) fn inject_gl_after_blit(&mut self){self.inject=1}
 #[cfg(service_fault)]pub(crate) fn inject_actual_swap_error(&mut self){self.inject=2}
}
#[cfg(service_fault)]fn read_default_color(s:Surface)->SwapR<Vec<u8>>{
 // Test-only pre-swap exact readback. Normalize and restore pack state so
 // no pixel-pack buffer/stride can redirect/overflow the owned destination.
 let mut out=vec![0u8;(s.width*s.height*4)as usize];let keys=[0x0d05u32,0x0d02,0x0d03,0x0d04];let mut values=[0i32;4];let mut buffer=0i32;
 unsafe{for(i,k)in keys.into_iter().enumerate(){glGetIntegerv(k,&mut values[i]);}glGetIntegerv(0x88ed,&mut buffer);}gl_clean()?;
 unsafe{glBindBuffer(0x88eb,0);glPixelStorei(keys[0],1);for k in &keys[1..]{glPixelStorei(*k,0)}glBindFramebuffer(READ_FB,0);glReadBuffer(GL_BACK);glReadPixels(0,0,s.width,s.height,0x1908,0x1401,out.as_mut_ptr().cast());}
 let result=gl_clean();unsafe{for(i,k)in keys.into_iter().enumerate(){glPixelStorei(k,values[i]);}glBindBuffer(0x88eb,buffer as u32);}let restored=gl_clean();result?;restored?;Ok(out)
}
impl Presenter{
 pub(crate) fn acquire_default_surface(&mut self,ctx:&CopyContext,expected:Surface)->SwapR<DefaultSurface>{
  let entry_error=unsafe{eglGetError()};self.copy_context_ok(ctx)?;if expected!=self.targets.surface{return Err(SwapError::Size)}let a=actual().ok_or(SwapError::Surface)?;if entry_error!=EGL_SUCCESS{self.latch_copy_fault();return Err(SwapError::Egl(entry_error))}
  let config=match inspect_egl(a,expected){Ok(v)=>v,Err(e)=>{if matches!(e,SwapError::Egl(_)){self.latch_copy_fault()}return Err(e)}};
  if gl_clean().is_err(){self.latch_copy_fault();return Err(SwapError::Gl)}let state=match State::get(){Ok(v)=>v,Err(_)=>{self.latch_copy_fault();return Err(SwapError::Gl)}};
  unsafe{glBindFramebuffer(FB,0)}let result=gl_clean().and_then(|_|default_config_gl());let restored=state.restore();if restored.is_err()||matches!(result,Err(SwapError::Gl)){self.latch_copy_fault();return Err(SwapError::Gl)}result?;
  let id=NEXT_DRAW_LEASE.fetch_update(Ordering::Relaxed,Ordering::Relaxed,|v|v.checked_add(1)).map_err(|_|SwapError::Overflow)?;
  Ok(DefaultSurface{token:DrawSurfaceToken{presenter:self.token.transfer_id(),context:ctx.id(),id,surface:expected},actual:a,config,retired:false,faulted:false,counters:SwapCounters::default(),last:None,#[cfg(service_fault)]inject:0,#[cfg(service_fault)]capture:false,#[cfg(service_fault)]color:None,_thread:std::marker::PhantomData})
 }
 fn fault_default(&mut self,route:&mut DefaultSurface){route.faulted=true;route.last=None;#[cfg(service_fault)]{route.color=None;}self.latch_copy_fault();}
 pub(crate) fn default_status(&self,ctx:&CopyContext,s:&OriginalSession<'_>,surface:&DefaultSurface,token:DrawSurfaceToken)->Option<SwapStatus>{
  if surface.token.presenter!=self.token.transfer_id()||self.copy_context!=Some(ctx.id()){return None}let receipt=surface.last_swap(ctx,token)?;let current=self.front_copy_token(ctx,s).is_ok_and(|t|t.receipt==receipt.source&&t.surface==receipt.surface);Some(SwapStatus{receipt,current})
 }
 pub(crate) fn present_default(&mut self,ctx:&CopyContext,s:&OriginalSession<'_>,front:FrontCopyToken,route:&mut DefaultSurface,token:DrawSurfaceToken)->SwapR<SwapReceipt>{
  // Count attempted requests separately; only actual successful EGL swap
  // increments completed. Saturating diagnostics, unique receipt sequence
  // checked before any GL action. No caller scalar is a front authority.
  route.counters.requests=route.counters.requests.saturating_add(1);
  let result=self.present_default_inner(ctx,s,front,route,token);if result.is_err(){route.counters.refused=route.counters.refused.saturating_add(1);}result
 }
 fn present_default_inner(&mut self,ctx:&CopyContext,s:&OriginalSession<'_>,front:FrontCopyToken,route:&mut DefaultSurface,token:DrawSurfaceToken)->SwapR<SwapReceipt>{
  // Capture thread EGL error at entry: successful EGL getters may replace
  // it. Actual lifetime/ownership preflight still decides whether latching
  // this presenter is appropriate; stale/foreign calls never reach swap.
  let entry_error=unsafe{eglGetError()};let expected=self.front_copy_token(ctx,s)?;if front!=expected{return Err(CopyError::Stale.into())}route.valid(ctx,token)?;
  if route.token.presenter!=self.token.transfer_id()||route.token.surface!=front.surface{return Err(SwapError::Surface)}if entry_error!=EGL_SUCCESS{self.fault_default(route);return Err(SwapError::Egl(entry_error))}
  let config=match inspect_egl(route.actual,front.surface){Ok(v)=>v,Err(e)=>{if matches!(e,SwapError::Egl(_)){self.fault_default(route)}else{route.retired=true;route.last=None;}return Err(e)}};if config!=route.config{route.retired=true;route.last=None;return Err(SwapError::Config)}
  let next=route.counters.completed.checked_add(1).ok_or(SwapError::Overflow)?;let src=self.targets.targets[self.targets.front.ok_or(CopyError::NoFront)?];
  if gl_clean().is_err(){self.fault_default(route);return Err(SwapError::Gl)}let state=match State::get(){Ok(v)=>v,Err(_)=>{self.fault_default(route);return Err(SwapError::Gl)}};
  unsafe{glBindFramebuffer(FB,0)}let db=gl_clean().and_then(|_|default_config_gl());let db=match db{Ok(v)=>v,Err(e)=>{let restore=state.restore();if restore.is_err()||e==SwapError::Gl{self.fault_default(route);return Err(SwapError::Gl)}route.retired=true;route.last=None;return Err(e)}};
  let result=(||->SwapR<()>{unsafe{glBindFramebuffer(READ_FB,src.fb);glBindFramebuffer(DRAW_FB,0)}gl_clean()?;
   if !attachments_ok(READ_FB,src).map_err(|_|SwapError::Gl)?{return Err(CopyError::SourceAttachment.into())}
   unsafe{glReadBuffer(COLOR);glDrawBuffers(1,&GL_BACK);glDisable(SCISSOR);glDisable(DITHER);}gl_clean()?;
   // Once default back buffer may change, previous receipt cannot be reused
   // as current for this lease if transfer or swap fails.
   route.last=None;#[cfg(service_fault)]{route.color=None;}
   route.counters.blit_attempts=route.counters.blit_attempts.saturating_add(1);let sz=front.surface;
   unsafe{glBlitFramebuffer(0,0,sz.width,sz.height,0,0,sz.width,sz.height,COLOR_BIT,NEAREST);}
   #[cfg(service_fault)]if route.inject==1{route.inject=0;unsafe{glBindBuffer(0xdead,0)}}
   unsafe{glFinish()}gl_clean()?;
   #[cfg(service_fault)]if std::mem::replace(&mut route.capture,false){route.color=Some(read_default_color(sz)?);unsafe{glFinish()};gl_clean()?;}
   Ok(())})();
  // Restore private default draw/read routing too, then previous caller
  // framebuffer/bindings/scissor/dither. Both attempted even on GL error.
  let db_result=db.restore();let restored=state.restore();
  if db_result.is_err()||restored.is_err()||result.is_err(){let e=result.err().unwrap_or(SwapError::Gl);self.fault_default(route);return Err(if db_result.is_err()||restored.is_err(){SwapError::Gl}else{e})}
  // Recheck actual EGL lifetime/surface and exact queried size/config AFTER
  // completed GL copy and restoration, before the only swap call.
  if let Err(e)=route.valid(ctx,token){route.last=None;route.retired=true;return Err(e)}
  match inspect_egl(route.actual,front.surface){Ok(v)if v==route.config=>{},Ok(_)=>{route.retired=true;return Err(SwapError::Config)},Err(e)=>{route.retired=true;if matches!(e,SwapError::Egl(_)){self.fault_default(route)}return Err(e)}}
  if gl_clean().is_err(){self.fault_default(route);return Err(SwapError::Gl)}
  route.counters.swap_attempts=route.counters.swap_attempts.saturating_add(1);
  #[cfg(service_fault)]let draw=if route.inject==2{route.inject=0;std::ptr::null_mut()}else{route.actual.draw};
  #[cfg(not(service_fault))]let draw=route.actual.draw;
  if let Err(e)=egl_call(unsafe{eglSwapBuffers(route.actual.display,draw)}){self.fault_default(route);return Err(e)}
  // EGL success is acceptance of this explicit call, NOT physical display
  // presentation. EGL pbuffer swap has no effect by specification.
  let receipt=SwapReceipt{source:front.receipt,surface_id:route.token.id,swap_sequence:next,surface:front.surface,copy_color_read_write_bytes:(front.surface.width*front.surface.height*8)as usize};route.counters.completed=next;route.last=Some(receipt);Ok(receipt)
 }
}
