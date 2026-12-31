// SPDX-License-Identifier: Apache-2.0
//! Exact original scene service split across a single CPU owner and one
//! thread-owned !Send Presenter. No second Game or generated terrain copy.
use crate::{original::{Center,Shift,MoveToken,Phase,OriginalSession,SessionError},
 owner::{Registry,BudgetLimits,HOT_BYTES,WIRE_BYTES},presenter::{Presenter,Surface,RenderBudget,RenderError,RenderMode,Receipt,RenderCounters,Memory,CopyContext,CopyError,CopyTarget,CopyReceipt}};
use crate::adapter::TransitionError;
use std::{ffi::c_void,cell::RefCell,sync::{OnceLock,Mutex,MutexGuard},panic::{catch_unwind,AssertUnwindSafe}};
const OK:i32=0;const DONE:i32=1;const BAD:i32=-1;const STALE_LEASE:i32=-2;const BUSY:i32=-3;const STALE_GL:i32=-4;
const STALE_REV:i32=-5;const PENDING:i32=-6;const STALE_TICKET:i32=-7;const INCOMPLETE:i32=-8;const POSE:i32=-9;
const BUDGET:i32=-10;const GL:i32=-11;const FAULT:i32=-12;const UNCERTAIN:i32=-13;const INTERNAL:i32=-14;const NO_FRONT:i32=-15;
const INFO_LEN:usize=112;
type R<T>=Result<T,i32>;
const PAYLOAD:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
const SMALL:BudgetLimits=BudgetLimits{bytes:18*HOT_BYTES+2*WIRE_BYTES,slots:20,jobs:1};
const V:usize=16384;
const fn rb(profile:i32,w:i32,h:i32)->RenderBudget{RenderBudget{
 vertex_limit:V,proof_scratch_bytes:V*24,diagnostic_scratch_bytes:V*24,diagnostic_old_new_gpu_bytes:2*V*24,
 cache_cpu_bytes:512*1024,cache_gpu_bytes:if profile==1{0}else{2*1024*1024},attachment_bytes:w as usize*h as usize*16,
}}
fn payload(profile:i32)->R<BudgetLimits>{match profile{0|1=>Ok(PAYLOAD),2=>Ok(SMALL),_=>Err(BAD)}}
fn es(e:SessionError)->i32{match e{
 SessionError::Center|SessionError::Delta=>BAD,SessionError::Pending=>PENDING,SessionError::Stale=>STALE_TICKET,SessionError::Incomplete=>INCOMPLETE,SessionError::Revision=>INTERNAL,
 SessionError::Transition(t)=>match t{TransitionError::Pose|TransitionError::Precision|TransitionError::Blocked=>POSE,TransitionError::Pending=>PENDING,TransitionError::Stale=>STALE_TICKET,TransitionError::Incomplete=>INCOMPLETE,TransitionError::Budget(_)=>BUDGET,_=>INTERNAL},
}}
fn eg(e:RenderError)->i32{match e{RenderError::Bounds|RenderError::Allocation|RenderError::Mesh=>BUDGET,RenderError::Context=>STALE_GL,RenderError::Closed=>STALE_LEASE,RenderError::Gl=>GL,RenderError::Fault=>FAULT,RenderError::RetirementUncertain=>UNCERTAIN,RenderError::Overflow=>INTERNAL}}
static REG:OnceLock<R<Registry>>=OnceLock::new();
fn registry()->R<&'static Registry>{REG.get_or_init(||{let mut lines=crate::adapter::ORIGINAL.to_vec();lines.push(crate::materials::UNSUPPORTED);Registry::new(&lines).map_err(|_|INTERNAL)}).as_ref().map_err(|e|*e)}
#[derive(Clone,Copy)]struct Pending{serial:i64,actual:MoveToken,target:Center}
#[derive(Clone,Copy)]struct CopyInfo{serial:i64,attachment:usize,traffic:usize,receipt:Option<CopyReceipt>}
struct Active{
 lease:i64,profile:i32,cpu:OriginalSession<'static>,pending:Option<Pending>,next_ticket:i64,
 active_g:i64,last_g:i64,surface:Option<Surface>,front:Option<Receipt>,
 counters:RenderCounters,memory:Memory,fault:i32,copy:Option<CopyInfo>,next_copy_target:i64,copy_ready:bool,
}
struct State{next:i64,active:Option<Active>}
static STATE:Mutex<State>=Mutex::new(State{next:1,active:None});
fn lock()->R<MutexGuard<'static,State>>{STATE.lock().map_err(|_|INTERNAL)}
fn active(state:&mut State,id:i64)->R<&mut Active>{
 if id<=0{return Err(STALE_LEASE)}state.active.as_mut().filter(|a|a.lease==id).ok_or(STALE_LEASE)
}
type Egl=(usize,usize);
unsafe extern "C"{fn eglGetCurrentDisplay()->*mut c_void;fn eglGetCurrentContext()->*mut c_void;}
fn current()->Option<Egl>{let(d,c)=unsafe{(eglGetCurrentDisplay()as usize,eglGetCurrentContext()as usize)};if d==0||c==0{None}else{Some((d,c))}}
struct Gl{lease:i64,g:i64,egl:Egl,presenter:Option<Presenter>,uncertain:bool,copy_context:Option<CopyContext>,copy_target:Option<CopyTarget>}
thread_local!{static G:RefCell<Option<Gl>>=const{RefCell::new(None)}}
fn with_gl<T>(a:&mut Active,g:i64,f:impl FnOnce(&mut Active,&mut Gl)->R<T>)->R<T>{
 if g<=0||a.active_g!=g{return Err(STALE_GL)}
 let egl=current().ok_or(STALE_GL)?;
 G.try_with(|tls|{let mut slot=tls.try_borrow_mut().map_err(|_|STALE_GL)?;let gl=slot.as_mut().filter(|x|x.lease==a.lease&&x.g==g&&x.egl==egl).ok_or(STALE_GL)?;f(a,gl)}).map_err(|_|STALE_GL)?
}
fn present(gl:&mut Gl)->R<&mut Presenter>{if gl.uncertain{return Err(UNCERTAIN)}gl.presenter.as_mut().ok_or(UNCERTAIN)}
fn snapshot_front(a:&mut Active,p:&Presenter){
 a.front=p.front_status(&a.cpu).map(|f|f.receipt);
 a.memory=p.memory();a.counters=p.counters();
}
fn open(seed:i32,center:Center,feet:[f32;3],profile:i32)->R<i64>{
 let budget=payload(profile)?;
 if !feet.iter().all(|v|v.is_finite()){return Err(BAD)}
 let mut state=lock()?;if state.active.is_some(){return Err(BUSY)}
 let lease=state.next;let next=lease.checked_add(1).ok_or(INTERNAL)?;
 let cpu=OriginalSession::new(registry()?,seed as u32,center,feet,budget).map_err(es)?;
 state.active=Some(Active{lease,profile,cpu,pending:None,next_ticket:1,active_g:0,last_g:0,surface:None,front:None,counters:RenderCounters::default(),memory:Memory::default(),fault:0,copy:None,next_copy_target:1,copy_ready:false});
 state.next=next;Ok(lease)
}
fn create(s:i64,g:i64,w:i32,h:i32)->R<()>{
 if !(1..=512).contains(&w)||!(1..=512).contains(&h)||g<=0{return Err(BAD)}
 let reg=registry()?;let mut state=lock()?;let a=active(&mut state,s)?;
 if a.active_g!=0||g<=a.last_g{return Err(STALE_GL)}
 let egl=current().ok_or(STALE_GL)?;let surface=Surface{width:w,height:h};
 G.try_with(|tls|{
  let mut slot=tls.try_borrow_mut().map_err(|_|STALE_GL)?;
  // Only after previous generation was explicitly retired; stale local
  // objects are dropped (no GL delete) if prior proven context loss.
  // Explicit copy context lifetime token binds exactly once during
  // original presenter construction. No target allocated automatically.
  let result=(||{
      let ctx=CopyContext::new().map_err(|_|UNCERTAIN)?;
      let mut p=Presenter::new(reg,surface,rb(a.profile,w,h)).map_err(|_|UNCERTAIN)?;
      p.bind_copy_context(&ctx).map_err(|_|UNCERTAIN)?;
      Ok::<_,i32>((p,ctx))
  })();
  a.active_g=g;a.last_g=g;a.surface=Some(surface);a.front=None;a.counters=RenderCounters::default();a.memory=Memory::default();a.copy=None;a.copy_ready=false;
  match result{
   Ok((p,ctx))=>{a.memory=p.memory();a.counters=p.counters();a.fault=0;*slot=Some(Gl{lease:s,g,egl,presenter:Some(p),uncertain:false,copy_context:Some(ctx),copy_target:None});Ok(())},
   // Actual construction reached GL. Even if underlying temporary-name
   // cleanup attempted, do not claim retirement or retry in same context.
   Err(_)=>{a.fault=2;*slot=Some(Gl{lease:s,g,egl,presenter:None,uncertain:true,copy_context:None,copy_target:None});Err(UNCERTAIN)},
  }
 }).map_err(|_|STALE_GL)?
}
fn rev(a:&Active,r:i64)->R<()>{if u64::try_from(r)!=Ok(a.cpu.revision()){Err(STALE_REV)}else{Ok(())}}
fn control(s:i64,g:i64,r:i64,kind:i32,dt:f32,x:f32,z:f32,yaw:f32,pitch:f32)->R<()>{
 if ![dt,x,z,yaw,pitch].iter().all(|v|v.is_finite())||!(0.0..=0.1).contains(&dt)||!(-1.0..=1.0).contains(&x)||!(-1.0..=1.0).contains(&z)||yaw.abs()>std::f32::consts::PI||pitch.abs()>std::f32::consts::PI{return Err(BAD)}
 match kind{0|2 if yaw==0.&&pitch==0.=>{},1 if dt==0.&&x==0.&&z==0.=>{},_=>return Err(BAD)}
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{present(gl)?;rev(a,r)?;
  match kind{0=>a.cpu.step(dt,x,z),1=>a.cpu.look(yaw,pitch),2=>a.cpu.jump(dt,x,z),_=>unreachable!()}.map_err(es)
 })
}
fn begin(s:i64,g:i64,r:i64,shift:Option<Shift>,target:Center,feet:[f32;3])->R<i64>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{
  present(gl)?;rev(a,r)?;if a.pending.is_some(){return Err(PENDING)}
  let serial=a.next_ticket;let next=serial.checked_add(1).ok_or(INTERNAL)?;
  let (actual,target)=match shift{
    Some(d)=>{let c=a.cpu.center();let t=Center{x:c.x.checked_add(d.dx).ok_or(BAD)?,layer:c.layer.checked_add(d.dy).ok_or(BAD)?,z:c.z.checked_add(d.dz).ok_or(BAD)?};(a.cpu.begin_shift(d).map_err(es)?,t)},
    None=>(a.cpu.begin_teleport(target,feet).map_err(es)?,target),
  };
  a.pending=Some(Pending{serial,actual,target});a.next_ticket=next;Ok(serial)
 })
}
fn ticket(a:&Active,t:i64)->R<MoveToken>{a.pending.filter(|p|p.serial==t&&t>0).map(|p|p.actual).ok_or(STALE_TICKET)}
fn stage(s:i64,g:i64,t:i64)->R<i32>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{present(gl)?;let t=ticket(a,t)?;a.cpu.stage_next(t).map(|v|if v{OK}else{DONE}).map_err(es)})
}
fn commit(s:i64,g:i64,t:i64)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{present(gl)?;let t=ticket(a,t)?;a.cpu.commit(t).map_err(es)?;a.pending=None;Ok(())})
}
fn cancel(s:i64,g:i64,t:i64)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 // Explicit cancel even while paused or faulted, never implicit commit/
 // world replacement. Only exact current owner or known retired g=0.
 let f=|a:&mut Active|{let t=ticket(a,t)?;a.cpu.cancel(t).map_err(es)?;a.pending=None;Ok(())};
 if g==0&&a.active_g==0{return f(a)}
 with_gl(a,g,|a,_|f(a))
}
fn teleport_current(s:i64,g:i64,r:i64,feet:[f32;3])->R<()>{
 if !feet.iter().all(|v|v.is_finite()){return Err(BAD)}
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{present(gl)?;rev(a,r)?;a.cpu.teleport_current(feet).map_err(es)})
}
fn draw(s:i64,g:i64,r:i64)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{
  rev(a,r)?;let p=present(gl)?;
  a.copy_ready=false;let result=p.draw(&a.cpu);
  snapshot_front(a,p);a.fault=if p.faulted(){1}else{0};
  match result{
   Ok(receipt)=>{if a.front!=Some(receipt)||receipt.scene_revision!=a.cpu.revision()||receipt.owner_epoch!=a.cpu.epoch()||receipt.owner_id!=a.cpu.owner_id(){a.front=None;a.copy_ready=false;a.fault=2;gl.uncertain=true;return Err(UNCERTAIN)}a.copy_ready=true;Ok(())},
   Err(e)=>{if e==RenderError::RetirementUncertain{a.fault=2;gl.uncertain=true}Err(eg(e))}
  }
 })
}
fn reset(s:i64,g:i64)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{
  let p=present(gl)?;a.copy_ready=false;let result=p.reset_renderer();snapshot_front(a,p);
  match result{Ok(())=>{a.fault=0;Ok(())},Err(e)=>{if e==RenderError::RetirementUncertain{a.fault=2;gl.uncertain=true}Err(eg(e))}}
 })
}
fn ec(e:CopyError)->i32{match e{
 CopyError::Context=>STALE_GL,CopyError::Closed=>STALE_LEASE,CopyError::Fault=>FAULT,CopyError::NoFront=>NO_FRONT,
 CopyError::Stale=>STALE_REV,CopyError::Target=>STALE_TICKET,CopyError::Size=>BAD,CopyError::Budget=>BUDGET,
 CopyError::SourceAttachment|CopyError::TargetAttachment|CopyError::Gl=>UNCERTAIN,CopyError::Overflow=>INTERNAL,
}}
fn copy_fault(a:&mut Active,gl:&mut Gl){a.fault=2;a.copy_ready=false;if let Some(c)=a.copy.as_mut(){c.receipt=None;}gl.uncertain=true;}
fn create_copy(s:i64,g:i64,w:i32,h:i32,bytes:i64)->R<i64>{
 let size=Surface{width:w,height:h};
 if !(1..=512).contains(&w)||!(1..=512).contains(&h){return Err(BAD)}
 let need=w as usize*h as usize*8;
 let budget=usize::try_from(bytes).map_err(|_|BAD)?;
 if budget<need||budget>512*512*8{return Err(BUDGET)}
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{
  if a.surface!=Some(size){return Err(BAD)}
  if gl.uncertain{return Err(UNCERTAIN)}
  if gl.copy_target.is_some()||a.copy.is_some(){return Err(BUSY)}
  let serial=a.next_copy_target;let next=serial.checked_add(1).ok_or(INTERNAL)?;
  let(ctx,p)=(gl.copy_context.as_ref().ok_or(INTERNAL)?,gl.presenter.as_mut().ok_or(INTERNAL)?);
  match p.new_copy_target(ctx,size,budget){
    Ok(t)=>{let m=t.memory();a.copy=Some(CopyInfo{serial,attachment:m.attachment_logical_bytes,traffic:m.copy_logical_read_write_bytes,receipt:None});gl.copy_target=Some(t);a.next_copy_target=next;Ok(serial)},
    Err(e)=>{snapshot_front(a,p);if matches!(e,CopyError::Gl|CopyError::TargetAttachment|CopyError::SourceAttachment){copy_fault(a,gl);}Err(ec(e))}
  }
 })
}
fn copy_current(s:i64,g:i64,r:i64,sequence:i64,target:i64)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{
  rev(a,r)?;if gl.uncertain{return Err(UNCERTAIN)}
  let m=a.copy.filter(|m|m.serial==target&&target>0).ok_or(STALE_TICKET)?;
  let f=a.front.ok_or(NO_FRONT)?;if u64::try_from(sequence)!=Ok(f.sequence)||f.scene_revision!=a.cpu.revision()||f.owner_epoch!=a.cpu.epoch()||f.owner_id!=a.cpu.owner_id(){return Err(STALE_REV)}
  if !a.copy_ready{return Err(NO_FRONT)}
  let(ctx,p,t)=(gl.copy_context.as_ref().ok_or(INTERNAL)?,gl.presenter.as_mut().ok_or(INTERNAL)?,gl.copy_target.as_mut().ok_or(INTERNAL)?);
  let front=p.front_copy_token(ctx,&a.cpu).map_err(ec)?;
  match p.copy_front(ctx,&a.cpu,front,t,t.token()){
    Ok(receipt)=>{
      let seq=m.receipt.map_or(Some(1),|old|old.target_copy_sequence.checked_add(1));
      if receipt.source!=f||Some(receipt.surface)!=a.surface||receipt.target_id==0||
         m.receipt.is_some_and(|old|old.target_id!=receipt.target_id)||Some(receipt.target_copy_sequence)!=seq||
         receipt.attachment_logical_bytes!=m.attachment||receipt.copy_logical_read_write_bytes!=m.traffic{
        copy_fault(a,gl);return Err(UNCERTAIN)
      }
      a.copy.as_mut().ok_or(INTERNAL)?.receipt=Some(receipt);Ok(())
    },
    Err(e)=>{snapshot_front(a,p);if e==CopyError::SourceAttachment{a.front=None;}if matches!(e,CopyError::Gl|CopyError::SourceAttachment|CopyError::TargetAttachment){copy_fault(a,gl);}Err(ec(e))}
  }
 })
}
fn close_copy(s:i64,g:i64,target:i64)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{
  if gl.uncertain{return Err(UNCERTAIN)}
  if !a.copy.is_some_and(|m|m.serial==target&&target>0){return Err(STALE_TICKET)}
  let(ctx,t)=(gl.copy_context.as_ref().ok_or(INTERNAL)?,gl.copy_target.as_mut().ok_or(INTERNAL)?);
  if t.close(ctx,t.token()).is_err(){copy_fault(a,gl);return Err(UNCERTAIN)}
  gl.copy_target=None;a.copy=None;Ok(())
 })
}
fn retire_cpu_gl(a:&mut Active){a.active_g=0;a.surface=None;a.front=None;a.counters=RenderCounters::default();a.memory=Memory::default();a.fault=0;a.copy=None;a.copy_ready=false;}
fn release(s:i64,g:i64)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{
  if gl.uncertain{return Err(UNCERTAIN)}
  a.copy_ready=false;
  if let Some(t)=gl.copy_target.as_mut(){
    let ctx=gl.copy_context.as_ref().ok_or(INTERNAL)?;
    if t.close(ctx,t.token()).is_err(){copy_fault(a,gl);return Err(UNCERTAIN)}
    gl.copy_target=None;a.copy=None;
  }
  let p=present(gl)?;let result=p.close();
  if let Err(e)=result{snapshot_front(a,p);if e==RenderError::RetirementUncertain{a.fault=2;gl.uncertain=true}return Err(eg(e))}
  retire_cpu_gl(a);Ok(())
 })?;
 G.try_with(|tls|{let mut slot=tls.try_borrow_mut().map_err(|_|STALE_GL)?;*slot=None;Ok(())}).map_err(|_|STALE_GL)?
}
fn context_lost(s:i64,g:i64)->R<()>{
 // Trusted *actual* EGL teardown event from internal owner. Cannot infer
 // another thread's actual context disappearance from opaque handles.
 // Reject still-current local owner. No cleanup GL commands issued.
 let mut state=lock()?;let a=active(&mut state,s)?;
 if g<=0||a.active_g!=g{return Err(STALE_GL)}
 G.try_with(|tls|{
  let mut slot=tls.try_borrow_mut().map_err(|_|STALE_GL)?;
  if slot.as_ref().is_some_and(|gl|gl.lease==s&&gl.g==g){
    if slot.as_ref().is_some_and(|gl|current()==Some(gl.egl)){return Err(STALE_GL)}
    *slot=None;
  }
  Ok(())
 }).map_err(|_|STALE_GL)??;
 retire_cpu_gl(a);Ok(())
}
fn close(s:i64,r:i64)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 rev(a,r)?;if a.active_g!=0{return Err(STALE_GL)}if a.pending.is_some()||a.cpu.phase()!=Phase::Ready{return Err(PENDING)}
 state.active=None;Ok(())
}
fn q(v:u64)->R<i64>{i64::try_from(v).map_err(|_|INTERNAL)}
fn ct(v:u64)->i64{v.min(i64::MAX as u64)as i64}
fn info(s:i64)->R<[i64;INFO_LEN]>{
 let mut state=lock()?;let a=active(&mut state,s)?;let cpu=&a.cpu;let c=cpu.center();
 let (phase,staged,total)=match cpu.phase(){Phase::Ready=>(0,0,0),Phase::Pending{staged,total}=>(1,staged as i64,total as i64)};
 if (phase==0)!=a.pending.is_none(){return Err(INTERNAL)}
 let mut v=[0;INFO_LEN];
 v[..16].copy_from_slice(&[1,s,a.active_g,a.last_g,q(cpu.owner_id())?,q(cpu.epoch())?,q(cpu.revision())?,phase,staged,total,a.pending.map_or(0,|p|p.serial),c.x.into(),c.layer.into(),c.z.into(),1,2]);
 let anchor=cpu.local_frame().anchor();for i in 0..3{v[16+i]=anchor[i].into();v[19+i]=cpu.global_position()[i].to_bits()as i64;}
 for(i,f)in cpu.pose().iter().enumerate(){v[22+i]=i64::from(f.to_bits());}
 if let Some(p)=a.pending{v[28..31].copy_from_slice(&[p.target.x.into(),p.target.layer.into(),p.target.z.into()]);}
 v[31]=a.profile.into();let b=cpu.budget();let o=cpu.owner_memory();
 v[32..41].copy_from_slice(&[b.current_bytes as i64,b.current_slots as i64,b.current_jobs as i64,b.peak_bytes as i64,b.peak_slots as i64,b.peak_jobs as i64,b.limits.bytes as i64,b.limits.slots as i64,b.limits.jobs as i64]);
 v[41..50].copy_from_slice(&[o.resident_payloads as i64,o.staged_payloads as i64,o.resident_bytes as i64,o.staged_bytes as i64,o.peak_retained_bytes as i64,o.peak_reserved_payloads as i64,o.peak_reserved_bytes as i64,o.metadata_bytes as i64,o.peak_metadata_bytes as i64]);
 if let Some(sf)=a.surface{v[50]=sf.width.into();v[51]=sf.height.into();v[52]=a.profile.into();}v[53]=a.fault.into();
 if let Some(f)=a.front{v[54..66].copy_from_slice(&[1,i64::from(f.owner_id==cpu.owner_id()&&f.owner_epoch==cpu.epoch()&&f.scene_revision==cpu.revision()),q(f.sequence)?,q(f.owner_id)?,q(f.owner_epoch)?,q(f.scene_revision)?,match f.mode{RenderMode::FloatCache=>1,RenderMode::Diagnostic=>2},f.sections as i64,f.draws as i64,f.hits as i64,f.rebuilds as i64,f.upload_bytes as i64]);}
 let r=a.counters;v[66..73].copy_from_slice(&[ct(r.attempts),ct(r.complete),ct(r.failed),ct(r.proofs),ct(r.cache_frames),ct(r.diagnostic_frames),ct(r.switches)]);
 let m=a.memory;v[73..83].copy_from_slice(&[m.attachment_logical_bytes as i64,m.proof_scratch_peak as i64,m.proof_inline_metadata as i64,m.renderer_cpu_named as i64,m.renderer_logical_gpu_live as i64,m.renderer_logical_gpu_peak as i64,m.cache_cpu_peak as i64,m.cache_gpu_peak as i64,m.diagnostic_scratch_peak as i64,m.diagnostic_gpu_peak as i64]);
 let c=cpu.counters();v[83..93].copy_from_slice(&[ct(c.steps),ct(c.look_requests),ct(c.jump_requests),ct(c.begin_requests),ct(c.begun),ct(c.staged),ct(c.commits),ct(c.cancels),ct(c.local_teleports),ct(c.refusals)]);
 if let Some(m)=a.copy{
  v[96..100].copy_from_slice(&[1,m.serial,m.attachment as i64,m.traffic as i64]);
  if let Some(rc)=m.receipt{
   let f=rc.source;
   let current=a.copy_ready&&a.front==Some(f)&&f.owner_id==cpu.owner_id()&&f.owner_epoch==cpu.epoch()&&f.scene_revision==cpu.revision();
   v[100..108].copy_from_slice(&[1,i64::from(current),q(f.sequence)?,q(f.owner_epoch)?,q(f.scene_revision)?,q(rc.target_id)?,q(rc.target_copy_sequence)?,q(f.owner_id)?]);
  }
 }
 v[108]=i64::from(a.copy_ready&&a.front.is_some_and(|f|f.owner_id==cpu.owner_id()&&f.owner_epoch==cpu.epoch()&&f.scene_revision==cpu.revision()));
 Ok(v)
}
fn status(f:impl FnOnce()->R<()>)->i32{match catch_unwind(AssertUnwindSafe(f)){Ok(Ok(()))=>OK,Ok(Err(e))=>e,Err(_)=>INTERNAL}}
fn scalar(f:impl FnOnce()->R<i64>)->i64{match catch_unwind(AssertUnwindSafe(f)){Ok(Ok(v))=>v,Ok(Err(e))=>e.into(),Err(_)=>INTERNAL.into()}}
#[unsafe(no_mangle)]pub extern "C" fn scene3_open(seed:i32,x:i32,y:i32,z:i32,fx:f32,fy:f32,fz:f32,profile:i32)->i64{scalar(||open(seed,Center{x,layer:y,z},[fx,fy,fz],profile))}
#[unsafe(no_mangle)]pub extern "C" fn scene3_create(s:i64,g:i64,w:i32,h:i32)->i32{status(||create(s,g,w,h))}
#[unsafe(no_mangle)]pub extern "C" fn scene3_control(s:i64,g:i64,r:i64,k:i32,dt:f32,x:f32,z:f32,yaw:f32,pitch:f32)->i32{status(||control(s,g,r,k,dt,x,z,yaw,pitch))}
#[unsafe(no_mangle)]pub extern "C" fn scene3_begin_shift(s:i64,g:i64,r:i64,x:i32,y:i32,z:i32)->i64{scalar(||begin(s,g,r,Some(Shift{dx:x,dy:y,dz:z}),Center{x:0,layer:0,z:0},[0.;3]))}
#[unsafe(no_mangle)]pub extern "C" fn scene3_begin_teleport(s:i64,g:i64,r:i64,x:i32,y:i32,z:i32,fx:f32,fy:f32,fz:f32)->i64{if ![fx,fy,fz].iter().all(|v|v.is_finite()){return BAD.into()}scalar(||begin(s,g,r,None,Center{x,layer:y,z},[fx,fy,fz]))}
#[unsafe(no_mangle)]pub extern "C" fn scene3_stage(s:i64,g:i64,t:i64)->i32{match catch_unwind(AssertUnwindSafe(||stage(s,g,t))){Ok(Ok(v))=>v,Ok(Err(e))=>e,Err(_)=>INTERNAL}}
#[unsafe(no_mangle)]pub extern "C" fn scene3_commit(s:i64,g:i64,t:i64)->i32{status(||commit(s,g,t))}
#[unsafe(no_mangle)]pub extern "C" fn scene3_cancel(s:i64,g:i64,t:i64)->i32{status(||cancel(s,g,t))}
#[unsafe(no_mangle)]pub extern "C" fn scene3_teleport_current(s:i64,g:i64,r:i64,x:f32,y:f32,z:f32)->i32{status(||teleport_current(s,g,r,[x,y,z]))}
#[unsafe(no_mangle)]pub extern "C" fn scene3_draw(s:i64,g:i64,r:i64)->i32{status(||draw(s,g,r))}
#[unsafe(no_mangle)]pub extern "C" fn scene3_reset(s:i64,g:i64)->i32{status(||reset(s,g))}
#[unsafe(no_mangle)]pub extern "C" fn scene3_release(s:i64,g:i64)->i32{status(||release(s,g))}
#[unsafe(no_mangle)]pub extern "C" fn scene3_context_lost(s:i64,g:i64)->i32{status(||context_lost(s,g))}
#[unsafe(no_mangle)]pub extern "C" fn scene3_close(s:i64,r:i64)->i32{status(||close(s,r))}
#[unsafe(no_mangle)]pub unsafe extern "C" fn scene3_info(s:i64,d:*mut i64,n:usize)->i32{if d.is_null()||n!=INFO_LEN{return BAD}status(||{let v=info(s)?;unsafe{std::ptr::copy_nonoverlapping(v.as_ptr(),d,n)};Ok(())})}
#[unsafe(no_mangle)]pub extern "C" fn scene3_copy_target_create(s:i64,g:i64,w:i32,h:i32,bytes:i64)->i64{scalar(||create_copy(s,g,w,h,bytes))}
#[unsafe(no_mangle)]pub extern "C" fn scene3_copy_current(s:i64,g:i64,r:i64,sequence:i64,target:i64)->i32{status(||copy_current(s,g,r,sequence,target))}
#[unsafe(no_mangle)]pub extern "C" fn scene3_copy_target_close(s:i64,g:i64,target:i64)->i32{status(||close_copy(s,g,target))}
#[cfg(service_fault)]
#[unsafe(no_mangle)]pub extern "C" fn scene3_test_inject(s:i64,g:i64,kind:i32)->i32{status(||{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|_,gl|{let p=present(gl)?;match kind{1=>p.inject_gl_error_next(),2=>p.inject_gl_error_during_draw(),3=>p.inject_copy_error(),_=>return Err(BAD)}Ok(())})
})}
#[cfg(service_fault)]
#[unsafe(no_mangle)]pub unsafe extern "C" fn scene3_test_snapshot(s:i64,g:i64,reference:i32,dst:*mut u8,n:usize)->i32{
 if dst.is_null()||n!=160*120*8||!(0..=2).contains(&reference){return BAD}
 status(||{
  let mut state=lock()?;let a=active(&mut state,s)?;
  with_gl(a,g,|a,gl|{
   if a.surface!=Some(Surface{width:160,height:120}){return Err(BAD)}
   let p=gl.presenter.as_ref().ok_or(NO_FRONT)?;
   let handles=if reference==2{
     if a.copy.and_then(|c|c.receipt).is_none(){return Err(NO_FRONT)}
     gl.copy_target.as_ref().ok_or(NO_FRONT)?.copy_handles()
   }else{p.front_handles().ok_or(NO_FRONT)?};
   let bytes=crate::host_oracle::snapshot(&a.cpu,handles,reference==1);
   unsafe{std::ptr::copy_nonoverlapping(bytes.as_ptr(),dst,n)};Ok(())
  })
 })
}
#[cfg(service_fault)]
#[unsafe(no_mangle)]pub extern "C" fn scene3_test_corrupt(s:i64,g:i64,t:i64)->i32{status(||{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{present(gl)?;let t=ticket(a,t)?;a.cpu.corrupt_stage_for_test(t).map_err(es)})
})}
