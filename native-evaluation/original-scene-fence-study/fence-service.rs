// Isolated existing scene/presenter + default lease façade. No EGL owner,
// no raw target or GL sync exposure, no automatic context takeover.
use crate::presenter::{FenceGate,FenceTicket,FencePhase,FencePoll,FenceError,FenceCounters};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum FenceSceneError{Fence(FenceError),Service(ServiceError),Present(PresentError),Swap(SwapError),Copy(CopyError)}
impl From<FenceError>for FenceSceneError{fn from(e:FenceError)->Self{Self::Fence(e)}}
impl From<ServiceError>for FenceSceneError{fn from(e:ServiceError)->Self{Self::Service(e)}}
impl From<PresentError>for FenceSceneError{fn from(e:PresentError)->Self{Self::Present(e)}}
impl From<SwapError>for FenceSceneError{fn from(e:SwapError)->Self{Self::Swap(e)}}
impl From<CopyError>for FenceSceneError{fn from(e:CopyError)->Self{Self::Copy(e)}}
type FSR<T>=Result<T,FenceSceneError>;
pub struct FenceScene<'r>{scene:SceneService<'r>,route:DefaultSurface,gate:FenceGate}
impl<'r>FenceScene<'r>{
    pub fn new(r:&'r Registry,seed:u32,center:Center,feet:[f32;3],payload:BudgetLimits,surface:Surface,render:RenderBudget,ctx:&CopyContext)->FSR<Self>{
        let mut scene=SceneService::new_presentable(r,seed,center,feet,payload,surface,render,ctx)?;
        let route=match scene.acquire_default_surface(ctx,surface){Ok(v)=>v,Err(e)=>{
            if scene.close().is_err(){return Err(FenceError::Uncertain.into())}return Err(e.into())
        }};
        Ok(Self{scene,route,gate:FenceGate::default()})
    }
    pub fn phase(&self)->FencePhase{self.gate.phase()}
    pub fn front(&self)->Option<FrontStatus>{self.scene.front()}
    pub fn counters(&self)->FenceCounters{self.gate.counters()}
    pub fn render_counters(&self)->RenderCounters{self.scene.counters().1}
    pub fn swap_counters(&self)->crate::presenter::SwapCounters{self.route.counters()}
    pub fn memory(&self)->Memory{self.scene.memory()}
    pub fn inline_gate_bytes(&self)->usize{std::mem::size_of::<FenceGate>()}
    pub fn session(&self)->FSR<&OriginalSession<'r>>{Ok(self.scene.session()?)}
    pub fn submit(&mut self,ctx:&CopyContext)->FSR<FenceTicket>{if matches!(self.scene.lifecycle(),Lifecycle::Pending{..}){return Err(ServiceError::Pending.into())}let s=self.scene.session.as_ref().ok_or(ServiceError::Closed)?;Ok(self.scene.presenter.submit_fence(s,ctx,&self.route,self.route.token(),&mut self.gate)?)}
    pub fn poll(&mut self,ctx:&CopyContext,t:FenceTicket,ns:u64)->FSR<FencePoll>{let s=self.scene.session.as_ref().ok_or(ServiceError::Closed)?;Ok(self.scene.presenter.poll_fence(s,ctx,&self.route,self.route.token(),&mut self.gate,t,ns)?)}
    pub fn discard(&mut self,t:FenceTicket)->FSR<()>{Ok(self.gate.discard(t)?)}
    /// CPU-only original session updates may stale an in-flight frame.
    /// No GPU target, renderer or owner transition is touched.
    pub fn look(&mut self,x:f32,y:f32)->FSR<()>{self.gate.cpu_only()?;Ok(self.scene.look(x,y)?)}
    pub fn step(&mut self,dt:f32,s:f32,f:f32)->FSR<()>{self.gate.cpu_only()?;Ok(self.scene.step(dt,s,f)?)}
    pub fn begin_shift(&mut self,d:Shift)->FSR<MoveToken>{self.gate.ready()?;Ok(self.scene.begin_shift(d)?)}
    pub fn begin_teleport(&mut self,c:Center,p:[f32;3])->FSR<MoveToken>{self.gate.ready()?;Ok(self.scene.begin_teleport(c,p)?)}
    pub fn stage_next(&mut self,t:MoveToken)->FSR<bool>{self.gate.ready()?;Ok(self.scene.stage_next(t)?)}
    pub fn commit(&mut self,t:MoveToken)->FSR<()>{self.gate.ready()?;Ok(self.scene.commit(t)?)}
    pub fn cancel(&mut self,t:MoveToken)->FSR<()>{self.gate.ready()?;Ok(self.scene.cancel(t)?)}
    /// Existing exact default transfer + glFinish + actual EGL swap. No
    /// new presentation contract or arbitrary raw framebuffer operations.
    pub fn present(&mut self,ctx:&CopyContext)->FSR<SwapReceipt>{self.gate.ready()?;let front=self.scene.front_copy_token(ctx)?;let tok=self.route.token();Ok(self.scene.present_default(ctx,front,&mut self.route,tok)?)}
    pub fn present_status(&self,ctx:&CopyContext)->Option<SwapStatus>{self.gate.ready().ok()?;self.scene.default_status(ctx,&self.route,self.route.token())}
    pub fn reset_renderer(&mut self)->FSR<()>{self.gate.ready()?;Ok(self.scene.reset_renderer()?)}
    pub fn close(&mut self,ctx:&CopyContext)->FSR<()>{self.gate.ready()?;if self.scene.lifecycle()==Lifecycle::Closed{return Ok(())}if self.scene.lifecycle()!=Lifecycle::Ready{return Err(ServiceError::Pending.into())}self.scene.presenter.fence_close_context(ctx,&self.route,self.route.token())?;self.route.retire(ctx,self.route.token())?;Ok(self.scene.close()?)}
    #[cfg(service_fault)]pub(crate) fn front_handles(&self)->Option<(u32,u32,u32)>{self.scene.front_handles()}
    #[cfg(service_fault)]pub(crate) fn capture_color_for_test(&mut self){self.route.capture_color_for_test()}
    #[cfg(service_fault)]pub(crate) fn take_preswap_color(&mut self)->Option<Vec<u8>>{self.route.take_preswap_color()}
    #[cfg(service_fault)]pub(crate) fn inject_draw_gl_error(&mut self){self.scene.inject_gl_error_next()}
}
