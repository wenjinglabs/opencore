// SPDX-License-Identifier: Apache-2.0
//! Isolated read-only Android streaming preview JNI core. One active CPU
//! session, one shared Game controller, explicit renderer generations.
#[path="../../section-payload-owner/owner.rs"]mod owner;
#[path="../../voxel-opt/native/world.rs"]pub mod world;
#[path="../../signed-section-game/controller.rs"]mod controller;
#[path="../../signed-section-game/section_play.rs"]mod section_play;
#[path="../../streaming-playable-host/mesh.rs"]mod mesh;
#[path="../../streaming-playable-host/renderer.rs"]mod renderer;
use owner::{Key,Registry,Format,Limits as OwnerLimits,HOT_BYTES,CELLS,codec::{ColdSection,MAX_BYTES}};
use section_play::{Session,Frame,MoveMode,ORIGINAL};
use renderer::{SectionRenderer,Limits,Work,Memory};
use std::{sync::{Mutex,MutexGuard,OnceLock},cell::RefCell,ffi::c_void,panic::{catch_unwind,AssertUnwindSafe}};
pub const OK:i32=0;pub const BAD_INPUT:i32=-1;pub const STALE_SESSION:i32=-2;pub const BUSY:i32=-3;
pub const STALE_CONTEXT:i32=-4;pub const MOVE_REFUSED:i32=-5;pub const GL_FAILURE:i32=-6;
pub const INTERNAL:i32=-7;pub const NO_CHANGE:i32=-8;
type R<T>=Result<T,i32>;
const RADIUS:u8=1;const AREA:usize=9;const LAYER:i32=0;
const SPAWN:[f32;3]=[8.5,1.01,8.5];
const OWNER_LIMIT:OwnerLimits=OwnerLimits{max_owned_payloads:2*AREA+1,max_owned_payload_bytes:2*AREA*HOT_BYTES+MAX_BYTES};
// <=256 floor cells + 8 pillars * 4 cells =288 opaque cells/section.
// Even all six faces ×6 vertices =10,368; cap 12,288 never truncates.
const DRAW_LIMIT:Limits=Limits{max_sections:AREA,max_cache_entries:AREA,max_cached_bytes:2*1024*1024,max_scratch_vertices:12_288};
pub const INFO_LEN:usize=35;
struct Policy{registry:Registry,palette:mesh::Palette,ids:[u16;8]}
static POLICY:OnceLock<R<Policy>>=OnceLock::new();
fn policy()->R<&'static Policy>{
    POLICY.get_or_init(||{
        let registry=Registry::new(&ORIGINAL).map_err(|_|INTERNAL)?;
        let mut ids=[0;8];for(i,line)in ORIGINAL.iter().enumerate(){ids[i]=registry.parse_line(line).map_err(|_|INTERNAL)?.raw();}
        let palette=mesh::Palette::new(&registry).map_err(|_|INTERNAL)?;
        Ok(Policy{registry,palette,ids})
    }).as_ref().map_err(|e|*e)
}
/// Immutable global-coordinate generation; no dependence on window anchor,
/// no assets or files, explicit seed. Center 5..11 is always clear above floor.
fn mix(seed:i32,x:i32,z:i32)->u32{
    let mut v=(seed as u32)^(x as u32).wrapping_mul(0x9e3779b1)^(z as u32).wrapping_mul(0x85ebca77);
    v^=v>>16;v=v.wrapping_mul(0x7feb352d);v^=v>>15;v=v.wrapping_mul(0x846ca68b);v^(v>>16)
}
fn generated_id(seed:i32,x:i32,y:i32,z:i32)->usize{
    if y==0{return 1+(mix(seed,x.div_euclid(4),z.div_euclid(4))%6)as usize}
    let(lx,lz)=(x.rem_euclid(16),z.rem_euclid(16));
    let pillar=matches!((lx,lz),(2,2)|(2,7)|(2,13)|(7,2)|(7,13)|(13,2)|(13,7)|(13,13));
    if pillar&&y>0{
        let h=1+(mix(seed,x,z)%4)as i32;
        if y<h{return 5}if y==h{return if mix(seed^0x1753,x,z)&1==0{6}else{7}}
    }
    0
}
struct Prepared{sections:Vec<(Key,ColdSection)>,bytes:usize}
impl Prepared{
    fn refs(&self)->Vec<(Key,&[u8])>{self.sections.iter().map(|(k,v)|(*k,v.bytes())).collect()}
}
fn prepare(p:&Policy,old:Option<Frame>,target:Frame,seed:i32)->R<Prepared>{
    let mut sections=Vec::new();sections.try_reserve_exact(AREA).map_err(|_|INTERNAL)?;
    let c=target.center();let mut total=0usize;
    for x in c.x-1..=c.x+1{for z in c.z-1..=c.z+1{
        let k=Key{x,z};if old.is_some_and(|f|f.contains(k)){continue}
        let origin=[x.checked_mul(16).ok_or(INTERNAL)?,0,z.checked_mul(16).ok_or(INTERNAL)?];
        let raw:[u16;CELLS]=std::array::from_fn(|i|p.ids[generated_id(seed,origin[0]+(i%16)as i32,(i/256)as i32,origin[2]+((i/16)%16)as i32)]);
        let encoded=ColdSection::encode(&p.registry,p.registry.fingerprint(),origin,&raw).map_err(|_|INTERNAL)?;
        total=total.checked_add(encoded.bytes().len()).ok_or(INTERNAL)?;
        if total>AREA*MAX_BYTES{return Err(INTERNAL)}
        sections.push((k,encoded));
    }}
    Ok(Prepared{sections,bytes:total})
}
#[derive(Clone,Copy)]struct DrawReport{work:Work,memory:Memory}
struct Active{
    id:i64,seed:i32,game:Session<'static,true>,revision:i64,active_generation:i64,last_generation:i64,
    frames:i64,draw:Option<DrawReport>,peak_input:usize,
}
struct State{next:i64,active:Option<Active>}
static STATE:Mutex<State>=Mutex::new(State{next:1,active:None});
fn lock()->R<MutexGuard<'static,State>>{STATE.lock().map_err(|_|INTERNAL)}
fn session(s:&mut State,id:i64)->R<&mut Active>{
    if id<=0{return Err(STALE_SESSION)}
    s.active.as_mut().filter(|a|a.id==id).ok_or(STALE_SESSION)
}
type Egl=(usize,usize);
unsafe extern "C"{fn eglGetCurrentContext()->*mut c_void;fn eglGetCurrentDisplay()->*mut c_void;}
fn current()->Option<Egl>{let(d,c)=unsafe{(eglGetCurrentDisplay()as usize,eglGetCurrentContext()as usize)};if d==0||c==0{None}else{Some((d,c))}}
struct Gl{id:i64,generation:i64,egl:Egl,renderer:SectionRenderer}
thread_local!{static GL:RefCell<Option<Gl>>=const{RefCell::new(None)}}
fn with_gl<T>(a:&mut Active,generation:i64,f:impl FnOnce(&mut Active,&mut Gl)->R<T>)->R<T>{
    if generation<=0||a.active_generation!=generation{return Err(STALE_CONTEXT)}
    let egl=current().ok_or(STALE_CONTEXT)?;
    GL.try_with(|tls|{
        let mut g=tls.try_borrow_mut().map_err(|_|STALE_CONTEXT)?;
        let g=g.as_mut().filter(|g|g.id==a.id&&g.generation==generation&&g.egl==egl).ok_or(STALE_CONTEXT)?;
        f(a,g)
    }).map_err(|_|STALE_CONTEXT)?
}
fn open(seed:i32,x:i32,z:i32)->R<i64>{
    let target=Frame::new(Key{x,z},RADIUS,LAYER).map_err(|_|BAD_INPUT)?;
    let mut s=lock()?;if s.active.is_some(){return Err(BUSY)}
    let id=s.next;let next=id.checked_add(1).ok_or(INTERNAL)?;
    let p=policy()?;let src=prepare(p,None,target,seed)?;
    let game=Session::<true>::load(&p.registry,target,OWNER_LIMIT,Format::Mcc1,&src.refs(),SPAWN).map_err(|_|INTERNAL)?;
    if game.memory().resident_count!=AREA||game.memory().staged_count!=0||!game.clear_body(){return Err(INTERNAL)}
    s.active=Some(Active{id,seed,game,revision:1,active_generation:0,last_generation:0,frames:0,draw:None,peak_input:src.bytes});s.next=next;
    Ok(id)
}
fn create(id:i64,generation:i64)->R<()>{
    if generation<=0{return Err(BAD_INPUT)}
    let mut state=lock()?;let a=session(&mut state,id)?;
    if a.active_generation!=0||generation<=a.last_generation{return Err(STALE_CONTEXT)}
    let egl=current().ok_or(STALE_CONTEXT)?;
    GL.try_with(|tls|{
        let mut slot=tls.try_borrow_mut().map_err(|_|STALE_CONTEXT)?;
        // EGL generation boundary: after explicit abandon of old context,
        // never delete stale names even if opaque current handles recycled.
        // A successful release already removed the old slot.
        let renderer=SectionRenderer::new(DRAW_LIMIT).map_err(|_|GL_FAILURE)?;
        *slot=Some(Gl{id,generation,egl,renderer});
        a.active_generation=generation;a.last_generation=generation;a.draw=None;Ok(())
    }).map_err(|_|STALE_CONTEXT)?
}
fn frame(id:i64,generation:i64,dt:f32,s:f32,f:f32,yaw:f32,pitch:f32,w:i32,h:i32)->R<()>{
    if ![dt,s,f,yaw,pitch].iter().all(|v|v.is_finite())||!(0.0..=0.1).contains(&dt)||!(-1.0..=1.0).contains(&s)||!(-1.0..=1.0).contains(&f)||yaw.abs()>std::f32::consts::PI||pitch.abs()>std::f32::consts::PI||!(1..=8192).contains(&w)||!(1..=8192).contains(&h){return Err(BAD_INPUT)}
    let mut state=lock()?;let a=session(&mut state,id)?;
    with_gl(a,generation,|a,g|{
        let next=a.frames.checked_add(1).ok_or(INTERNAL)?;
        let p=policy()?;
        // No placement/removal/jump actions are exposed. Read-only movement.
        // Wrong context rejected BEFORE touching controller.
        match a.game.step(dt,s,f,yaw,pitch,0){Ok(false)=>{},Ok(true)|Err(_)=>{a.draw=None;return Err(INTERNAL)}}
        let work=match g.renderer.draw(&a.game,&p.palette,w,h){Ok(v)=>v,Err(_)=>{a.draw=None;return Err(GL_FAILURE)}};
        a.frames=next;a.draw=Some(DrawReport{work,memory:g.renderer.memory()});Ok(())
    })
}
fn move_window(id:i64,generation:i64,x:i32,z:i32,mode:i32)->R<()>{
    let target=Frame::new(Key{x,z},RADIUS,LAYER).map_err(|_|BAD_INPUT)?;
    let mode=match mode{0=>MoveMode::KeepPose,1=>MoveMode::Teleport(SPAWN),_=>return Err(BAD_INPUT)};
    let mut state=lock()?;let a=session(&mut state,id)?;
    with_gl(a,generation,|a,_|{
        let old=a.game.frame();
        if old.center()==target.center()&&matches!(mode,MoveMode::KeepPose){return Err(NO_CHANGE)}
        let rev=a.revision.checked_add(1).ok_or(INTERNAL)?;
        let p=policy()?;let src=prepare(p,Some(old),target,a.seed)?;
        // Exact same transactional controller: no fallible app operation after
        // commit. Rejection preserves old published window/pose/revision.
        a.game.move_window(target.center(),mode,Format::Mcc1,&src.refs()).map_err(|_|MOVE_REFUSED)?;
        a.revision=rev;a.peak_input=a.peak_input.max(src.bytes);a.draw=None;Ok(())
    })
}
fn release(id:i64,generation:i64)->R<()>{
    let mut state=lock()?;let a=session(&mut state,id)?;
    if generation<=0||a.active_generation!=generation{return Err(STALE_CONTEXT)}
    let egl=current().ok_or(STALE_CONTEXT)?;
    GL.try_with(|tls|{
        let mut slot=tls.try_borrow_mut().map_err(|_|STALE_CONTEXT)?;
        if !slot.as_ref().is_some_and(|g|g.id==id&&g.generation==generation&&g.egl==egl){return Err(STALE_CONTEXT)}
        let mut g=slot.take().ok_or(STALE_CONTEXT)?;
        let result=g.renderer.destroy().map_err(|_|GL_FAILURE);
        // Even a GL failure retires this exact generation; no unsafe retry.
        a.active_generation=0;a.draw=None;result
    }).map_err(|_|STALE_CONTEXT)?
}
fn abandon(id:i64,generation:i64)->R<()>{
    let mut state=lock()?;let a=session(&mut state,id)?;
    if generation<=0||a.active_generation!=generation{return Err(STALE_CONTEXT)}
    a.active_generation=0;a.draw=None;
    // No GL activity here. Caller retires/destroys old EGL generation. Its
    // TLS object is dropped by thread exit or replaced at next creation.
    Ok(())
}
fn close(id:i64)->R<()>{
    let mut state=lock()?;let a=session(&mut state,id)?;
    // Require explicit owner-context release or caller-declared lost/retired
    // context abandonment. Never silently invalidate a live GL generation.
    if a.active_generation!=0{return Err(STALE_CONTEXT)}
    state.active=None;Ok(())
}
fn info(id:i64)->R<[i64;INFO_LEN]>{
    let mut state=lock()?;let a=session(&mut state,id)?;let game=&a.game;let m=game.memory();let f=game.frame();let c=f.center();
    let mut v=[0;INFO_LEN];
    v[..15].copy_from_slice(&[1,a.id,a.active_generation,a.revision,RADIUS.into(),LAYER.into(),c.x.into(),c.z.into(),m.resident_count as i64,m.staged_count as i64,m.resident_payload_bytes as i64,m.peak_reserved_payload_bytes as i64,a.peak_input as i64,i64::from(a.draw.is_some()),a.frames]);
    if let Some(d)=a.draw{let w=d.work;let m=d.memory;v[15..27].copy_from_slice(&[w.stats.known_faces as i64,w.stats.deferred_faces as i64,w.stats.unsupported_cells as i64,w.draws as i64,w.rebuilt as i64,w.hits as i64,w.upload_bytes as i64,m.cached_gpu_payload as i64,m.transient_gpu_payload as i64,m.scratch_backing_bytes as i64,m.entry_backing_bytes as i64,m.entries as i64]);}
    let pos=game.global_position();for i in 0..3{v[27+i]=pos[i].to_bits()as i64;}
    let(_,yaw,pitch,_)=game.pose();v[30]=i64::from(yaw.to_bits());v[31]=i64::from(pitch.to_bits());
    v[32]=m.metadata_backing_bytes as i64;v[33]=m.peak_retained_payload_bytes as i64;v[34]=game.preflight_peak_bytes()as i64;
    Ok(v)
}
fn status(f:impl FnOnce()->R<()>)->i32{match catch_unwind(AssertUnwindSafe(f)){Ok(Ok(()))=>OK,Ok(Err(e))=>e,Err(_)=>INTERNAL}}
#[unsafe(no_mangle)]pub extern "C" fn streaming_open(seed:i32,x:i32,z:i32)->i64{
    match catch_unwind(AssertUnwindSafe(||open(seed,x,z))){Ok(Ok(id))=>id,Ok(Err(e))=>i64::from(e),Err(_)=>i64::from(INTERNAL)}
}
#[unsafe(no_mangle)]pub extern "C" fn streaming_create(id:i64,g:i64)->i32{status(||create(id,g))}
#[unsafe(no_mangle)]pub extern "C" fn streaming_frame(id:i64,g:i64,dt:f32,s:f32,f:f32,yaw:f32,pitch:f32,w:i32,h:i32)->i32{status(||frame(id,g,dt,s,f,yaw,pitch,w,h))}
#[unsafe(no_mangle)]pub extern "C" fn streaming_move(id:i64,g:i64,x:i32,z:i32,mode:i32)->i32{status(||move_window(id,g,x,z,mode))}
#[unsafe(no_mangle)]pub extern "C" fn streaming_release(id:i64,g:i64)->i32{status(||release(id,g))}
#[unsafe(no_mangle)]pub extern "C" fn streaming_abandon(id:i64,g:i64)->i32{status(||abandon(id,g))}
#[unsafe(no_mangle)]pub extern "C" fn streaming_close(id:i64)->i32{status(||close(id))}
#[unsafe(no_mangle)]pub unsafe extern "C" fn streaming_info(id:i64,dst:*mut i64,count:usize)->i32{
    if dst.is_null()||count!=INFO_LEN{return BAD_INPUT}
    status(||{let v=info(id)?;unsafe{std::ptr::copy_nonoverlapping(v.as_ptr(),dst,INFO_LEN)};Ok(())})
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn exact_read_only_overlap_and_movement(){
        let p=policy().unwrap();let f=Frame::new(Key{x:-1,z:-1},RADIUS,LAYER).unwrap();let src=prepare(p,None,f,2027).unwrap();
        let mut game=Session::<true>::load(&p.registry,f,OWNER_LIMIT,Format::Mcc1,&src.refs(),SPAWN).unwrap();
        let mut prior=Vec::new();for x in -2..=0{for z in -2..=0{
            let k=Key{x,z};let v=game.view(k).unwrap();prior.push((k,v.stamp,*v.cells));
        }}
        for i in 0..1024{assert!(!game.step(0.1,if i%64<32{0.2}else{-0.2},0.5,0.03,0.0,0).unwrap());assert!(game.clear_body());}
        for(k,stamp,raw)in &prior{let v=game.view(*k).unwrap();assert_eq!(v.stamp,*stamp);assert_eq!(v.cells,raw);assert!(!game.entry(*k).unwrap().dirty);}
        game.move_window(f.center(),MoveMode::Teleport(SPAWN),Format::Mcc1,&[]).unwrap();
        let target=Frame::new(Key{x:0,z:-1},RADIUS,LAYER).unwrap();let incoming=prepare(p,Some(f),target,2027).unwrap();
        assert_eq!(incoming.sections.len(),3);let old_pos=game.global_position();
        game.move_window(target.center(),MoveMode::KeepPose,Format::Mcc1,&incoming.refs()).unwrap();
        assert_eq!(game.global_position(),old_pos);let mut overlap=0;
        for(k,stamp,raw)in &prior{if target.contains(*k){let v=game.view(*k).unwrap();assert_eq!(v.stamp,*stamp);assert_eq!(v.cells,raw);overlap+=1;}}
        assert_eq!(overlap,6);
        let far=Frame::new(Key{x:1874999,z:-1874999},RADIUS,LAYER).unwrap();let incoming=prepare(p,Some(target),far,2027).unwrap();
        assert_eq!(incoming.sections.len(),9);game.move_window(far.center(),MoveMode::Teleport(SPAWN),Format::Mcc1,&incoming.refs()).unwrap();
        assert!(game.clear_body());assert_eq!(game.frame(),far);assert_eq!(game.memory().resident_count,9);
    }
    #[test]fn generated_exact_bounds(){
        let p=policy().unwrap();for(seed,x,z)in [(0,-1,-1),(i32::MIN,-1_874_999,1_874_999),(i32::MAX,1_874_999,-1_874_999),(2027,0,0)]{
            let f=Frame::new(Key{x,z},RADIUS,LAYER).unwrap();let src=prepare(p,None,f,seed).unwrap();
            assert_eq!(src.sections.len(),AREA);assert!(src.bytes<=AREA*MAX_BYTES);
            let game=Session::<true>::load(&p.registry,f,OWNER_LIMIT,Format::Mcc1,&src.refs(),SPAWN).unwrap();
            assert!(game.clear_body());assert_eq!(game.memory().resident_count,AREA);
            for dx in -1..=1{for dz in -1..=1{let k=Key{x:x+dx,z:z+dz};let v=game.view(k).unwrap();let mut n=0;for(i,&raw)in v.cells.iter().enumerate(){let o=[k.x*16+(i%16)as i32,(i/256)as i32,k.z*16+((i/16)%16)as i32];let id=generated_id(seed,o[0],o[1],o[2]);assert_eq!(raw,p.ids[id]);n+=usize::from(id!=0);}assert!(n<=288);}}
        }
    }
}
