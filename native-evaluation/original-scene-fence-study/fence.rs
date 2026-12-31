// Original optional actual one-in-flight private back fence gate. Existing
// actual copy/present route and actual EGL context owner remain unchanged.
const SYNC_GPU_COMMANDS_COMPLETE:u32=0x9117;
const ALREADY_SIGNALED:u32=0x911a;
const TIMEOUT_EXPIRED:u32=0x911b;
const CONDITION_SATISFIED:u32=0x911c;
const WAIT_FAILED:u32=0x911d;
pub const MAX_FENCE_WAIT_NS:u64=2_000_000;
unsafe extern "C"{
    fn glFenceSync(condition:u32,flags:u32)->E;
    fn glFlush();
    fn glClientWaitSync(sync:E,flags:u32,timeout:u64)->u32;
    fn glDeleteSync(sync:E);
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum FenceError{Busy,Stale,Context,WaitLimit,Uncertain,Gl,Overflow,Render(RenderError),Copy(CopyError),Swap(SwapError)}
impl From<RenderError>for FenceError{fn from(e:RenderError)->Self{Self::Render(e)}}
impl From<CopyError>for FenceError{fn from(e:CopyError)->Self{Self::Copy(e)}}
impl From<SwapError>for FenceError{fn from(e:SwapError)->Self{Self::Swap(e)}}
type FenceR<T>=Result<T,FenceError>;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct FenceTicket{presenter:u64,context:u64,attempt:u64,sequence:u64}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum FencePoll{Pending,Complete(Receipt),Discarded}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum FencePhase{Idle,Submitted{ticket:FenceTicket,discard_requested:bool},Uncertain{ticket:FenceTicket}}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct FenceCounters{pub submitted:u64,pub polls:u64,pub timeouts:u64,pub completed:u64,pub discarded:u64,pub failed:u64,pub rejected:u64}
#[derive(Clone,Copy)]struct PendingFence{
    ticket:FenceTicket,sync:E,back:usize,receipt:Receipt,scene:ProofKey,
    actual:Actual,route:DrawSurfaceToken,discard:bool,uncertain:bool,
}
#[derive(Default)]pub(crate) struct FenceGate{pending:Option<PendingFence>,next:u64,counters:FenceCounters,_thread:std::marker::PhantomData<std::rc::Rc<()>>}
impl FenceGate{
    pub(crate) fn phase(&self)->FencePhase{match self.pending{None=>FencePhase::Idle,Some(p)if p.uncertain=>FencePhase::Uncertain{ticket:p.ticket},Some(p)=>FencePhase::Submitted{ticket:p.ticket,discard_requested:p.discard}}}
    pub(crate) fn counters(&self)->FenceCounters{self.counters}
    pub(crate) fn ready(&self)->FenceR<()>{match self.phase(){FencePhase::Idle=>Ok(()),FencePhase::Submitted{..}=>Err(FenceError::Busy),FencePhase::Uncertain{..}=>Err(FenceError::Uncertain)}}
    pub(crate) fn discard(&mut self,t:FenceTicket)->FenceR<()>{let p=self.pending.as_mut().filter(|p|p.ticket==t).ok_or(FenceError::Stale)?;if p.uncertain{return Err(FenceError::Uncertain)}p.discard=true;Ok(())}
    // CPU-only scene state may advance while signal unknown; current
    // receipt proof will compare exact submitted scope after completion.
    pub(crate) fn cpu_only(&self)->FenceR<()>{if matches!(self.phase(),FencePhase::Uncertain{..}){Err(FenceError::Uncertain)}else{Ok(())}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]enum WaitState{Signal,Timeout,Failure}
fn classify_wait(v:u32)->WaitState{match v{ALREADY_SIGNALED|CONDITION_SATISFIED=>WaitState::Signal,TIMEOUT_EXPIRED=>WaitState::Timeout,WAIT_FAILED=>WaitState::Failure,_=>WaitState::Failure}}
impl Presenter{
    fn fence_route(&self,ctx:&CopyContext,route:&DefaultSurface,t:DrawSurfaceToken)->FenceR<Actual>{
        // EGL getters can replace an earlier thread error. Capture first,
        // but latch only after exact presenter/context/route ownership.
        let entry_error=unsafe{eglGetError()};
        self.copy_context_ok(ctx)?;route.valid(ctx,t)?;
        if t.presenter!=self.token.transfer_id()||t.surface!=self.targets.surface{return Err(FenceError::Context)}
        let a=actual().ok_or(FenceError::Context)?;
        if entry_error!=EGL_SUCCESS{return Err(SwapError::Egl(entry_error).into())}
        if inspect_egl(a,t.surface)?!=route.config{return Err(FenceError::Context)}
        Ok(a)
    }
    pub(crate) fn fence_close_context(&self,ctx:&CopyContext,route:&DefaultSurface,t:DrawSurfaceToken)->FenceR<()>{
        let entry_error=unsafe{eglGetError()};
        if self.cleanup_uncertain{return Err(FenceError::Uncertain)}
        if self.copy_context!=Some(ctx.id())||!self.targets.valid()||!self.token.transfer_current()||!ctx.current(){return Err(FenceError::Context)}
        if t.presenter!=self.token.transfer_id()||t.surface!=self.targets.surface{return Err(FenceError::Context)}
        route.valid(ctx,t)?;if entry_error!=EGL_SUCCESS{return Err(SwapError::Egl(entry_error).into())}Ok(())
    }
    fn fence_uncertain(&mut self,g:&mut FenceGate)->FenceError{
        if let Some(p)=g.pending.as_mut(){if !p.uncertain{p.uncertain=true;inc(&mut g.counters.failed);inc(&mut self.counters.failed)}}
        self.latch_copy_fault();FenceError::Uncertain
    }
    pub(crate) fn submit_fence(&mut self,s:&OriginalSession<'_>,ctx:&CopyContext,route:&DefaultSurface,t:DrawSurfaceToken,g:&mut FenceGate)->FenceR<FenceTicket>{
        if let Err(e)=g.ready(){inc(&mut g.counters.rejected);return Err(e)}
        let a=match self.fence_route(ctx,route,t){Ok(v)=>v,Err(e)=>{inc(&mut g.counters.rejected);if matches!(e,FenceError::Swap(SwapError::Egl(_))){self.latch_copy_fault()}return Err(e)}};
        let next=match g.next.checked_add(1){Some(v)=>v,None=>{inc(&mut g.counters.rejected);return Err(FenceError::Overflow)}};
        g.next=next;inc(&mut self.counters.attempts);
        let(back,receipt)=match self.submit_draw_inner(s){Ok(v)=>v,Err(e)=>{inc(&mut self.counters.failed);inc(&mut g.counters.failed);self.copy_ready=false;return Err(e.into())}};
        let ticket=FenceTicket{presenter:self.token.transfer_id(),context:ctx.id(),attempt:next,sequence:receipt.sequence};
        // Once actual back draw was submitted, ownership is retained even
        // if fence creation/flush fails and no usable sync name exists.
        g.pending=Some(PendingFence{ticket,sync:std::ptr::null_mut(),back,receipt,scene:ProofKey{owner_id:s.owner_id(),epoch:s.epoch(),frame:s.frame()},actual:a,route:t,discard:false,uncertain:false});
        if gl_ok().is_err(){return Err(self.fence_uncertain(g))}
        let sync=unsafe{glFenceSync(SYNC_GPU_COMMANDS_COMPLETE,0)};
        g.pending.as_mut().expect("pending draw").sync=sync;
        if sync.is_null()||gl_ok().is_err(){return Err(self.fence_uncertain(g))}
        unsafe{glFlush()};if gl_ok().is_err(){return Err(self.fence_uncertain(g))}
        inc(&mut g.counters.submitted);Ok(ticket)
    }
    pub(crate) fn poll_fence(&mut self,s:&OriginalSession<'_>,ctx:&CopyContext,route:&DefaultSurface,t:DrawSurfaceToken,g:&mut FenceGate,ticket:FenceTicket,wait_ns:u64)->FenceR<FencePoll>{
        let p=match g.pending.filter(|p|p.ticket==ticket){Some(p)=>p,None=>{inc(&mut g.counters.rejected);return Err(FenceError::Stale)}};
        if p.uncertain{inc(&mut g.counters.rejected);return Err(FenceError::Uncertain)}
        if wait_ns>MAX_FENCE_WAIT_NS{inc(&mut g.counters.rejected);return Err(FenceError::WaitLimit)}
        if p.route!=t||ticket.context!=ctx.id()||ticket.presenter!=self.token.transfer_id(){inc(&mut g.counters.rejected);return Err(FenceError::Context)}
        // Context/surface mismatch does not delete or reuse pending back.
        // Restoring original known current lifetime can allow later poll.
        let current=match self.fence_route(ctx,route,t){Ok(v)=>v,Err(e)=>{inc(&mut g.counters.rejected);if matches!(e,FenceError::Swap(SwapError::Egl(_))){return Err(self.fence_uncertain(g))}return Err(e)}};
        if current!=p.actual{inc(&mut g.counters.rejected);return Err(FenceError::Context)}
        if p.sync.is_null()||gl_ok().is_err(){return Err(self.fence_uncertain(g))}
        inc(&mut g.counters.polls);
        let status=unsafe{glClientWaitSync(p.sync,0,wait_ns)};
        if gl_ok().is_err(){return Err(self.fence_uncertain(g))}
        match classify_wait(status){
            WaitState::Timeout=>{inc(&mut g.counters.timeouts);return Ok(FencePoll::Pending)},
            WaitState::Failure=>return Err(self.fence_uncertain(g)),
            WaitState::Signal=>(),
        }
        // GL_SYNC_GPU_COMMANDS_COMPLETE signaled all preceding commands in
        // creating stream. Delete exact name once; error makes retirement
        // uncertain, never retry/delete again or publish.
        unsafe{glDeleteSync(p.sync)};
        g.pending.as_mut().expect("exact pending").sync=std::ptr::null_mut();
        if gl_ok().is_err(){return Err(self.fence_uncertain(g))}
        if self.fence_route(ctx,route,t)!=Ok(p.actual){return Err(self.fence_uncertain(g))}
        if self.sequence.checked_add(1)!=Some(ticket.sequence)||p.receipt.sequence!=ticket.sequence||p.back!=self.targets.front.map_or(0,|i|1-i){return Err(self.fence_uncertain(g))}
        // CPU-only motion may have advanced scene; discarded signaled work
        // does not advance public front or its sequence. Old complete front
        // still physically retained, current/stale per original receipt.
        let current=ProofKey{owner_id:s.owner_id(),epoch:s.epoch(),frame:s.frame()};
        if p.discard||p.scene!=current||p.receipt.scene_revision!=s.revision(){
            g.pending=None;inc(&mut g.counters.discarded);return Ok(FencePoll::Discarded)
        }
        self.targets.publish(p.back);self.front=Some(p.receipt);self.sequence=ticket.sequence;self.copy_ready=true;
        inc(&mut self.counters.complete);match p.receipt.mode{RenderMode::FloatCache=>inc(&mut self.counters.cache_frames),RenderMode::Diagnostic=>inc(&mut self.counters.diagnostic_frames)}
        g.pending=None;inc(&mut g.counters.completed);Ok(FencePoll::Complete(p.receipt))
    }
}

#[cfg(test)]mod fence_wait_tests{use super::*;#[test]fn wait_codes_never_turn_timeout_or_failure_into_signal(){assert_eq!(classify_wait(ALREADY_SIGNALED),WaitState::Signal);assert_eq!(classify_wait(CONDITION_SATISFIED),WaitState::Signal);assert_eq!(classify_wait(TIMEOUT_EXPIRED),WaitState::Timeout);assert_eq!(classify_wait(WAIT_FAILED),WaitState::Failure);assert_eq!(classify_wait(0),WaitState::Failure);}}
