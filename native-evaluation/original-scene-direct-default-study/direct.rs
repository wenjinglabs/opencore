// SPDX-License-Identifier: Apache-2.0
// Explicit mutually distinct direct-default proof. No private complete
// target, rollback, retained presentable receipt, or EGL ownership.
use crate::original::{Center,Shift,MoveToken,Phase,SessionError};
use crate::owner::{Registry,BudgetLimits};
unsafe extern "C"{fn glGetString(name:u32)->*const i8;}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum DirectError{Context,Surface,Stale,Pending,Closed,Fault,Unsupported,Parity,Session(SessionError),Render(RenderError),Swap(SwapError),Overflow}
impl From<SessionError> for DirectError{fn from(e:SessionError)->Self{Self::Session(e)}}
impl From<RenderError> for DirectError{fn from(e:RenderError)->Self{Self::Render(e)}}
impl From<SwapError> for DirectError{fn from(e:SwapError)->Self{Self::Swap(e)}}
type DR<T>=Result<T,DirectError>;
/// Opaque authorization for exactly the next accepted draw of the current
/// committed scene, never an edit token or private complete front authority.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct DrawRequest{route:u64,context:u64,presenter:u64,owner:u64,epoch:u64,revision:u64,frame:Frame,sequence:u64,surface:Surface}
/// Historical submission/accepted-swap event only. EGL pbuffer swap is a
/// no-op under EGL; no assertion of visible presentation or contents after.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct DirectReceipt{pub route:u64,pub surface:Surface,pub sequence:u64,pub owner_id:u64,pub owner_epoch:u64,pub scene_revision:u64,pub mode:RenderMode,pub sections:usize,pub draws:usize,pub hits:usize,pub rebuilds:usize,pub upload_bytes:usize}
#[derive(Clone,Copy,Default,Debug,PartialEq,Eq)]
pub struct DirectCounters{pub requests:u64,pub render_attempts:u64,pub swap_attempts:u64,pub accepted:u64,pub refusals:u64}
#[cfg(service_fault)]#[derive(Debug,PartialEq,Eq)]
pub struct TestPixels{pub color:Vec<u8>,pub depth:Vec<u32>}
#[cfg(service_fault)]#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct TestComparison{pub pixels:usize,pub color_mismatches:usize,pub depth_mismatches:usize,pub max_depth_delta:u32,pub first_depth:Option<(u32,u32)>,pub depth_delta_gt256:usize}
#[cfg(service_fault)]impl TestPixels{
 pub(crate) fn compare(&self,b:&Self)->TestComparison{
  assert_eq!(self.color.len(),b.color.len());assert_eq!(self.depth.len(),b.depth.len());assert_eq!(self.color.len(),self.depth.len()*4);
  let mut q=TestComparison{pixels:self.depth.len(),..Default::default()};
  for(a,b)in self.color.chunks_exact(4).zip(b.color.chunks_exact(4)){q.color_mismatches+=usize::from(a!=b)}
  for(&a,&b)in self.depth.iter().zip(&b.depth){if a!=b{q.depth_mismatches+=1;q.first_depth.get_or_insert((a,b));let d=a.abs_diff(b);q.max_depth_delta=q.max_depth_delta.max(d);q.depth_delta_gt256+=usize::from(d>256)}}
  q
 }
}
fn nv_read_depth()->DR<()>{
 let ext=unsafe{glGetString(0x1f03)};
 gl_clean()?;
 if ext.is_null(){return Err(DirectError::Unsupported)}
 let b=unsafe{std::ffi::CStr::from_ptr(ext.cast())}.to_bytes();
 if !b.split(|&v|v==b' ').any(|v|v==b"GL_NV_read_depth"){return Err(DirectError::Unsupported)}
 Ok(())
}
fn direct_buffers()->DR<()>{
 // Explicit ownership of the current default route, not arbitrary caller
 // state. We do not change NONE to BACK; refuse invalid read/draw routing.
 unsafe{glBindFramebuffer(FB,0)}
 let db=default_config_gl()?;
 if db.draw!=GL_BACK||db.read!=GL_BACK{return Err(DirectError::Surface)}
 let status=unsafe{glCheckFramebufferStatus(READ_FB)};gl_clean()?;
 if status!=0x8cd5{return Err(DirectError::Unsupported)}
 Ok(())
}
/// Test-only normalized GL_UNSIGNED_INT depth read (GL_NV_read_depth). The
/// precise D24 read gate is tested on actual host GL; no CPU depth guess.
#[cfg(service_fault)]pub(crate) fn read_test_depth(s:Surface,fb:u32)->DR<Vec<u32>>{
 nv_read_depth()?;
 let n=(s.width as usize).checked_mul(s.height as usize).ok_or(DirectError::Overflow)?;
 if s.width<=0||s.height<=0||s.width>512||s.height>512{return Err(DirectError::Unsupported)}
 let mut out=vec![0u32;n];let keys=[0x0d05,0x0d02,0x0d03,0x0d04];let mut v=[0;4];let(mut pack,mut read)=(0,0);
 unsafe{for(i,k)in keys.into_iter().enumerate(){glGetIntegerv(k,&mut v[i]);}glGetIntegerv(0x88ed,&mut pack);glGetIntegerv(READ_BINDING,&mut read);}
 gl_clean()?;
 unsafe{glBindFramebuffer(READ_FB,fb);glBindBuffer(0x88eb,0);glPixelStorei(keys[0],1);for k in &keys[1..]{glPixelStorei(*k,0)}glReadPixels(0,0,s.width,s.height,0x1902,0x1405,out.as_mut_ptr().cast());}
 let result=gl_clean();
 unsafe{for(i,k)in keys.into_iter().enumerate(){glPixelStorei(k,v[i]);}glBindBuffer(0x88eb,pack as u32);glBindFramebuffer(READ_FB,read as u32);}
 let restore=gl_clean();result?;restore?;Ok(out)
}
/// Caller-owned current EGL context/surface with explicitly exclusive
/// render-state use. Create a fresh CopyContext only for a known new context,
/// close before surface/context retirement; never infer destroyed handles
/// from raw pointer equality. No GL cleanup on Rust Drop.
pub struct DirectScene<'r>{
 session:OriginalSession<'r>,renderer:Presenter,route:u64,context:u64,actual:Actual,config:DefaultConfig,
 counters:DirectCounters,closed:bool,retired:bool,uncertain:bool,
 #[cfg(service_fault)]capture:bool,#[cfg(service_fault)]pixels:Option<TestPixels>,#[cfg(service_fault)]expected:Option<TestPixels>,#[cfg(service_fault)]comparison:Option<TestComparison>,#[cfg(service_fault)]test_work:Option<Receipt>,#[cfg(service_fault)]inject:u8,
 _thread:std::marker::PhantomData<std::rc::Rc<()>>,
}
impl<'r>DirectScene<'r>{
 pub fn new(r:&'r Registry,seed:u32,center:Center,feet:[f32;3],payload:BudgetLimits,surface:Surface,budget:RenderBudget,ctx:&CopyContext)->DR<Self>{
  // Must capture entry EGL error before EGL getters can overwrite it.
  let entry=unsafe{eglGetError()};
  if !ctx.current(){return Err(DirectError::Context)}
  if entry!=EGL_SUCCESS{return Err(SwapError::Egl(entry).into())}
  let a=actual().ok_or(DirectError::Context)?;let config=inspect_egl(a,surface)?;
  gl_clean()?;direct_buffers()?;nv_read_depth()?;
  let id=NEXT_DRAW_LEASE.fetch_update(Ordering::Relaxed,Ordering::Relaxed,|v|v.checked_add(1)).map_err(|_|DirectError::Overflow)?;
  let session=OriginalSession::new(r,seed,center,feet,payload)?;
  let renderer=Presenter::new_direct_renderer(r,surface,budget)?;
  Ok(Self{session,renderer,route:id,context:ctx.id(),actual:a,config,counters:DirectCounters::default(),closed:false,retired:false,uncertain:false,
   #[cfg(service_fault)]capture:false,#[cfg(service_fault)]pixels:None,#[cfg(service_fault)]expected:None,#[cfg(service_fault)]comparison:None,#[cfg(service_fault)]test_work:None,#[cfg(service_fault)]inject:0,
   _thread:std::marker::PhantomData})
 }
 pub fn session(&self)->DR<&OriginalSession<'r>>{self.alive()?;Ok(&self.session)}
 fn alive(&self)->DR<()>{if self.closed{return Err(DirectError::Closed)}if self.uncertain{return Err(DirectError::Fault)}if self.retired{return Err(DirectError::Surface)}Ok(())}
 fn session_mut(&mut self)->DR<&mut OriginalSession<'r>>{self.alive()?;Ok(&mut self.session)}
 pub fn step(&mut self,dt:f32,s:f32,f:f32)->DR<()>{Ok(self.session_mut()?.step(dt,s,f)?)}
 pub fn look(&mut self,x:f32,y:f32)->DR<()>{Ok(self.session_mut()?.look(x,y)?)}
 pub fn jump(&mut self,dt:f32,s:f32,f:f32)->DR<()>{Ok(self.session_mut()?.jump(dt,s,f)?)}
 pub fn begin_shift(&mut self,d:Shift)->DR<MoveToken>{Ok(self.session_mut()?.begin_shift(d)?)}
 pub fn begin_teleport(&mut self,c:Center,feet:[f32;3])->DR<MoveToken>{Ok(self.session_mut()?.begin_teleport(c,feet)?)}
 pub fn stage_next(&mut self,t:MoveToken)->DR<bool>{Ok(self.session_mut()?.stage_next(t)?)}
 pub fn commit(&mut self,t:MoveToken)->DR<()>{Ok(self.session_mut()?.commit(t)?)}
 pub fn cancel(&mut self,t:MoveToken)->DR<()>{Ok(self.session_mut()?.cancel(t)?)}
 fn scope(&self,ctx:&CopyContext)->DR<()>{
  self.alive()?;
  if ctx.id()!=self.context||!ctx.current()||!self.renderer.token.transfer_current(){return Err(DirectError::Context)}
  if actual()!=Some(self.actual){return Err(DirectError::Surface)}Ok(())
 }
 pub fn request(&self)->DR<DrawRequest>{
  self.alive()?;
  if self.session.phase()!=Phase::Ready{return Err(DirectError::Pending)}
  let sequence=self.counters.accepted.checked_add(1).ok_or(DirectError::Overflow)?;
  Ok(DrawRequest{route:self.route,context:self.context,presenter:self.renderer.token.transfer_id(),owner:self.session.owner_id(),epoch:self.session.epoch(),revision:self.session.revision(),frame:self.session.frame(),sequence,surface:self.renderer.targets.surface})
 }
 pub fn counters(&self)->DirectCounters{self.counters}
 pub fn renderer_counters(&self)->RenderCounters{self.renderer.counters()}
 pub fn memory(&self)->Memory{self.renderer.memory()}
 pub fn default_logical_bytes(&self)->usize{(self.renderer.targets.surface.width*self.renderer.targets.surface.height*8)as usize}
 pub fn uncertain(&self)->bool{self.uncertain}
 fn latch(&mut self){self.uncertain=true;self.renderer.latch_copy_fault();#[cfg(service_fault)]{self.pixels=None;self.capture=false;self.expected=None;}}
 fn verify_route(&self,ctx:&CopyContext)->DR<()>{
  self.scope(ctx)?;
  if inspect_egl(self.actual,self.renderer.targets.surface)?!=self.config{return Err(DirectError::Unsupported)}
  gl_clean()?;direct_buffers()
 }
 pub fn draw_swap(&mut self,ctx:&CopyContext,t:DrawRequest)->DR<DirectReceipt>{
  inc(&mut self.counters.requests);
  let result=self.draw_swap_inner(ctx,t);
  if result.is_err(){inc(&mut self.counters.refusals)}
  result
 }
 fn draw_swap_inner(&mut self,ctx:&CopyContext,t:DrawRequest)->DR<DirectReceipt>{
  let entry=unsafe{eglGetError()};
  if self.request()?!=t{return Err(DirectError::Stale)}
  self.scope(ctx)?;
  if entry!=EGL_SUCCESS{self.latch();return Err(SwapError::Egl(entry).into())}
  if let Err(e)=self.verify_route(ctx){
   // A known incompatible query before drawing retires this route. Actual
   // owned driver errors are conservatively sticky. A foreign current route
   // refusal above did not reach any draw or swap.
   if matches!(e,DirectError::Swap(SwapError::Egl(_)|SwapError::Gl)){self.latch()}else if e!=DirectError::Surface{self.retired=true}
   return Err(e)
  }
  #[cfg(service_fault)]let inject=std::mem::replace(&mut self.inject,0);
  inc(&mut self.counters.render_attempts);inc(&mut self.renderer.counters.attempts);
  let outcome=self.renderer.direct_work(&self.session);
  let work=match outcome{Ok(w)=>w,Err(e)=>{inc(&mut self.renderer.counters.failed);self.latch();return Err(e.into())}};
  #[cfg(service_fault)]{self.test_work=Some(work);}
  // Renderer completed GL work in the actual default back. From here on
  // ANY refusal is sticky; altered buffer cannot be rolled back.
  #[cfg(service_fault)]if inject==1{unsafe{glBindBuffer(0xdead,0)}}
  let entry=unsafe{eglGetError()};
  if entry!=EGL_SUCCESS{self.latch();return Err(SwapError::Egl(entry).into())}
  if let Err(e)=self.verify_route(ctx){self.latch();return Err(e)}
  #[cfg(service_fault)]if std::mem::replace(&mut self.capture,false){
   let capture=(||->DR<TestPixels>{Ok(TestPixels{color:read_default_color(t.surface)?,depth:read_test_depth(t.surface,0)?})})();
   match capture{Ok(p)=>{
    if let Some(expected)=self.expected.take(){let cmp=expected.compare(&p);self.comparison=Some(cmp);if cmp.color_mismatches!=0||cmp.depth_mismatches!=0{self.latch();return Err(DirectError::Parity)}}
    self.pixels=Some(p)
   },Err(e)=>{self.latch();return Err(e)}}
  }
  inc(&mut self.counters.swap_attempts);
  #[cfg(service_fault)]let surf=if inject==2{std::ptr::null_mut()}else{self.actual.draw};
  #[cfg(not(service_fault))]let surf=self.actual.draw;
  if let Err(e)=egl_call(unsafe{eglSwapBuffers(self.actual.display,surf)}){self.latch();return Err(e.into())}
  self.renderer.sequence=t.sequence;
  self.counters.accepted=t.sequence;inc(&mut self.renderer.counters.complete);
  match work.mode{RenderMode::FloatCache=>inc(&mut self.renderer.counters.cache_frames),RenderMode::Diagnostic=>inc(&mut self.renderer.counters.diagnostic_frames)}
  Ok(DirectReceipt{route:self.route,surface:t.surface,sequence:t.sequence,owner_id:work.owner_id,owner_epoch:work.owner_epoch,scene_revision:work.scene_revision,mode:work.mode,sections:work.sections,draws:work.draws,hits:work.hits,rebuilds:work.rebuilds,upload_bytes:work.upload_bytes})
 }
 /// Successful same-context explicit renderer retirement only. On partial
 /// draw/driver uncertainty caller must destroy the actual context via its
 /// known external lifecycle; this object cannot reacquire or take over.
 pub fn close(&mut self,ctx:&CopyContext)->DR<()>{
  if self.closed{return Ok(())}let entry=unsafe{eglGetError()};self.scope(ctx)?;
  if self.session.phase()!=Phase::Ready{return Err(DirectError::Pending)}
  if entry!=EGL_SUCCESS{self.latch();return Err(SwapError::Egl(entry).into())}
  if gl_clean().is_err(){self.latch();return Err(SwapError::Gl.into())}
  if let Err(e)=self.renderer.retire(){self.latch();return Err(e.into())}
  self.renderer.proof=None;self.renderer.decision=None;self.renderer.closed=true;self.closed=true;
  #[cfg(service_fault)]{self.capture=false;self.pixels=None;self.expected=None;}
  Ok(())
 }
 #[cfg(service_fault)]pub(crate) fn capture_for_test(&mut self){self.capture=true;self.pixels=None;self.expected=None;self.comparison=None;self.test_work=None}
 #[cfg(service_fault)]pub(crate) fn expect_for_test(&mut self,p:TestPixels){assert_eq!(p.depth.len(),(self.renderer.targets.surface.width*self.renderer.targets.surface.height)as usize);assert_eq!(p.color.len(),p.depth.len()*4);self.capture_for_test();self.expected=Some(p);}
 #[cfg(service_fault)]pub(crate) fn comparison_for_test(&self)->Option<TestComparison>{self.comparison}
 #[cfg(service_fault)]pub(crate) fn work_for_test(&self)->Option<Receipt>{self.test_work}
 #[cfg(service_fault)]pub(crate) fn take_pixels(&mut self)->Option<TestPixels>{self.pixels.take()}
 #[cfg(service_fault)]pub(crate) fn inject_after_render(&mut self){self.inject=1}
 #[cfg(service_fault)]pub(crate) fn inject_actual_swap_error(&mut self){self.inject=2}
 #[cfg(service_fault)]pub(crate) fn inject_inside_renderer(&mut self){self.renderer.inject=2}
 #[cfg(service_fault)]pub(crate) fn private_targets_absent(&self)->bool{self.renderer.targets.targets==[Target::default();2]&&self.renderer.targets.front.is_none()&&self.renderer.front.is_none()&&!self.renderer.copy_ready}
}
