// SPDX-License-Identifier: Apache-2.0
//! Exact durable CPU owner + generation-marked GL TLS, one private demo.
//! No Android path/credential passed from untrusted user data.
use super::*;
use crate::{mesh,renderer};
use std::{cell::RefCell,ffi::c_void,fs::OpenOptions,os::unix::fs::OpenOptionsExt,
    path::{Path,Component},sync::{Mutex,MutexGuard,OnceLock},panic::{catch_unwind,AssertUnwindSafe}};
use crate::section_play::ORIGINAL;
const OK:i32=0;const BAD_INPUT:i32=-1;const STALE_SESSION:i32=-2;const BUSY:i32=-3;
const STALE_CONTEXT:i32=-4;const MOVE_REFUSED:i32=-5;const GL_FAILURE:i32=-6;const INTERNAL:i32=-7;
const NO_CHANGE:i32=-8;const DIRTY:i32=-9;const BLOCKED:i32=-10;const STALE:i32=-11;
const EMPTY:i32=-12;const RECOVERY:i32=-13;const UNAVAILABLE:i32=-14;const INCOMPATIBLE:i32=-15;
const CORRUPT:i32=-16;const CONFIRM:i32=-17;const BUDGET:i32=-18;const EDIT_REFUSED:i32=-19;
const ALREADY_EXISTS:i32=-20;const RECOVERY_RESOLVED:i32=-21;
const INFO_LEN:usize=64;
type AResult<T>=Result<T,i32>;
const SEED:i32=2027;
const WORLD:[u8;16]=*b"OC_EDIT_DEMO_001";
const SPAWN:[f32;3]=[8.5,1.01,8.5];
const AREA:usize=9;
const OL:OwnerLimits=OwnerLimits{max_owned_payloads:2*AREA+1,max_owned_payload_bytes:2*AREA*owner::HOT_BYTES+owner::codec::MAX_BYTES};
const DRAW_LIMIT:renderer::Limits=renderer::Limits{max_sections:AREA,max_cache_entries:AREA,max_cached_bytes:2*1024*1024,max_scratch_vertices:mesh::MAX_SECTION_VERTICES};
fn status_code(s:Status)->i32{match s{Status::Empty=>EMPTY,Status::Ready=>ALREADY_EXISTS,Status::RecoveryRequired=>RECOVERY,Status::Unavailable=>UNAVAILABLE,Status::Incompatible=>INCOMPATIBLE,Status::Corrupt=>CORRUPT}}
fn store_err(e:StoreError)->i32{match e{StoreError::NotReady(s)=>status_code(s),StoreError::Busy=>BUSY,StoreError::Conflict|StoreError::Revision=>STALE,StoreError::InvalidBytes(delta::Error::Identity|delta::Error::Base)=>INCOMPATIBLE,StoreError::InvalidBytes(delta::Error::Budget)=>BUDGET,StoreError::InvalidBytes(_)=>CORRUPT,StoreError::Indeterminate(..)=>BLOCKED,_=>UNAVAILABLE}}
fn code(e:Error)->i32{match e{
    Error::Store(e)|Error::Adapter(AdapterError::Store(e))=>store_err(e),
    Error::Adapter(_)=>UNAVAILABLE,Error::Stale=>STALE,Error::Blocked|Error::Readback=>BLOCKED,
    Error::ConfirmRequired=>CONFIRM,Error::RecoveryResolved=>RECOVERY_RESOLVED,Error::GlActive|Error::GlContext=>STALE_CONTEXT,Error::Invariant=>INTERNAL,
    Error::Game(GameError::Dirty)=>DIRTY,
    Error::Game(GameError::Budget|GameError::Delta(delta::Error::Budget)|GameError::Owner(owner::Error::Budget))=>BUDGET,
    Error::Game(GameError::Delta(delta::Error::Stale))=>STALE,
    Error::Game(GameError::BlockedPose|GameError::Coordinate|GameError::Precision)=>MOVE_REFUSED,
    Error::Game(GameError::Action|GameError::Material|GameError::Inputs)=>BAD_INPUT,
    Error::Game(GameError::NotAir|GameError::NotSolid|GameError::Missing)=>EDIT_REFUSED,
    Error::Game(_)=>INTERNAL,
}}
struct Policy{reg:Registry,palette:mesh::Palette,dl:DeltaLimits}
static POLICY:OnceLock<AResult<Policy>>=OnceLock::new();
fn policy()->AResult<&'static Policy>{
    POLICY.get_or_init(||{
        let reg=Registry::new(&ORIGINAL).map_err(|_|INTERNAL)?;
        let palette=mesh::Palette::new(&reg).map_err(|_|INTERNAL)?;
        let dl=generator::saveable_limits(delta::MAX_ENTRIES).map_err(|_|INTERNAL)?;
        Ok(Policy{reg,palette,dl})
    }).as_ref().map_err(|e|*e)
}
#[cfg(target_arch="x86_64")]const DIRECTORY:i32=0o200000;
#[cfg(target_arch="x86_64")]const NOFOLLOW:i32=0o400000;
#[cfg(target_arch="aarch64")]const DIRECTORY:i32=0o40000;
#[cfg(target_arch="aarch64")]const NOFOLLOW:i32=0o100000;
fn files_dir(path:&[u8])->AResult<File>{
    if path.is_empty()||path.len()>4096||path.contains(&0){return Err(BAD_INPUT)}
    let p=Path::new(std::str::from_utf8(path).map_err(|_|BAD_INPUT)?);
    if !p.is_absolute()||p.components().any(|c|matches!(c,Component::ParentDir)){return Err(BAD_INPUT)}
    // Caller is trusted app framework getFilesDir only; final component is
    // never symlink-followed, flags require an ordinary directory fd.
    OpenOptions::new().read(true).custom_flags(DIRECTORY|NOFOLLOW|0o4000|0o2000000).open(p).map_err(|_|UNAVAILABLE)
}
#[derive(Clone,Copy)]struct Report{work:renderer::Work,memory:renderer::Memory}
#[derive(Clone,Copy,PartialEq,Eq)]enum Unresolved{NotReady(Status),ReadFailure,UnexpectedReady}
#[derive(Clone,Copy)]struct Token{id:i64,identity:Identity,info:Info,generation:i64,reason:Unresolved}
struct Active{cpu:DurableSession<'static>,active_g:i64,last_g:i64,window_rev:i64,selected:i32,frames:i64,draw:Option<Report>,last_edit:Option<EditReceipt>,token:Option<Token>}
struct State{active:Option<Active>,next_token:i64}
static STATE:Mutex<State>=Mutex::new(State{active:None,next_token:1});
fn lock()->AResult<MutexGuard<'static,State>>{STATE.lock().map_err(|_|INTERNAL)}
fn lease(a:&Active)->AResult<i64>{i64::try_from(a.cpu.info().lease).ok().filter(|&v|v>0).ok_or(INTERNAL)}
fn active(s:&mut State,id:i64)->AResult<&mut Active>{
    if id<=0{return Err(STALE_SESSION)}
    s.active.as_mut().filter(|a|lease(a)==Ok(id)).ok_or(STALE_SESSION)
}
fn guard(a:&Active,rev:i64,op:i64)->AResult<()>{
    let i=a.cpu.info();if u64::try_from(rev)!=Ok(i.live_revision)||u64::try_from(op)!=Ok(i.operation){Err(STALE)}else{Ok(())}
}
type Egl=(usize,usize);
unsafe extern "C"{fn eglGetCurrentContext()->*mut c_void;fn eglGetCurrentDisplay()->*mut c_void;}
fn current()->Option<Egl>{let(d,c)=unsafe{(eglGetCurrentDisplay()as usize,eglGetCurrentContext()as usize)};if d==0||c==0{None}else{Some((d,c))}}
struct Gl{id:i64,g:i64,egl:Egl,renderer:renderer::SectionRenderer,cleanup_failed:bool}
thread_local!{static GL:RefCell<Option<Gl>>=const{RefCell::new(None)}}
fn with_gl<T>(a:&mut Active,g:i64,f:impl FnOnce(&mut Active,&mut Gl)->AResult<T>)->AResult<T>{
    if g<=0||a.active_g!=g{return Err(STALE_CONTEXT)}
    let id=lease(a)?;let egl=current().ok_or(STALE_CONTEXT)?;
    GL.try_with(|tls|{
        let mut gs=tls.try_borrow_mut().map_err(|_|STALE_CONTEXT)?;
        let gl=gs.as_mut().filter(|v|v.id==id&&v.g==g&&v.egl==egl&&!v.cleanup_failed).ok_or(STALE_CONTEXT)?;
        f(a,gl)
    }).map_err(|_|STALE_CONTEXT)?
}
fn open(path:&[u8],create:bool,x:i32,z:i32)->AResult<i64>{
    let frame=Frame::new(Key{x,z},1,0).map_err(|_|BAD_INPUT)?;
    let mut state=lock()?;if state.active.is_some(){return Err(BUSY)}
    let p=policy()?;let dir=files_dir(path)?;
    let cpu=if create{DurableSession::create(dir,&p.reg,frame,OL,p.dl,SEED,WORLD,SPAWN)}
            else{DurableSession::open(dir,&p.reg,frame,OL,p.dl,SEED,WORLD,SPAWN)}.map_err(code)?;
    let a=Active{cpu,active_g:0,last_g:0,window_rev:1,selected:1,frames:0,draw:None,last_edit:None,token:None};
    let id=lease(&a)?;state.active=Some(a);Ok(id)
}
fn create(id:i64,g:i64)->AResult<()>{
    let mut state=lock()?;let a=active(&mut state,id)?;
    if g<=0||a.active_g!=0||g<=a.last_g{return Err(STALE_CONTEXT)}
    let egl=current().ok_or(STALE_CONTEXT)?;
    GL.try_with(|tls|{
        let mut slot=tls.try_borrow_mut().map_err(|_|STALE_CONTEXT)?;
        // Old names are stale only after exact prior generation retired;
        // never attempt GL deletion for those objects in a new context.
        let renderer=renderer::SectionRenderer::new(DRAW_LIMIT).map_err(|_|GL_FAILURE)?;
        *slot=Some(Gl{id,g,egl,renderer,cleanup_failed:false});
        a.active_g=g;a.last_g=g;a.draw=None;a.token=None;Ok(())
    }).map_err(|_|STALE_CONTEXT)?
}
fn frame(id:i64,g:i64,dt:f32,s:f32,f:f32,yaw:f32,pitch:f32,jump:bool,w:i32,h:i32)->AResult<()>{
    if ![dt,s,f,yaw,pitch].iter().all(|v|v.is_finite())||!(0.0..=0.1).contains(&dt)||!(-1.0..=1.0).contains(&s)||!(-1.0..=1.0).contains(&f)||yaw.abs()>std::f32::consts::PI||pitch.abs()>std::f32::consts::PI||!(1..=8192).contains(&w)||!(1..=8192).contains(&h){return Err(BAD_INPUT)}
    let p=policy()?;
    let mut state=lock()?;let a=active(&mut state,id)?;
    with_gl(a,g,|a,gl|{
        let next=a.frames.checked_add(1).ok_or(INTERNAL)?;
        a.draw=None;
        // Actual pose may advance even if later render fails. No rollback
        // claim. All edits are independent explicit ray-only commands.
        a.cpu.movement(dt,s,f,yaw,pitch,jump).map_err(code)?;
        let work=gl.renderer.draw(a.cpu.game(),&p.palette,w,h).map_err(|_|GL_FAILURE)?;
        a.frames=next;a.draw=Some(Report{work,memory:gl.renderer.memory()});Ok(())
    })
}
fn select(id:i64,g:i64,m:i32)->AResult<()>{
    if !(1..=7).contains(&m){return Err(BAD_INPUT)}
    let mut state=lock()?;let a=active(&mut state,id)?;
    with_gl(a,g,|a,_|{a.cpu.select(m).map_err(code)?;a.selected=m;Ok(())})
}
fn edit(id:i64,g:i64,rev:i64,op:i64,window:i64,action:i32)->AResult<()>{
    if rev<=0||!matches!(action,1|2){return Err(BAD_INPUT)}
    let mut state=lock()?;let a=active(&mut state,id)?;
    with_gl(a,g,|a,_|{
        guard(a,rev,op)?;if a.window_rev!=window{return Err(STALE)}
        a.last_edit=None;
        match a.cpu.edit_ray(rev as u64,action as u32).map_err(code)?{
          Some(r)=>{a.last_edit=Some(r);a.draw=None;a.token=None;Ok(())},
          None=>Err(NO_CHANGE),
        }
    })
}
fn move_window(id:i64,g:i64,rev:i64,op:i64,window:i64,x:i32,z:i32,mode:i32)->AResult<()>{
    let c=Frame::new(Key{x,z},1,0).map_err(|_|BAD_INPUT)?.center();
    let mode=match mode{0=>MoveMode::KeepPose,1=>MoveMode::Teleport(SPAWN),_=>return Err(BAD_INPUT)};
    let mut state=lock()?;let a=active(&mut state,id)?;
    with_gl(a,g,|a,_|{
        guard(a,rev,op)?;if a.window_rev!=window{return Err(STALE)}
        if a.cpu.info().blocked.is_some(){return Err(BLOCKED)}
        if a.cpu.info().live_revision!=a.cpu.info().saved_revision{return Err(DIRTY)}
        if a.cpu.game().frame().center()==c&&matches!(mode,MoveMode::KeepPose){return Err(NO_CHANGE)}
        let next=a.window_rev.checked_add(1).ok_or(INTERNAL)?;
        a.cpu.move_window(c,mode).map_err(code)?;a.window_rev=next;a.draw=None;a.last_edit=None;a.token=None;Ok(())
    })
}
fn disk_gate<T>(a:&mut Active,g:i64,f:impl FnOnce(&mut Active)->AResult<T>)->AResult<T>{
    // A paused session has no active GL generation. Explicit disk handling
    // from worker at g=0 is safe; active GL requires exact owning context.
    if g==0&&a.active_g==0{return f(a)}
    with_gl(a,g,|a,_|f(a))
}
fn save(id:i64,g:i64,rev:i64,op:i64,digest:[u8;32])->AResult<()>{
    let mut state=lock()?;let a=active(&mut state,id)?;
    disk_gate(a,g,|a|{
        guard(a,rev,op)?;
        a.token=None;a.cpu.save(rev as u64,digest).map_err(code)?;Ok(())
    })
}
fn reconcile(id:i64,g:i64,rev:i64,op:i64)->AResult<()>{
    let mut state=lock()?;let a=active(&mut state,id)?;
    disk_gate(a,g,|a|{
        guard(a,rev,op)?;
        a.token=None;a.cpu.reconcile(rev as u64,op as u64).map_err(code)?;Ok(())
    })
}
fn discard(id:i64,g:i64,rev:i64,op:i64,confirmed:bool,x:i32,z:i32)->AResult<()>{
    let c=Frame::new(Key{x,z},1,0).map_err(|_|BAD_INPUT)?.center();
    let mut state=lock()?;let a=active(&mut state,id)?;
    disk_gate(a,g,|a|{
        guard(a,rev,op)?;
        let next=a.window_rev.checked_add(1).ok_or(INTERNAL)?;
        a.cpu.discard_reopen(confirmed,rev as u64,op as u64,c,SPAWN).map_err(code)?;
        a.window_rev=next;a.selected=1;a.draw=None;a.last_edit=None;a.token=None;Ok(())
    })
}
fn release(id:i64,g:i64)->AResult<()>{
    let mut state=lock()?;let a=active(&mut state,id)?;
    with_gl(a,g,|a,gl|{
        match gl.renderer.destroy(){
          Ok(())=>{a.active_g=0;a.draw=None;Ok(())},
          Err("wrong GL context")=>Err(STALE_CONTEXT),
          Err(_)=>{gl.cleanup_failed=true;a.draw=None;Err(GL_FAILURE)},
        }
    })?;
    // Successful actual owner-context destroy only. CPU backing of old GL
    // cache released here; no failed cleanup can turn into success by retry.
    GL.try_with(|tls|{if let Ok(mut gs)=tls.try_borrow_mut(){*gs=None}}).map_err(|_|STALE_CONTEXT)?;
    Ok(())
}
fn context_lost(id:i64,g:i64)->AResult<()>{
    // Trusted app GLSurfaceView lifecycle only: Java MUST prove exact prior
    // generation has actually been destroyed/lost (preserveContext=false,
    // onPause returned; or exact replacement onSurfaceCreated). No GL call
    // or fabricated successful deletion; no user-supplied "proof" API.
    let mut state=lock()?;let a=active(&mut state,id)?;
    if g<=0||a.active_g!=g{return Err(STALE_CONTEXT)}
    if GL.try_with(|tls|tls.try_borrow().ok().is_some_and(|slot|slot.as_ref().is_some_and(|gl|gl.id==id&&gl.g==g&&current()==Some(gl.egl)))).unwrap_or(true){return Err(STALE_CONTEXT)}
    // Drop stale local object only when on its thread and no old EGL
    // context is current. A different thread never touches TLS names.
    let _=GL.try_with(|tls|{if let Ok(mut slot)=tls.try_borrow_mut(){if slot.as_ref().is_some_and(|gl|gl.id==id&&gl.g==g){*slot=None}}});
    a.active_g=0;a.draw=None;Ok(())
}
fn close(id:i64,rev:i64,op:i64)->AResult<()>{
    let mut state=lock()?;let a=active(&mut state,id)?;
    guard(a,rev,op)?;
    if a.active_g!=0{return Err(STALE_CONTEXT)}
    let a=state.active.take().ok_or(INTERNAL)?;
    let Active{cpu,active_g,last_g,window_rev,selected,frames,draw,last_edit,token}=a;
    match cpu.try_close(){Ok(())=>Ok(()),Err((cpu,e))=>{state.active=Some(Active{cpu,active_g,last_g,window_rev,selected,frames,draw,last_edit,token});Err(code(e))}}
}
fn unresolved(cpu:&DurableSession<'static>)->AResult<Unresolved>{
    // Same exact durable recovery gate: read-only authoritative primary
    // check, Ready prior/candidate requires explicit reconciliation.
    if cpu.blocked.is_none(){return Err(BAD_INPUT)}
    match cpu.store.load(){
      Err(StoreError::NotReady(s))=>Ok(Unresolved::NotReady(s)),
      Err(_)=>Ok(Unresolved::ReadFailure),
      Ok(l)=>{
        let valid=l.info.identity==cpu.game.delta_identity()&&bounded_readback(&l);
        let old=valid&&l.info.revision==cpu.expected_revision&&l.bytes==cpu.expected&&sha256(&l.bytes)==cpu.expected_digest;
        let candidate=valid&&cpu.pending.as_ref().is_some_and(|p|l.info.revision==p.plan.revision()&&l.bytes==p.plan.bytes()&&sha256(&l.bytes)==p.digest);
        if old||candidate{Err(RECOVERY_RESOLVED)}else{Ok(Unresolved::UnexpectedReady)}
      }
    }
}
fn prepare_abandon(id:i64,rev:i64,op:i64)->AResult<i64>{
    let mut state=lock()?;let serial=state.next_token;let next=serial.checked_add(1).ok_or(INTERNAL)?;
    let a=active(&mut state,id)?;guard(a,rev,op)?;
    let reason=unresolved(&a.cpu)?;
    a.token=Some(Token{id:serial,identity:a.cpu.game.delta_identity(),info:a.cpu.info(),generation:a.last_g,reason});
    state.next_token=next;Ok(serial)
}
fn abandon(id:i64,serial:i64,confirmed:bool)->AResult<()>{
    if !confirmed{return Err(CONFIRM)}
    let mut state=lock()?;let a=active(&mut state,id)?;
    let t=a.token.ok_or(STALE)?;
    if serial<=0||t.id!=serial||t.identity!=a.cpu.game.delta_identity()||t.info!=a.cpu.info()||t.generation!=a.last_g{return Err(STALE)}
    if a.active_g!=0{return Err(STALE_CONTEXT)}
    if unresolved(&a.cpu)?!=t.reason{return Err(STALE)}
    // Discard volatile state and lease. No write/retry/cleanup/fallback.
    state.active=None;Ok(())
}
fn as_i64(v:u64)->AResult<i64>{i64::try_from(v).map_err(|_|INTERNAL)}
fn digest_fields(dst:&mut[i64],d:[u8;32]){
    for(i,c)in d.chunks_exact(8).enumerate(){dst[i]=i64::from_le_bytes(c.try_into().unwrap());}
}
fn info(id:i64)->AResult<[i64;INFO_LEN]>{
    let mut state=lock()?;let a=active(&mut state,id)?;
    let i=a.cpu.info();let g=a.cpu.game();let m=g.memory();let f=g.frame();let c=f.center();
    let mut v=[0;INFO_LEN];
    v[..11].copy_from_slice(&[1,id,a.active_g,a.last_g,as_i64(i.operation)?,as_i64(i.live_revision)?,as_i64(i.saved_revision)?,as_i64(i.last_verified_revision)?,i.delta_entries as i64,match i.blocked{None=>0,Some(BlockReason::Store)=>1,Some(BlockReason::Readback)=>2,Some(BlockReason::Ack)=>3},as_i64(i.pending_revision.unwrap_or(0))?]);
    digest_fields(&mut v[11..15],i.last_verified_digest);if let Some(d)=i.pending_digest{digest_fields(&mut v[15..19],d);}
    v[19..28].copy_from_slice(&[c.x.into(),c.z.into(),i64::from(f.radius()),i64::from(f.layer()),a.window_rev,a.selected.into(),i64::from(i.live_revision!=i.saved_revision),a.frames,i64::from(a.draw.is_some())]);
    if let Some(d)=a.draw{let w=d.work;let m=d.memory;
        v[28..40].copy_from_slice(&[w.stats.known_faces as i64,w.stats.deferred_faces as i64,w.stats.unsupported_cells as i64,w.draws as i64,w.rebuilt as i64,w.hits as i64,w.upload_bytes as i64,m.cached_gpu_payload as i64,m.transient_gpu_payload as i64,m.scratch_backing_bytes as i64,m.entry_backing_bytes as i64,m.entries as i64]);
    }
    v[40..48].copy_from_slice(&[m.resident_count as i64,m.staged_count as i64,m.resident_payload_bytes as i64,m.peak_reserved_payload_bytes as i64,m.metadata_backing_bytes as i64,m.peak_retained_payload_bytes as i64,g.preflight_peak_bytes()as i64,g.delta_backing()as i64]);
    for(k,p)in g.global_position().iter().enumerate(){v[48+k]=p.to_bits()as i64;}
    let(_,yaw,pitch,vertical)=g.pose();v[51..54].copy_from_slice(&[i64::from(yaw.to_bits()),i64::from(pitch.to_bits()),i64::from(vertical.to_bits())]);
    if let Some(e)=a.last_edit{v[54..61].copy_from_slice(&[1,e.key.x.into(),e.key.z.into(),e.key.cell.into(),e.before.into(),e.after.into(),as_i64(e.delta_revision)?]);}
    Ok(v)
}
fn status(f:impl FnOnce()->AResult<()>)->i32{match catch_unwind(AssertUnwindSafe(f)){Ok(Ok(()))=>OK,Ok(Err(e))=>e,Err(_)=>INTERNAL}}
fn scalar(f:impl FnOnce()->AResult<i64>)->i64{match catch_unwind(AssertUnwindSafe(f)){Ok(Ok(v))=>v,Ok(Err(e))=>e.into(),Err(_)=>INTERNAL.into()}}
#[unsafe(no_mangle)]pub unsafe extern "C" fn editable_open(p:*const u8,n:usize,create:bool,x:i32,z:i32)->i64{
 if p.is_null()||n==0||n>4096{return BAD_INPUT.into()}scalar(||open(unsafe{std::slice::from_raw_parts(p,n)},create,x,z))
}
#[unsafe(no_mangle)]pub extern "C" fn editable_renderer_create(s:i64,g:i64)->i32{status(||create(s,g))}
#[unsafe(no_mangle)]pub extern "C" fn editable_frame(s:i64,g:i64,dt:f32,x:f32,z:f32,yaw:f32,pitch:f32,jump:bool,w:i32,h:i32)->i32{status(||frame(s,g,dt,x,z,yaw,pitch,jump,w,h))}
#[unsafe(no_mangle)]pub extern "C" fn editable_select(s:i64,g:i64,m:i32)->i32{status(||select(s,g,m))}
#[unsafe(no_mangle)]pub extern "C" fn editable_edit(s:i64,g:i64,r:i64,o:i64,w:i64,action:i32)->i32{status(||edit(s,g,r,o,w,action))}
#[unsafe(no_mangle)]pub extern "C" fn editable_move(s:i64,g:i64,r:i64,o:i64,w:i64,x:i32,z:i32,m:i32)->i32{status(||move_window(s,g,r,o,w,x,z,m))}
#[unsafe(no_mangle)]pub unsafe extern "C" fn editable_save(s:i64,g:i64,r:i64,o:i64,d:*const u8,n:usize)->i32{if d.is_null()||n!=32{return BAD_INPUT}status(||{let bytes=unsafe{std::slice::from_raw_parts(d,n)};save(s,g,r,o,bytes.try_into().map_err(|_|BAD_INPUT)?)})}
#[unsafe(no_mangle)]pub extern "C" fn editable_reconcile(s:i64,g:i64,r:i64,o:i64)->i32{status(||reconcile(s,g,r,o))}
#[unsafe(no_mangle)]pub extern "C" fn editable_discard(s:i64,g:i64,r:i64,o:i64,confirmed:bool,x:i32,z:i32)->i32{status(||discard(s,g,r,o,confirmed,x,z))}
#[unsafe(no_mangle)]pub extern "C" fn editable_release(s:i64,g:i64)->i32{status(||release(s,g))}
#[unsafe(no_mangle)]pub extern "C" fn editable_context_lost(s:i64,g:i64)->i32{status(||context_lost(s,g))}
#[unsafe(no_mangle)]pub extern "C" fn editable_close(s:i64,r:i64,o:i64)->i32{status(||close(s,r,o))}
#[unsafe(no_mangle)]pub extern "C" fn editable_prepare_abandon(s:i64,r:i64,o:i64)->i64{scalar(||prepare_abandon(s,r,o))}
#[unsafe(no_mangle)]pub extern "C" fn editable_abandon(s:i64,t:i64,confirmed:bool)->i32{status(||abandon(s,t,confirmed))}
#[unsafe(no_mangle)]pub unsafe extern "C" fn editable_info(s:i64,p:*mut i64,n:usize)->i32{if p.is_null()||n!=INFO_LEN{return BAD_INPUT}status(||{let v=info(s)?;unsafe{std::ptr::copy_nonoverlapping(v.as_ptr(),p,n)};Ok(())})}
