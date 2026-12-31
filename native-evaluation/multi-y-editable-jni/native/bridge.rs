// SPDX-License-Identifier: Apache-2.0
//! One durable CPU lease, explicit actual EGL owner/route and one-time
//! accepted-frame authority. A pbuffer swap is NOT physical display proof.
use crate::{original::{Center,Shift,MoveToken,Phase,SessionError,EditSceneError},
 adapter::{TransitionError,EditError,EditReceipt},durable::{Durable,Error as DError,Block,Info as DInfo,Reconcile,SaveReceipt},
 owner::{Registry,BudgetLimits,BudgetError,OwnerError,HOT_BYTES,WIRE_BYTES},store::{Error as StoreError,Status},
 presenter::{Presenter,Surface,RenderBudget,RenderError,RenderMode,Receipt,RenderCounters,Memory,CopyContext,CopyError,DefaultSurface,SwapCounters,SwapError,SwapReceipt}};
use std::{cell::RefCell,ffi::c_void,fs::{File,OpenOptions},path::{Path,Component},os::unix::fs::OpenOptionsExt,sync::{OnceLock,Mutex,MutexGuard},panic::{catch_unwind,AssertUnwindSafe}};
pub(crate) const OK:i32=0;pub(crate) const DONE:i32=1;pub(crate) const BAD:i32=-1;const STALE_LEASE:i32=-2;const BUSY:i32=-3;const STALE_GL:i32=-4;
const STALE:i32=-5;const PENDING:i32=-6;const TICKET:i32=-7;const INCOMPLETE:i32=-8;const POSE:i32=-9;
const BUDGET:i32=-10;const GL:i32=-11;const FAULT:i32=-12;const UNCERTAIN:i32=-13;pub(crate) const INTERNAL:i32=-14;const NO_FRONT:i32=-15;
const NO_SURFACE:i32=-16;const CONFIG:i32=-17;const DIRTY:i32=-18;const BLOCKED:i32=-19;const STORE_RECOVERY:i32=-20;const STORE_IO:i32=-21;const CONFIRM:i32=-22;const STORE_EMPTY:i32=-23;const STORE_EXISTS:i32=-24;const CLOSE_READY:i32=-25;
pub(crate) const INFO_LEN:usize=224;
type R<T>=Result<T,i32>;
const WORLD:[u8;16]=*b"OpenCore-SWD2-3D";
const PAYLOAD:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
const SMALL:BudgetLimits=BudgetLimits{bytes:18*HOT_BYTES+2*WIRE_BYTES,slots:20,jobs:1};
const V:usize=16384;
fn payload(profile:i32)->R<BudgetLimits>{match profile{0|1=>Ok(PAYLOAD),2=>Ok(SMALL),_=>Err(BAD)}}
fn rb(profile:i32,w:i32,h:i32)->RenderBudget{RenderBudget{vertex_limit:V,proof_scratch_bytes:V*24,diagnostic_scratch_bytes:V*24,diagnostic_old_new_gpu_bytes:2*V*24,cache_cpu_bytes:512*1024,cache_gpu_bytes:if profile==1{0}else{2*1024*1024},attachment_bytes:w as usize*h as usize*16}}
static REG:OnceLock<R<Registry>>=OnceLock::new();
fn registry()->R<&'static Registry>{REG.get_or_init(||{let mut lines=crate::adapter::ORIGINAL.to_vec();lines.push(crate::materials::UNSUPPORTED);Registry::new(&lines).map_err(|_|INTERNAL)}).as_ref().map_err(|e|*e)}
fn budget(e:BudgetError)->i32{match e{
 BudgetError::Budget|BudgetError::Allocation|BudgetError::Owner(OwnerError::Budget|OwnerError::Allocation|OwnerError::Planner(crate::owner::Error::Budget|crate::owner::Error::Allocation))=>BUDGET,
 BudgetError::Owner(OwnerError::Planner(crate::owner::Error::Bounds|crate::owner::Error::NoChange))=>BAD,
 BudgetError::Owner(OwnerError::Planner(crate::owner::Error::Dirty))=>DIRTY,
 BudgetError::Owner(OwnerError::Planner(crate::owner::Error::Pinned))=>BUSY,
 BudgetError::Owner(OwnerError::Stale|OwnerError::Planner(crate::owner::Error::Stale))|BudgetError::ForeignJob=>TICKET,
 BudgetError::Owner(OwnerError::Incomplete)=>INCOMPLETE,
 _=>INTERNAL,
}}
fn es(e:SessionError)->i32{match e{
 SessionError::Center|SessionError::Delta=>BAD,SessionError::Pending=>PENDING,SessionError::Stale=>TICKET,SessionError::Incomplete=>INCOMPLETE,SessionError::Revision=>INTERNAL,
 SessionError::Transition(t)=>match t{TransitionError::Pose|TransitionError::Precision|TransitionError::Blocked=>POSE,TransitionError::Pending=>PENDING,TransitionError::Stale=>TICKET,TransitionError::Incomplete=>INCOMPLETE,TransitionError::Budget(b)=>budget(b),_=>INTERNAL},
}}
fn edelta(e:crate::delta::Error)->i32{use crate::delta::Error::*;match e{Stale=>STALE,Budget|Allocation=>BUDGET,Bounds|State=>BAD,Identity|Format|Crc|Order|Base=>STORE_RECOVERY,Revision=>INTERNAL}}
fn ee(e:EditError)->i32{match e{EditError::Pending=>PENDING,EditError::Dirty=>DIRTY,EditError::Stale=>STALE,EditError::Material=>BAD,EditError::Barrier=>POSE,EditError::Delta(e)=>edelta(e),EditError::Budget(e)=>budget(e),_=>INTERNAL}}
fn estr(e:StoreError)->i32{match e{
 StoreError::NotReady(Status::Empty)=>STORE_EMPTY,StoreError::NotReady(Status::Ready)|StoreError::Busy=>STORE_EXISTS,
 StoreError::NotReady(Status::RecoveryRequired|Status::Incompatible|Status::Corrupt)|StoreError::InvalidBytes(_)=>STORE_RECOVERY,
 StoreError::Indeterminate(..)=>BLOCKED,StoreError::Conflict|StoreError::Revision=>STALE,_=>STORE_IO,
}}
fn de(e:DError)->i32{match e{
 DError::Scene(e)=>es(e),DError::Edit(e)=>match e{EditSceneError::Scene(e)=>es(e),EditSceneError::Delta(e)=>edelta(e),EditSceneError::Edit(e)=>ee(e)},
 DError::Delta(e)=>edelta(e),DError::Adapter(crate::filesdir::AdapterError::Store(e))=>estr(e),DError::Adapter(_)=>STORE_IO,DError::Store(e)=>estr(e),DError::Stale=>STALE,DError::Busy=>PENDING,DError::Blocked=>BLOCKED,DError::Readback=>STORE_RECOVERY,DError::Confirm=>CONFIRM,DError::Invariant=>INTERNAL,
}}
fn eg(e:RenderError)->i32{match e{RenderError::Bounds|RenderError::Allocation|RenderError::Mesh=>BUDGET,RenderError::Context=>STALE_GL,RenderError::Closed=>STALE_LEASE,RenderError::Gl=>GL,RenderError::Fault=>FAULT,RenderError::RetirementUncertain=>UNCERTAIN,RenderError::Overflow=>INTERNAL}}
fn ec(e:CopyError)->i32{match e{CopyError::Context=>STALE_GL,CopyError::Closed=>STALE_LEASE,CopyError::Fault=>FAULT,CopyError::NoFront=>NO_FRONT,CopyError::Stale=>STALE,CopyError::Target=>TICKET,CopyError::Size=>BAD,CopyError::Budget=>BUDGET,CopyError::SourceAttachment|CopyError::TargetAttachment|CopyError::Gl=>UNCERTAIN,CopyError::Overflow=>INTERNAL}}
fn se(e:SwapError)->i32{match e{SwapError::Copy(e)=>ec(e),SwapError::Surface|SwapError::Retired=>NO_SURFACE,SwapError::Config=>CONFIG,SwapError::Size=>BAD,SwapError::Fault=>FAULT,SwapError::Gl|SwapError::Egl(_)=>UNCERTAIN,SwapError::Overflow=>INTERNAL}}
fn ambiguous(e:SwapError)->bool{matches!(e,SwapError::Gl|SwapError::Egl(_)|SwapError::Copy(CopyError::Gl|CopyError::SourceAttachment|CopyError::TargetAttachment))}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct Horizon{scene:u64,live:u64,op:u64,selection:i64,material:u8}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct Draw{receipt:Receipt,h:Horizon}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct Auth{draw:Draw,g:i64,route:i64,swap:u64}
#[derive(Clone,Copy)]struct Pending{serial:i64,t:MoveToken,target:Center}
#[derive(Clone,Copy)]struct Route{serial:i64,size:Surface,config:i32,counters:SwapCounters,last:Option<SwapReceipt>,attempted_front:u64}
#[derive(Clone,Copy)]struct Attempt{serial:i64,action:i32,result:i32,auth:Auth,after_scene:u64,after_live:u64,receipt:Option<EditReceipt>}
#[derive(Clone,Copy)]struct Consent{serial:i64,h:Horizon,epoch:u64,saved:u64,block:Option<Block>,owner:u64}
#[derive(Clone,Copy)]struct Disk{kind:i32,before:Horizon,result:i32,after_op:u64,after_saved:u64,receipt:Option<SaveReceipt>}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct CloseRejection{serial:i64,h:Horizon,epoch:u64,owner:u64,digest:[u8;32],error:DError,code:i32}
#[derive(Clone,Copy)]struct RecoverConsent{serial:i64,rejection:CloseRejection}
struct Active{
 lease:i64,seed:i32,profile:i32,game:Durable<'static>,pending:Option<Pending>,next_ticket:i64,
 active_g:i64,last_g:i64,surface:Option<Surface>,front:Option<Receipt>,draw:Option<Draw>,auth:Option<Auth>,
 counters:RenderCounters,memory:Memory,fault:i32,route:Option<Route>,next_route:i64,
 selected:u8,selection:i64,attempts:i64,last_attempt:Option<Attempt>,consent:Option<Consent>,next_consent:i64,last_disk:Option<Disk>,close_rejection:Option<CloseRejection>,next_rejection:i64,recovery_consent:Option<RecoverConsent>,
}
struct State{next:i64,active:Option<Active>}
static STATE:Mutex<State>=Mutex::new(State{next:1,active:None});
fn lock()->R<MutexGuard<'static,State>>{STATE.lock().map_err(|_|INTERNAL)}
fn active(s:&mut State,id:i64)->R<&mut Active>{if id<=0{return Err(STALE_LEASE)}s.active.as_mut().filter(|a|a.lease==id).ok_or(STALE_LEASE)}
type Egl=(usize,usize);
unsafe extern "C"{fn eglGetCurrentDisplay()->*mut c_void;fn eglGetCurrentContext()->*mut c_void;fn eglGetError()->i32;}
fn current()->Option<Egl>{let(d,c)=unsafe{(eglGetCurrentDisplay()as usize,eglGetCurrentContext()as usize)};if d==0||c==0{None}else{Some((d,c))}}
struct Gl{lease:i64,g:i64,egl:Egl,p:Option<Presenter>,ctx:Option<CopyContext>,route:Option<DefaultSurface>,uncertain:bool}
thread_local!{static G:RefCell<Option<Gl>>=const{RefCell::new(None)}}
fn with_gl<T>(a:&mut Active,g:i64,f:impl FnOnce(&mut Active,&mut Gl)->R<T>)->R<T>{
 if g<=0||a.active_g!=g{return Err(STALE_GL)}
 let egl=current().ok_or(STALE_GL)?;
 G.try_with(|t|{let mut slot=t.try_borrow_mut().map_err(|_|STALE_GL)?;let gl=slot.as_mut().filter(|x|x.lease==a.lease&&x.g==g&&x.egl==egl).ok_or(STALE_GL)?;f(a,gl)}).map_err(|_|STALE_GL)?
}
/// EGL state is thread-local; some drivers erase a prior error on a
/// successful getter. Verify local TLS/lease/scalar authority first, then
/// capture the entry error BEFORE any actual EGL getter. Only after the
/// exact actual owning context is proven may an error latch retirement.
/// Same-thread foreign actual context still refuses without CPU mutation.
fn with_gl_entry<P,T>(a:&mut Active,g:i64,pre:impl FnOnce(&Active)->R<P>,f:impl FnOnce(&mut Active,&mut Gl,P)->R<T>)->R<T>{
 if g<=0||a.active_g!=g{return Err(STALE_GL)}
 G.try_with(|t|{
  let mut slot=t.try_borrow_mut().map_err(|_|STALE_GL)?;
  let gl=slot.as_mut().filter(|x|x.lease==a.lease&&x.g==g).ok_or(STALE_GL)?;
  if gl.uncertain{return Err(UNCERTAIN)}
  let pre=pre(a)?;
  let entry=unsafe{eglGetError()};
  let egl=current();let after=unsafe{eglGetError()};
  if egl!=Some(gl.egl){return Err(STALE_GL)}
  if entry!=0x3000||after!=0x3000{uncertain(a,gl);return Err(UNCERTAIN)}
  f(a,gl,pre)
 }).map_err(|_|STALE_GL)?
}
fn present(gl:&mut Gl)->R<&mut Presenter>{if gl.uncertain{return Err(UNCERTAIN)}gl.p.as_mut().ok_or(UNCERTAIN)}
fn h(a:&Active)->Horizon{let i=a.game.info();Horizon{scene:i.scene_revision,live:i.live,op:i.operation,selection:a.selection,material:a.selected}}
fn expect(a:&Active,r:i64,d:i64,o:i64)->R<Horizon>{let now=h(a);if u64::try_from(r)!=Ok(now.scene)||u64::try_from(d)!=Ok(now.live)||u64::try_from(o)!=Ok(now.op){Err(STALE)}else{Ok(now)}}
fn expect_sel(a:&Active,r:i64,d:i64,o:i64,sel:i64)->R<Horizon>{let now=expect(a,r,d,o)?;if now.selection!=sel{Err(STALE)}else{Ok(now)}}
fn source_current(a:&Active,f:Receipt)->bool{let s=a.game.game();f.owner_id==s.owner_id()&&f.owner_epoch==s.epoch()&&f.scene_revision==s.revision()}
fn eligible(a:&Active)->Option<Draw>{a.draw.filter(|d|a.fault==0&&a.front==Some(d.receipt)&&d.h==h(a)&&source_current(a,d.receipt))}
fn dirty(a:&Active,i:DInfo)->bool{i.live!=i.saved||a.game.game().frame().keys().any(|k|a.game.game().entry(k).is_none_or(|e|e.dirty))}
fn edit_ready(a:&Active)->Option<Auth>{
 let au=a.auth?;let d=eligible(a)?;let route=a.route?;let rc=route.last?;
 if a.game.game().phase()!=Phase::Ready||a.game.info().blocked.is_some()||a.active_g!=au.g||au.draw!=d||au.route!=route.serial||au.swap!=rc.swap_sequence||rc.source!=d.receipt{return None}Some(au)
}
fn invalidate(a:&mut Active){a.draw=None;a.auth=None;a.consent=None;a.close_rejection=None;a.recovery_consent=None;}
fn snap(a:&mut Active,p:&Presenter){a.front=p.front_status(a.game.game()).map(|x|x.receipt);a.counters=p.counters();a.memory=p.memory();}
fn uncertain(a:&mut Active,gl:&mut Gl){a.fault=2;invalidate(a);if let Some(r)=a.route.as_mut(){r.last=None}gl.uncertain=true}
fn trusted_parent(path:&[u8])->R<File>{
 if path.is_empty()||path.len()>4096||path.contains(&0){return Err(BAD)}
 let path=std::str::from_utf8(path).map_err(|_|BAD)?;let p=Path::new(path);
 if !p.is_absolute()||p.components().any(|x|x==Component::ParentDir){return Err(BAD)}
 #[cfg(target_arch="x86_64")]const DIR:i32=0o200000;#[cfg(target_arch="x86_64")]const NOFOLLOW:i32=0o400000;
 #[cfg(target_arch="aarch64")]const DIR:i32=0o40000;#[cfg(target_arch="aarch64")]const NOFOLLOW:i32=0o100000;
 OpenOptions::new().read(true).custom_flags(DIR|NOFOLLOW|0o2000000).open(p).map_err(|_|STORE_IO)
}
pub(crate) fn open(path:&[u8],create:bool,seed:i32,c:Center,feet:[f32;3],profile:i32)->R<i64>{
 let limits=payload(profile)?;if !feet.iter().all(|f|f.is_finite()){return Err(BAD)}
 let mut state=lock()?;if state.active.is_some(){return Err(BUSY)}
 let lease=state.next;let next=lease.checked_add(1).ok_or(INTERNAL)?;
 let parent=trusted_parent(path)?;let reg=registry()?;let dl=crate::generator::limits(crate::delta::MAX_ENTRIES).map_err(edelta)?;
 let game=if create{Durable::create(parent,reg,c,feet,limits,dl,seed,WORLD)}else{Durable::open(parent,reg,c,feet,limits,dl,seed,WORLD)}.map_err(de)?;
 let i=game.info();if i.live>i64::MAX as u64||i.saved>i64::MAX as u64||i.prior_revision>i64::MAX as u64{return Err(STORE_RECOVERY)}
 state.active=Some(Active{lease,seed,profile,game,pending:None,next_ticket:1,active_g:0,last_g:0,surface:None,front:None,draw:None,auth:None,counters:RenderCounters::default(),memory:Memory::default(),fault:0,route:None,next_route:1,selected:1,selection:1,attempts:0,last_attempt:None,consent:None,next_consent:1,last_disk:None,close_rejection:None,next_rejection:1,recovery_consent:None});
 state.next=next;Ok(lease)
}
pub(crate) fn create_renderer(s:i64,g:i64,w:i32,h:i32)->R<()>{
 if g<=0||!(1..=512).contains(&w)||!(1..=512).contains(&h){return Err(BAD)}
 let mut state=lock()?;let a=active(&mut state,s)?;if a.active_g!=0||g<=a.last_g{return Err(STALE_GL)}
 let egl=current().ok_or(STALE_GL)?;let surface=Surface{width:w,height:h};let reg=registry()?;
 G.try_with(|t|{
  let mut slot=t.try_borrow_mut().map_err(|_|STALE_GL)?;
  let result=(||{let ctx=CopyContext::new().map_err(|_|UNCERTAIN)?;let mut p=Presenter::new(reg,surface,rb(a.profile,w,h)).map_err(|_|UNCERTAIN)?;p.bind_copy_context(&ctx).map_err(|_|UNCERTAIN)?;Ok::<_,i32>((p,ctx))})();
  a.active_g=g;a.last_g=g;a.surface=Some(surface);a.front=None;a.route=None;a.counters=RenderCounters::default();a.memory=Memory::default();invalidate(a);
  match result{Ok((p,ctx))=>{a.fault=0;a.memory=p.memory();a.counters=p.counters();*slot=Some(Gl{lease:s,g,egl,p:Some(p),ctx:Some(ctx),route:None,uncertain:false});Ok(())},
   Err(_)=>{a.fault=2;*slot=Some(Gl{lease:s,g,egl,p:None,ctx:None,route:None,uncertain:true});Err(UNCERTAIN)}}
 }).map_err(|_|STALE_GL)?
}
pub(crate) fn acquire(s:i64,g:i64,w:i32,h:i32)->R<i64>{
 if !(1..=512).contains(&w)||!(1..=512).contains(&h){return Err(BAD)}let size=Surface{width:w,height:h};
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl_entry(a,g,|a|{
  if a.surface!=Some(size){return Err(BAD)}if a.route.is_some(){return Err(BUSY)}
  let serial=a.next_route;let next=serial.checked_add(1).ok_or(INTERNAL)?;Ok((serial,next))
 },|a,gl,(serial,next)|{
  if gl.route.is_some(){return Err(BUSY)}
  let(ctx,p)=(gl.ctx.as_ref().ok_or(INTERNAL)?,gl.p.as_mut().ok_or(INTERNAL)?);
  match p.acquire_default_surface(ctx,size){Ok(d)=>{a.route=Some(Route{serial,size,config:d.config().config_id,counters:d.counters(),last:None,attempted_front:0});gl.route=Some(d);a.next_route=next;invalidate(a);Ok(serial)},
   Err(e)=>{snap(a,p);if ambiguous(e){uncertain(a,gl)}Err(se(e))}}
 })
}
pub(crate) fn control(s:i64,g:i64,r:i64,d:i64,o:i64,kind:i32,dt:f32,x:f32,z:f32,yaw:f32,pitch:f32)->R<()>{
 if ![dt,x,z,yaw,pitch].iter().all(|v|v.is_finite())||!(0.0..=0.1).contains(&dt)||!(-1.0..=1.0).contains(&x)||!(-1.0..=1.0).contains(&z)||yaw.abs()>std::f32::consts::PI||pitch.abs()>std::f32::consts::PI{return Err(BAD)}
 match kind{0|2 if yaw==0.&&pitch==0.=>{},1 if dt==0.&&x==0.&&z==0.=>{},_=>return Err(BAD)}
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{present(gl)?;if expect(a,r,d,o)?.scene>=i64::MAX as u64{return Err(INTERNAL)}
  match kind{0=>a.game.step(dt,x,z),1=>a.game.look(yaw,pitch),2=>a.game.jump(dt,x,z),_=>unreachable!()}.map_err(de)?;invalidate(a);Ok(())
 })
}
pub(crate) fn select(s:i64,g:i64,r:i64,d:i64,o:i64,sel:i64,id:i32)->R<()>{
 if !(1..=7).contains(&id){return Err(BAD)}let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{present(gl)?;expect_sel(a,r,d,o,sel)?;let next=a.selection.checked_add(1).ok_or(INTERNAL)?;a.game.select(id as u8).map_err(de)?;
  a.selected=id as u8;a.selection=next;invalidate(a);Ok(())
 })
}
pub(crate) fn begin(s:i64,g:i64,r:i64,d:i64,o:i64,shift:Option<Shift>,target:Center,feet:[f32;3])->R<i64>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{present(gl)?;let now=expect(a,r,d,o)?;if now.scene>=i64::MAX as u64{return Err(INTERNAL)}if a.pending.is_some(){return Err(PENDING)}
  let serial=a.next_ticket;let next=serial.checked_add(1).ok_or(INTERNAL)?;
  let (t,target)=match shift{Some(dx)=>{let c=a.game.game().center();let target=Center{x:c.x.checked_add(dx.dx).ok_or(BAD)?,layer:c.layer.checked_add(dx.dy).ok_or(BAD)?,z:c.z.checked_add(dx.dz).ok_or(BAD)?};(a.game.begin_shift(now.scene,dx).map_err(de)?,target)},
   None=>(a.game.begin_teleport(now.scene,target,feet).map_err(de)?,target)};
  a.pending=Some(Pending{serial,t,target});a.next_ticket=next;invalidate(a);Ok(serial)
 })
}
fn pending(a:&Active,id:i64)->R<MoveToken>{a.pending.filter(|p|p.serial==id&&id>0).map(|p|p.t).ok_or(TICKET)}
fn stage_count(a:&Active)->R<(usize,usize)>{match a.game.game().phase(){Phase::Pending{staged,total}=>Ok((staged,total)),_=>Err(TICKET)}}
pub(crate) fn stage(s:i64,g:i64,t:i64,expected:i32)->R<i32>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{present(gl)?;let t=pending(a,t)?;let(staged,_)=stage_count(a)?;if usize::try_from(expected)!=Ok(staged){return Err(TICKET)}
  Ok(if a.game.stage_next(t).map_err(de)?{OK}else{DONE})
 })
}
pub(crate) fn commit(s:i64,g:i64,t:i64,expected:i32)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{present(gl)?;let t=pending(a,t)?;let(staged,total)=stage_count(a)?;if usize::try_from(expected)!=Ok(staged){return Err(TICKET)}if staged!=total{return Err(INCOMPLETE)}if a.game.info().scene_revision>=i64::MAX as u64{return Err(INTERNAL)}
  a.game.commit(t).map_err(de)?;a.pending=None;invalidate(a);Ok(())
 })
}
pub(crate) fn cancel(s:i64,g:i64,t:i64)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 let f=|a:&mut Active|{let t=pending(a,t)?;a.game.cancel(t).map_err(de)?;a.pending=None;invalidate(a);Ok(())};
 if g==0&&a.active_g==0{f(a)}else{with_gl(a,g,|a,_|f(a))}
}
pub(crate) fn teleport(s:i64,g:i64,r:i64,d:i64,o:i64,feet:[f32;3])->R<()>{
 if !feet.iter().all(|v|v.is_finite()){return Err(BAD)}let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{present(gl)?;let h=expect(a,r,d,o)?;if h.scene>=i64::MAX as u64{return Err(INTERNAL)}a.game.teleport_current(h.scene,feet).map_err(de)?;invalidate(a);Ok(())})
}
pub(crate) fn draw(s:i64,g:i64,r:i64,d:i64,o:i64,sel:i64)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{let now=expect_sel(a,r,d,o,sel)?;let p=present(gl)?;
  invalidate(a);let result=p.draw(a.game.game());snap(a,p);a.fault=if p.faulted(){1}else{0};
  match result{Ok(rc)=>{if a.front!=Some(rc)||!source_current(a,rc){a.front=None;uncertain(a,gl);return Err(UNCERTAIN)}a.draw=Some(Draw{receipt:rc,h:now});Ok(())},
   Err(e)=>{if e==RenderError::RetirementUncertain{uncertain(a,gl)}Err(eg(e))}}
 })
}
pub(crate) fn swap(s:i64,g:i64,r:i64,d:i64,o:i64,sel:i64,front_seq:i64,route_id:i64,expected:i64)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl_entry(a,g,|a|{expect_sel(a,r,d,o,sel)?;
  let m=a.route.filter(|x|x.serial==route_id&&route_id>0).ok_or(TICKET)?;
  if u64::try_from(expected)!=Ok(m.counters.completed){return Err(TICKET)}let next=expected.checked_add(1).ok_or(INTERNAL)?as u64;
  let f=eligible(a).ok_or(NO_FRONT)?;
  if u64::try_from(front_seq)!=Ok(f.receipt.sequence){return Err(STALE)}
  if f.receipt.sequence<=m.attempted_front{return Err(TICKET)}Ok((m,next,f))
 },|a,gl,(m,next,f)|{
  let(ctx,p,t)=(gl.ctx.as_ref().ok_or(INTERNAL)?,gl.p.as_mut().ok_or(INTERNAL)?,gl.route.as_mut().ok_or(INTERNAL)?);
  let token=p.front_copy_token(ctx,a.game.game()).map_err(ec)?;
  // One *actual requested* transfer per successfully completed front.
  // Lost replies and actual refusals cannot resurrect the same authority.
  a.auth=None;a.route.as_mut().unwrap().attempted_front=f.receipt.sequence;
  let tt=t.token();let result=p.present_default(ctx,a.game.game(),token,t,tt);let counters=t.counters();let last=t.last_swap(ctx,tt);snap(a,p);
  let m2=a.route.as_mut().unwrap();m2.counters=counters;m2.last=last;
  match result{
   Ok(rc)=>{let bytes=m.size.width as usize*m.size.height as usize*8;
    if last!=Some(rc)||rc.source!=f.receipt||rc.surface!=m.size||rc.surface_id==0||m.last.is_some_and(|old|old.surface_id!=rc.surface_id)||rc.swap_sequence!=next||counters.completed!=next||counters.requests!=m.counters.requests.saturating_add(1)||counters.blit_attempts!=m.counters.blit_attempts.saturating_add(1)||counters.swap_attempts!=m.counters.swap_attempts.saturating_add(1)||counters.refused!=m.counters.refused||rc.copy_color_read_write_bytes!=bytes{
     uncertain(a,gl);return Err(UNCERTAIN)}
    if a.game.game().phase()==Phase::Ready&&a.game.info().blocked.is_none(){a.auth=Some(Auth{draw:f,g,route:route_id,swap:rc.swap_sequence})}Ok(())
   },
   Err(e)=>{if matches!(e,SwapError::Copy(CopyError::SourceAttachment)){a.front=None;}if ambiguous(e)||counters.completed!=m.counters.completed{uncertain(a,gl);return Err(UNCERTAIN)}a.draw=None;Err(se(e))}
  }
 })
}
pub(crate) fn edit(s:i64,g:i64,r:i64,d:i64,o:i64,sel:i64,mat:i32,front_seq:i64,route:i64,swap_seq:i64,attempt:i64,action:i32)->R<i32>{
 if !(1..=7).contains(&mat)||![1,2].contains(&action){return Err(BAD)}
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl_entry(a,g,|a|{
  let now=expect_sel(a,r,d,o,sel)?;if now.material!=mat as u8||attempt!=a.attempts{return Err(STALE)}
  if a.game.game().phase()!=Phase::Ready{return Err(PENDING)}if a.game.info().blocked.is_some(){return Err(BLOCKED)}
  let au=edit_ready(a).ok_or(NO_FRONT)?;
  if au.g!=g||au.route!=route||u64::try_from(front_seq)!=Ok(au.draw.receipt.sequence)||u64::try_from(swap_seq)!=Ok(au.swap){return Err(STALE)}
  if now.live>=i64::MAX as u64||now.scene>=i64::MAX as u64{return Err(INTERNAL)}
  Ok((now,au))
 },|a,gl,(now,au)|{
  present(gl)?;
  // Revalidate actual current default draw/read pair/config/size
  // and internal exact latest front token at EDIT time, not just metadata.
  // CPU-only Info cannot attest another thread's live EGL surface.
  let check=(||->Result<(),SwapError>{
   let (ctx,p,rt)=(gl.ctx.as_ref().ok_or(SwapError::Surface)?,gl.p.as_ref().ok_or(SwapError::Fault)?,gl.route.as_ref().ok_or(SwapError::Surface)?);
   let t=rt.token();let last=rt.validated_edit_receipt(ctx,t)?;
   if Some(last)!=a.route.and_then(|r|r.last)||last.source!=au.draw.receipt||last.swap_sequence!=au.swap{return Err(SwapError::Copy(CopyError::Stale))}
   let result=p.front_copy_token(ctx,a.game.game());let error=unsafe{eglGetError()};if error!=0x3000{return Err(SwapError::Egl(error))}let token=result?;
   if token.receipt()!=au.draw.receipt{return Err(SwapError::Copy(CopyError::Stale))}
   Ok(())
  })();
  if let Err(e)=check{invalidate(a);if let Some(r)=a.route.as_mut(){r.last=None}if ambiguous(e){uncertain(a,gl)}return Err(se(e))}
  let prior=a.game.info();let serial=a.attempts.checked_add(1).ok_or(INTERNAL)?;
  // Consume the exact authority even on miss/actual owner or budget refusal.
  invalidate(a);a.attempts=serial;
  let result=a.game.edit_ray(now.scene,now.live,action as u32);
  let after=a.game.info();let (rc,receipt)=match result{Ok(Some(x))=>(OK,Some(x)),Ok(None)=>(DONE,None),Err(e)=>(de(e),None)};
  let durable_same=after.operation==prior.operation&&after.saved==prior.saved&&after.prior_revision==prior.prior_revision&&after.prior_digest==prior.prior_digest&&after.blocked==prior.blocked&&after.candidate==prior.candidate&&after.lease==prior.lease;
  let valid=durable_same&&if let Some(x)=receipt{after.scene_revision==now.scene+1&&after.live==now.live+1&&x.delta_revision==after.live&&x.stamp.owner_id==after.lease&&x.stamp.dirty&&x.stamp.key==crate::owner::Key{x:x.key.x,y:x.key.y,z:x.key.z}&&a.game.game().entry(x.stamp.key)==Some(x.stamp)&&x.before<=7&&x.after<=7&&x.before!=x.after&&if action==1{x.after==0}else{x.before==0&&x.after==now.material}}else{after.scene_revision==now.scene&&after.live==now.live};
  if !valid{uncertain(a,gl);a.last_attempt=None;return Err(INTERNAL)}
  a.last_attempt=Some(Attempt{serial,action,result:rc,auth:au,after_scene:after.scene_revision,after_live:after.live,receipt});
  if rc<0{Err(rc)}else{Ok(rc)}
 })
}
/// Exact retired g=0 or actual current non-uncertain game GL owner.
fn disk_owner<T>(a:&mut Active,g:i64,f:impl FnOnce(&mut Active)->R<T>)->R<T>{
 if g==0&&a.active_g==0{return f(a)}
 with_gl(a,g,|a,gl|{if gl.uncertain{return Err(UNCERTAIN)}f(a)})
}
pub(crate) fn save(s:i64,g:i64,r:i64,d:i64,o:i64,digest:[u8;32])->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 disk_owner(a,g,|a|{
  let before=expect(a,r,d,o)?;if before.op>=i64::MAX as u64{return Err(INTERNAL)}
  if digest!=a.game.info().prior_digest{return Err(STALE)}
  if a.game.game().phase()!=Phase::Ready{return Err(PENDING)}
  let result=a.game.save(before.live,digest);let after=a.game.info();
  // Only a real accepted durable operation (including uncertain result)
  // gets a fresh report. Stale/preflight rejection leaves old report.
  let (rc,receipt)=match result{Ok(v)=>(OK,Some(v)),Err(e)=>(if after.blocked.is_some(){BLOCKED}else{de(e)},None)};
  if rc>=0&&after.operation!=before.op+1{invalidate(a);return Err(INTERNAL)}
  if after.operation!=before.op{
   invalidate(a);
   a.last_disk=Some(Disk{kind:1,before,result:rc,after_op:after.operation,after_saved:after.saved,receipt});
   if after.operation!=before.op+1{return Err(INTERNAL)}
  }
  if rc<0{Err(rc)}else{Ok(())}
 })
}
pub(crate) fn reconcile(s:i64,g:i64,r:i64,d:i64,o:i64)->R<i32>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 disk_owner(a,g,|a|{
  let before=expect(a,r,d,o)?;if before.op>=i64::MAX as u64{return Err(INTERNAL)}
  if a.game.info().blocked.is_none(){return Err(BAD)}
  let result=a.game.reconcile(before.live,before.op);let after=a.game.info();
  let rc=match result{Ok(Reconcile::CandidateCommitted)=>OK,Ok(Reconcile::OldAuthoritative{..})=>DONE,Err(e)=>if after.blocked.is_some(){BLOCKED}else{de(e)}};
  if rc>=0&&after.operation!=before.op+1{invalidate(a);return Err(INTERNAL)}
  if after.operation!=before.op{
   invalidate(a);a.last_disk=Some(Disk{kind:2,before,result:rc,after_op:after.operation,after_saved:after.saved,receipt:None});
   if after.operation!=before.op+1{return Err(INTERNAL)}
  }
  if rc<0{Err(rc)}else{Ok(rc)}
 })
}
pub(crate) fn reset(s:i64,g:i64)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{let p=present(gl)?;invalidate(a);let result=p.reset_renderer();snap(a,p);
  match result{Ok(())=>{a.fault=0;Ok(())},Err(e)=>{if e==RenderError::RetirementUncertain{uncertain(a,gl)}Err(eg(e))}}
 })
}
pub(crate) fn retire_route(s:i64,g:i64,id:i64)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{
  if gl.uncertain{return Err(UNCERTAIN)}if !a.route.is_some_and(|r|r.serial==id&&id>0){return Err(TICKET)}
  let(ctx,r)=(gl.ctx.as_ref().ok_or(INTERNAL)?,gl.route.as_mut().ok_or(INTERNAL)?);
  r.retire(ctx,r.token()).map_err(se)?;gl.route=None;a.route=None;invalidate(a);Ok(())
 })
}
fn retire_gl(a:&mut Active){a.active_g=0;a.surface=None;a.front=None;a.counters=RenderCounters::default();a.memory=Memory::default();a.fault=0;a.route=None;invalidate(a);}
pub(crate) fn release(s:i64,g:i64)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{
  if gl.uncertain{return Err(UNCERTAIN)}if a.route.is_some()||gl.route.is_some(){return Err(BUSY)}
  invalidate(a);let p=present(gl)?;let result=p.close();
  match result{Ok(())=>{retire_gl(a);Ok(())},Err(e)=>{snap(a,p);if e==RenderError::RetirementUncertain{uncertain(a,gl)}Err(eg(e))}}
 })?;
 G.try_with(|t|{let mut slot=t.try_borrow_mut().map_err(|_|STALE_GL)?;*slot=None;Ok(())}).map_err(|_|STALE_GL)?
}
pub(crate) fn context_lost(s:i64,g:i64)->R<()>{
 // Trusted existing owner notification only after actual EGL destruction
 // (or confirmed lifecycle loss); never on queue failure/timeout. The
 // other thread's actual context destruction cannot be proven by handles.
 let mut state=lock()?;let a=active(&mut state,s)?;if g<=0||a.active_g!=g{return Err(STALE_GL)}
 G.try_with(|t|{
  let mut slot=t.try_borrow_mut().map_err(|_|STALE_GL)?;
  if slot.as_ref().is_some_and(|gl|gl.lease==s&&gl.g==g){
   if slot.as_ref().is_some_and(|gl|current()==Some(gl.egl)){return Err(STALE_GL)}*slot=None;
  }Ok(())
 }).map_err(|_|STALE_GL)??;retire_gl(a);Ok(())
}
pub(crate) fn close(s:i64,r:i64,d:i64,o:i64)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 expect(a,r,d,o)?;if a.active_g!=0{return Err(STALE_GL)}
 if a.pending.is_some(){return Err(PENDING)}
 let i=a.game.info();if i.blocked.is_some(){return Err(BLOCKED)}if dirty(a,i){return Err(DIRTY)}
 let a=state.active.take().ok_or(INTERNAL)?;
 match a.game.close(){Ok(())=>Ok(()),Err((game,e))=>{
  let mut a=Active{game,..a};a.recovery_consent=None;a.close_rejection=None;
  // A real failed clean can_close (inside Durable::close) is the only
  // source of this distinct recovery receipt. No dirty/blocked bypass.
  if matches!(e,DError::Store(_)|DError::Readback){
   if let Some(next)=a.next_rejection.checked_add(1){
    let current=a.game.info();a.close_rejection=Some(CloseRejection{serial:a.next_rejection,h:h(&a),epoch:a.game.game().epoch(),owner:current.lease,digest:current.prior_digest,error:e,code:de(e)});a.next_rejection=next;
   }else{state.active=Some(a);return Err(INTERNAL)}
  }
  state.active=Some(a);Err(de(e))
 }}

}
pub(crate) fn prep_discard(s:i64,r:i64,d:i64,o:i64)->R<i64>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 let horizon=expect(a,r,d,o)?;if a.active_g!=0{return Err(STALE_GL)}if a.pending.is_some()||a.game.game().phase()!=Phase::Ready{return Err(PENDING)}
 let i=a.game.info();if !dirty(a,i)&&i.blocked.is_none(){return Err(BAD)}
 let serial=a.next_consent;let next=serial.checked_add(1).ok_or(INTERNAL)?;
 a.consent=Some(Consent{serial,h:horizon,epoch:a.game.game().epoch(),saved:i.saved,block:i.blocked,owner:i.lease});a.next_consent=next;Ok(serial)
}
pub(crate) fn discard(s:i64,token:i64,confirmed:bool)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 if a.active_g!=0{return Err(STALE_GL)}let c=a.consent.filter(|c|c.serial==token&&token>0).ok_or(TICKET)?;
 let i=a.game.info();if c.h!=h(a)||c.epoch!=a.game.game().epoch()||c.saved!=i.saved||c.block!=i.blocked||c.owner!=i.lease||a.pending.is_some(){return Err(STALE)}
 // One-use token, including cancellation. Actual UI confirmation is
 // still a trusted explicit user decision; token is not itself consent.
 a.consent=None;if !confirmed{return Err(CONFIRM)}
 let a=state.active.take().ok_or(INTERNAL)?;
 match a.game.abandon(true,c.h.live,c.h.op){Ok(())=>Ok(()),Err((game,e))=>{state.active=Some(Active{game,..a});Err(de(e))}}
}
fn clean_rejection_current(a:&Active,r:CloseRejection)->R<()>{
 let i=a.game.info();
 if a.active_g!=0{return Err(STALE_GL)}
 if a.pending.is_some()||a.game.game().phase()!=Phase::Ready{return Err(PENDING)}
 if dirty(a,i)||i.blocked.is_some(){return Err(DIRTY)}
 if h(a)!=r.h||a.game.game().epoch()!=r.epoch||i.lease!=r.owner||i.prior_digest!=r.digest{return Err(STALE)}
 Ok(())
}
/// Explicit read-only freshness check before clean recovery consent. Never
/// retries a save/recovery write. If normal close has become possible,
/// retain the owner and direct caller to separately requested normal close.
fn recheck_close(a:&mut Active,r:CloseRejection)->R<()>{
 clean_rejection_current(a,r)?;
 match a.game.can_close(){
  Ok(())=>{a.close_rejection=None;a.recovery_consent=None;Err(CLOSE_READY)},
  Err(e)if e==r.error=>Ok(()),
  Err(_)=>{a.close_rejection=None;a.recovery_consent=None;Err(STALE)}
 }
}
pub(crate) fn prep_close_recovery(s:i64,r:i64,d:i64,o:i64,rejected:i64)->R<i64>{
 let mut state=lock()?;let a=active(&mut state,s)?;expect(a,r,d,o)?;
 let failure=a.close_rejection.filter(|x|x.serial==rejected&&rejected>0).ok_or(TICKET)?;
 recheck_close(a,failure)?;
 let serial=a.next_consent;let next=serial.checked_add(1).ok_or(INTERNAL)?;
 a.consent=None;a.recovery_consent=Some(RecoverConsent{serial,rejection:failure});a.next_consent=next;Ok(serial)
}
pub(crate) fn confirm_close_recovery(s:i64,token:i64,confirmed:bool)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 let consent=a.recovery_consent.filter(|x|x.serial==token&&token>0).ok_or(TICKET)?;
 if a.close_rejection!=Some(consent.rejection){return Err(STALE)}
 clean_rejection_current(a,consent.rejection)?;a.recovery_consent=None;
 if !confirmed{return Err(CONFIRM)}
 recheck_close(a,consent.rejection)?;
 // Explicit clean-but-disk-obstructed relinquish. No call to abandon,
 // update, recover, delete or reopen; no unsaved payload was admitted.
 // Dropping the volatile owner/held lock only is the approved alternative
 // when actual normal close still reports this same typed rejection; no claim about inaccessible bytes.
 state.active=None;Ok(())
}
fn q(v:u64)->R<i64>{i64::try_from(v).map_err(|_|INTERNAL)}
fn ct(v:u64)->i64{v.min(i64::MAX as u64)as i64}
fn block(b:Option<Block>)->i64{match b{None=>0,Some(Block::Store)=>1,Some(Block::Readback)=>2,Some(Block::Ack)=>3}}
fn longs(d:[u8;32])->[i64;4]{std::array::from_fn(|i|i64::from_le_bytes(d[i*8..i*8+8].try_into().unwrap()))}
pub(crate) fn info(s:i64)->R<[i64;INFO_LEN]>{
 let mut state=lock()?;let a=active(&mut state,s)?;let cpu=a.game.game();let i=a.game.info();let c=cpu.center();
 let (phase,staged,total)=match cpu.phase(){Phase::Ready=>(0,0,0),Phase::Pending{staged,total}=>(1,staged as i64,total as i64)};
 if (phase==0)!=a.pending.is_none(){return Err(INTERNAL)}
 let mut v=[0;INFO_LEN];
 v[..16].copy_from_slice(&[2,s,a.active_g,a.last_g,q(cpu.owner_id())?,q(cpu.epoch())?,q(cpu.revision())?,phase,staged,total,a.pending.map_or(0,|p|p.serial),c.x.into(),c.layer.into(),c.z.into(),1,2]);
 let anchor=cpu.local_frame().anchor();for j in 0..3{v[16+j]=anchor[j].into();v[19+j]=cpu.global_position()[j].to_bits()as i64;}
 for(j,f)in cpu.pose().iter().enumerate(){v[22+j]=i64::from(f.to_bits());}
 if let Some(p)=a.pending{v[28..31].copy_from_slice(&[p.target.x.into(),p.target.layer.into(),p.target.z.into()]);}
 v[31]=a.profile.into();let b=cpu.budget();let m=cpu.owner_memory();
 v[32..41].copy_from_slice(&[b.current_bytes as i64,b.current_slots as i64,b.current_jobs as i64,b.peak_bytes as i64,b.peak_slots as i64,b.peak_jobs as i64,b.limits.bytes as i64,b.limits.slots as i64,b.limits.jobs as i64]);
 v[41..50].copy_from_slice(&[m.resident_payloads as i64,m.staged_payloads as i64,m.resident_bytes as i64,m.staged_bytes as i64,m.peak_retained_bytes as i64,m.peak_reserved_payloads as i64,m.peak_reserved_bytes as i64,m.metadata_bytes as i64,m.peak_metadata_bytes as i64]);
 if let Some(sf)=a.surface{v[50]=sf.width.into();v[51]=sf.height.into();v[52]=a.profile.into();}v[53]=a.fault.into();
 if let Some(f)=a.front{v[54..66].copy_from_slice(&[1,i64::from(source_current(a,f)),q(f.sequence)?,q(f.owner_id)?,q(f.owner_epoch)?,q(f.scene_revision)?,match f.mode{RenderMode::FloatCache=>1,RenderMode::Diagnostic=>2},f.sections as i64,f.draws as i64,f.hits as i64,f.rebuilds as i64,f.upload_bytes as i64]);}
 let r=a.counters;v[66..73].copy_from_slice(&[ct(r.attempts),ct(r.complete),ct(r.failed),ct(r.proofs),ct(r.cache_frames),ct(r.diagnostic_frames),ct(r.switches)]);
 let m=a.memory;v[73..83].copy_from_slice(&[m.attachment_logical_bytes as i64,m.proof_scratch_peak as i64,m.proof_inline_metadata as i64,m.renderer_cpu_named as i64,m.renderer_logical_gpu_live as i64,m.renderer_logical_gpu_peak as i64,m.cache_cpu_peak as i64,m.cache_gpu_peak as i64,m.diagnostic_scratch_peak as i64,m.diagnostic_gpu_peak as i64]);
 let cc=cpu.counters();v[83..93].copy_from_slice(&[ct(cc.steps),ct(cc.look_requests),ct(cc.jump_requests),ct(cc.begin_requests),ct(cc.begun),ct(cc.staged),ct(cc.commits),ct(cc.cancels),ct(cc.local_teleports),ct(cc.refusals)]);
 let e=eligible(a);v[108]=i64::from(e.is_some());v[112]=1;
 if let Some(r)=a.route{
  v[113..118].copy_from_slice(&[1,r.serial,r.size.width.into(),r.size.height.into(),r.config.into()]);
  if let Some(sr)=r.last{let f=sr.source;let now=e.is_some_and(|d|d.receipt==f);v[118..127].copy_from_slice(&[1,i64::from(now),q(sr.swap_sequence)?,q(sr.surface_id)?,q(f.sequence)?,q(f.owner_id)?,q(f.owner_epoch)?,q(f.scene_revision)?,sr.copy_color_read_write_bytes as i64]);}
  let cc=r.counters;v[127..132].copy_from_slice(&[ct(cc.requests),ct(cc.blit_attempts),ct(cc.swap_attempts),ct(cc.completed),ct(cc.refused)]);
 }
 v[132..142].copy_from_slice(&[1,q(i.live)?,q(i.saved)?,q(i.operation)?,q(i.prior_revision)?,i.entries as i64,i64::from(dirty(a,i)),block(i.blocked),i64::from(i.candidate.is_some()),q(i.candidate.map_or(0,|c|c.0))?]);
 v[142..146].copy_from_slice(&longs(i.prior_digest));if let Some((_,digest))=i.candidate{v[146..150].copy_from_slice(&longs(digest))}
 v[150]=a.selected.into();v[151]=a.selection;v[152]=i64::from(edit_ready(a).is_some());v[153]=a.attempts;
 if let Some(x)=a.last_attempt{let au=x.auth;let hh=au.draw.h;
  v[154..169].copy_from_slice(&[1,x.serial,x.action.into(),x.result.into(),q(hh.scene)?,q(hh.live)?,q(hh.op)?,hh.selection,hh.material.into(),au.g,q(au.draw.receipt.sequence)?,au.route,q(au.swap)?,q(x.after_scene)?,q(x.after_live)?]);
  if let Some(rc)=x.receipt{let st=rc.stamp;v[169..182].copy_from_slice(&[1,rc.key.x.into(),rc.key.y.into(),rc.key.z.into(),rc.key.cell.into(),rc.before.into(),rc.after.into(),q(rc.delta_revision)?,q(st.owner_id)?,q(st.generation)?,q(st.revision)?,q(st.metadata_revision)?,i64::from(st.dirty)]);}
 }
 if let Some(t)=a.consent{
  v[182..189].copy_from_slice(&[1,t.serial,q(t.h.scene)?,q(t.h.live)?,q(t.h.op)?,q(t.saved)?,block(t.block)]);
  v[189]=q(t.epoch)?;v[190]=q(t.owner)?;
 }
 if let Some(x)=a.last_disk{
  v[192..200].copy_from_slice(&[1,x.kind.into(),q(x.before.scene)?,q(x.before.live)?,q(x.before.op)?,x.result.into(),q(x.after_op)?,q(x.after_saved)?]);
  if let Some(rc)=x.receipt{v[200..205].copy_from_slice(&[i64::from(rc.changed),rc.bytes as i64,rc.named_external_ack_capacity as i64,rc.delta_backing as i64,rc.owner_budget_peak as i64]);}
 }
 v[205]=a.seed.into();v[208]=1;
 if let Some(x)=a.close_rejection{
  v[209..217].copy_from_slice(&[1,x.serial,x.code.into(),q(x.h.scene)?,q(x.h.live)?,q(x.h.op)?,q(x.epoch)?,q(x.owner)?]);
  v[217..221].copy_from_slice(&longs(x.digest));
 }
 if let Some(c)=a.recovery_consent{v[221..224].copy_from_slice(&[1,c.serial,c.rejection.serial]);}
 Ok(v)
}
pub(crate) fn status(f:impl FnOnce()->R<()>)->i32{match catch_unwind(AssertUnwindSafe(f)){Ok(Ok(()))=>OK,Ok(Err(e))=>e,Err(_)=>INTERNAL}}
pub(crate) fn value(f:impl FnOnce()->R<i32>)->i32{match catch_unwind(AssertUnwindSafe(f)){Ok(Ok(v))=>v,Ok(Err(e))=>e,Err(_)=>INTERNAL}}
pub(crate) fn scalar(f:impl FnOnce()->R<i64>)->i64{match catch_unwind(AssertUnwindSafe(f)){Ok(Ok(v))=>v,Ok(Err(e))=>e.into(),Err(_)=>INTERNAL.into()}}
// Host-only actual fault/readback helpers: unavailable in normal Android ABI.
#[cfg(scene_edit_jni_test)]pub(crate) fn test_inject(s:i64,g:i64,kind:i32,exit:bool)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 if (10..=13).contains(&kind){return disk_owner(a,g,|a|{a.game.inject_store(match kind{10=>"pending-fsynced",11=>"update-published",12=>"update-dir-fsynced",13=>"update-readback",_=>unreachable!()},exit);Ok(())})}
 with_gl(a,g,|_,gl|{if gl.uncertain{return Err(UNCERTAIN)}
  match kind{0=>gl.route.as_mut().ok_or(TICKET)?.capture_color_for_test(),1=>gl.route.as_mut().ok_or(TICKET)?.inject_gl_after_blit(),2=>gl.route.as_mut().ok_or(TICKET)?.inject_actual_swap_error(),3=>present(gl)?.inject_gl_error_next(),4=>present(gl)?.inject_gl_error_during_draw(),_=>return Err(BAD)}Ok(())
 })
}
#[cfg(scene_edit_jni_test)]pub(crate) fn test_snapshot(s:i64,g:i64,reference:bool)->R<Vec<u8>>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{if a.surface!=Some(Surface{width:160,height:120}){return Err(BAD)}
  let p=gl.p.as_ref().ok_or(NO_FRONT)?;let h=p.front_handles().ok_or(NO_FRONT)?;Ok(crate::host_oracle::snapshot(a.game.game(),h,reference))
 })
}
#[cfg(scene_edit_jni_test)]pub(crate) fn test_color(s:i64,g:i64)->R<Vec<u8>>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{if a.surface!=Some(Surface{width:160,height:120})||a.route.and_then(|x|x.last).is_none(){return Err(NO_FRONT)}
  gl.route.as_mut().ok_or(NO_FRONT)?.take_preswap_color().ok_or(NO_FRONT)
 })
}
