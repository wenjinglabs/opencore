// SPDX-License-Identifier: Apache-2.0
//! Actual Mesa host-only original scene service proof, authored data.
#![allow(dead_code)]
mod owner;mod adapter;mod controller;mod world;mod flat_render;
mod materials{include!("materials.rs");}
mod mesh3;mod diagnostic;mod fixtures;mod reference;mod packed_gl;
mod original;mod presenter;mod service;
use owner::{Registry,BudgetLimits,HOT_BYTES,WIRE_BYTES,Key,Entry,Frame,HOT_CELLS,BudgetError};
use original::{Center,Shift,SessionError,MoveToken};
use presenter::{Surface,RenderBudget,RenderMode,RenderError,Receipt};
use service::{SceneService,ServiceError,Lifecycle};
use adapter::TransitionError;
use flat_render::Renderer;
include!("egl_helpers.rs");include!("context.rs");
const PAYLOAD:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
const SMALL:BudgetLimits=BudgetLimits{bytes:18*HOT_BYTES+2*WIRE_BYTES,slots:20,jobs:1};
const V:usize=16384;
const SURFACE:Surface=Surface{width:W,height:H};
fn budgets(cache:u64)->RenderBudget{RenderBudget{vertex_limit:V,proof_scratch_bytes:V*24,diagnostic_scratch_bytes:V*24,
 diagnostic_old_new_gpu_bytes:2*V*24,cache_cpu_bytes:512*1024,cache_gpu_bytes:cache as usize,attachment_bytes:(W*H*16)as usize}}
fn same(a:&Pixels,b:&Pixels){assert_eq!(a.color,b.color);assert_eq!(a.depth,b.depth);}
fn capture(s:&SceneService<'_>,test:&Offscreen)->Pixels{
    let(fb,color,depth)=s.front_handles().expect("complete front");
    // Borrow existing published target names solely for readback through
    // unchanged test depth shader. No target ownership or delete.
    let borrow=Offscreen{scene:fb,capture:test.capture,tex:[color,depth,test.tex[2]],program:test.program,vao:test.vao,uniform:test.uniform};
    unsafe{glBindFramebuffer(FB,fb);}borrow.snapshot()
}
fn compare(s:&mut SceneService<'_>,ref_fb:&Offscreen,flat:&mut Renderer,p:&mesh3::Palette,rev:&mut u64)->(Pixels,Receipt){
    let receipt=s.draw().unwrap();assert!(s.front().unwrap().current);let px=capture(s,ref_fb);
    let session=s.session().unwrap();let scene=session.window().scene_view(W,H).unwrap();
    assert_eq!((receipt.owner_id,receipt.owner_epoch,receipt.scene_revision),(session.owner_id(),session.epoch(),session.revision()));
    let (v,stats)=reference::flat(scene.owner(),scene.anchor().key());*rev+=1;
    ref_fb.begin();flat.draw(&v,*rev,scene.matrix()).unwrap();let exp=ref_fb.snapshot();same(&px,&exp);
    assert_eq!(receipt.sections,18);assert_eq!(v.len(),stats.known_faces as usize*6);assert!(px.depth.chunks_exact(4).any(|q|q!=[255;4]));
    let _=p;
    (px,receipt)
}
#[derive(PartialEq,Eq)]struct State{frame:Frame,epoch:u64,revision:u64,pose:[u32;6],cells:Vec<(Key,Entry,Box<[u16;HOT_CELLS]>)>}
fn state(s:&SceneService<'_>)->State{
 let w=s.session().unwrap();State{frame:w.frame(),epoch:w.epoch(),revision:w.revision(),pose:w.pose().map(f32::to_bits),
 cells:w.frame().keys().map(|k|{let c=w.view(k).unwrap();(k,c.stamp,Box::new(*c.cells))}).collect()}
}
fn unchanged(s:&SceneService<'_>,old:&State){assert!(state(s)==*old);}
fn fill(s:&mut SceneService<'_>,t:MoveToken){let mut n=0;while s.stage_next(t).unwrap(){n+=1;assert!(n<=18)}}
fn initial()->[f32;3]{[19.2,14.001,28.]}
fn spawn(c:Center)->[f32;3]{
 let y=(14-(c.layer*16).rem_euclid(32)).rem_euclid(32)as f32+0.001;
 let z=(12-((c.z-1)*16).rem_euclid(32)).rem_euclid(32)as f32;[19.2,y,z]
}
#[derive(Default)]struct Outcomes{frames:Vec<Pixels>,max_y:f64,walk_calls:usize,cache:usize,diag:usize,gl_failures:usize,stale_fronts:usize,
 memory:presenter::Memory,owner_reserved_peak:usize,owner_metadata_peak:usize}
fn add(out:&mut Outcomes,p:Pixels,r:Receipt){match r.mode{RenderMode::FloatCache=>out.cache+=1,RenderMode::Diagnostic=>out.diag+=1};out.frames.push(p)}
fn route(r:&Registry,cache:u64,fb:&Offscreen,flat:&mut Renderer,p:&mesh3::Palette,rev:&mut u64)->Outcomes{
 let c=Center{x:0,layer:0,z:0};let mut s=SceneService::new(r,41,c,initial(),PAYLOAD,SURFACE,budgets(cache)).unwrap();
 let mut out=Outcomes::default();let(px,rc)=compare(&mut s,fb,flat,p,rev);add(&mut out,px,rc);
 // Actual one-block stair ascent using shared controller; jump pulses
 // periodically while moving right along original corridor. No teleport
 // or force-pose used to claim a vertical crossing.
 let y0=s.session().unwrap().global_position()[1];let mut max_y=y0;
 for tick in 0..900{
    if tick%36==0{s.jump(0.016,1.,0.).unwrap()}else{s.step(0.016,1.,0.).unwrap()}
    out.walk_calls+=1;let pos=s.session().unwrap().global_position();max_y=max_y.max(pos[1]);
    if pos[0]>=12.25{break;}
 }
 for _ in 0..90{s.step(0.016,0.,0.).unwrap();out.walk_calls+=1;max_y=max_y.max(s.session().unwrap().global_position()[1]);}
 let walked=s.session().unwrap().global_position();
 assert!(walked[0]>=12.25&&walked[0]<13.0&&walked[1]>16.5,"stair crossing {walked:?}, max {max_y}");
 out.max_y=max_y;
 let(px,rc)=compare(&mut s,fb,flat,p,rev);add(&mut out,px,rc);
 // Horizontal keep-pose and then vertical keep-pose. Load actual
 // deterministic incoming MCC1 one section per explicit stage.
 for shift in [Shift{dx:1,dy:0,dz:0},Shift{dx:0,dy:1,dz:0}]{
  let old=state(&s);let old_px=capture(&s,fb);let old_global=s.session().unwrap().global_position();
  let t=s.begin_shift(shift).unwrap();assert!(matches!(s.lifecycle(),Lifecycle::Pending{..}));
  assert_eq!(s.commit(t),Err(ServiceError::Session(SessionError::Incomplete)));
  assert_eq!(s.step(0.1,1.,1.),Err(ServiceError::Session(SessionError::Pending)));
  fill(&mut s,t);unchanged(&s,&old);let (pending,rc)=compare(&mut s,fb,flat,p,rev);same(&old_px,&pending);add(&mut out,pending,rc);
  s.commit(t).unwrap();assert_eq!(s.session().unwrap().global_position(),old_global);
  assert!(!s.front().unwrap().current);out.stale_fronts+=1;same(&old_px,&capture(&s,fb));
  // Real GL_INVALID_ENUM injected after back FBO bind but caught before
  // any renderer operation. Old front remains stale; explicit tracked
  // renderer reset permitted. Ambiguous actual draw tested separately.
  s.inject_gl_error_next();
  assert_eq!(s.draw(),Err(ServiceError::Render(RenderError::Gl)));out.gl_failures+=1;assert!(s.renderer_faulted());
  assert!(!s.front().unwrap().current);same(&old_px,&capture(&s,fb));
  assert_eq!(s.draw(),Err(ServiceError::Render(RenderError::Fault)));
  s.reset_renderer().unwrap();let(px,rc)=compare(&mut s,fb,flat,p,rev);add(&mut out,px,rc);
 }
 // Explicit signed far teleport (both horizontal extremes and bottom Y).
 let far=Center{x:1_874_999,layer:-64,z:-1_874_999};let old_px=capture(&s,fb);
 let t=s.begin_teleport(far,spawn(far)).unwrap();fill(&mut s,t);s.commit(t).unwrap();
 assert!(!s.front().unwrap().current);same(&old_px,&capture(&s,fb));out.stale_fronts+=1;
 assert_eq!(s.session().unwrap().center(),far);assert_eq!(s.session().unwrap().pose()[5],0.);
 let(px,rc)=compare(&mut s,fb,flat,p,rev);add(&mut out,px,rc);
 s.look(0.7,-0.3).unwrap();assert!(!s.front().unwrap().current);out.stale_fronts+=1;
 let(px,rc)=compare(&mut s,fb,flat,p,rev);add(&mut out,px,rc);
 // Blocked within chosen target, malformed actual wire, completed cancel,
 // stale token and close-pending refusal preserve exact prior scene and
 // published front. No hidden retry/auto-widen or implicit spawn.
 let old=state(&s);let old_px=capture(&s,fb);
 for shift in [Shift{dx:2,dy:0,dz:0},Shift{dx:0,dy:0,dz:0}]{
  assert_eq!(s.begin_shift(shift),Err(ServiceError::Session(SessionError::Delta)));
  unchanged(&s,&old);same(&old_px,&capture(&s,fb));assert!(s.front().unwrap().current);
 }
 let t=s.begin_teleport(c,[8.5,2.5,8.5]).unwrap();fill(&mut s,t);
 assert_eq!(s.commit(t),Err(ServiceError::Session(SessionError::Transition(TransitionError::Blocked))));unchanged(&s,&old);
 assert!(s.front().unwrap().current);same(&old_px,&capture(&s,fb));s.cancel(t).unwrap();
 let t=s.begin_teleport(c,initial()).unwrap();
 assert_eq!(s.corrupt_stage_for_test(t),Err(ServiceError::Session(SessionError::Transition(TransitionError::Budget(BudgetError::Owner(owner::OwnerError::Codec(owner::codec::Error::Checksum)))))));
 unchanged(&s,&old);
 assert_eq!(s.close(),Err(ServiceError::Pending));fill(&mut s,t);let(px,rc)=compare(&mut s,fb,flat,p,rev);same(&old_px,&px);add(&mut out,px,rc);
 s.cancel(t).unwrap();assert_eq!(s.commit(t),Err(ServiceError::Session(SessionError::Stale)));
 unchanged(&s,&old);assert!(s.front().unwrap().current);same(&old_px,&capture(&s,fb));
 let cp=s.counters();assert_eq!(cp.0.commits,3);assert_eq!(cp.0.cancels,2);assert_eq!(cp.1.complete,out.frames.len()as u64);
 assert_eq!(cp.1.failed,4);let mem=s.memory();assert!(mem.attachment_logical_bytes<=budgets(cache).attachment_bytes);
 assert!(s.session().unwrap().budget().peak_bytes<=PAYLOAD.bytes);
 out.memory=mem;out.owner_reserved_peak=s.session().unwrap().budget().peak_bytes;out.owner_metadata_peak=s.session().unwrap().owner_memory().peak_metadata_bytes;
 assert!(mem.cache_cpu_peak<=budgets(cache).cache_cpu_bytes&&mem.cache_gpu_peak<=budgets(cache).cache_gpu_bytes);
 assert!(mem.diagnostic_scratch_peak<=budgets(cache).diagnostic_scratch_bytes&&mem.diagnostic_gpu_peak<=budgets(cache).diagnostic_old_new_gpu_bytes);
 assert!(mem.proof_scratch_peak<=budgets(cache).proof_scratch_bytes);
 if cache<=512*1024{assert_eq!(out.cache,0);assert!(out.diag>0);assert_eq!(mem.cache_gpu_peak,0)}
 s.close().unwrap();assert_eq!(s.lifecycle(),Lifecycle::Closed);assert!(s.front().is_none());assert_eq!(s.draw(),Err(ServiceError::Closed));assert_eq!(s.memory().attachment_logical_bytes,0);
 out
}
unsafe extern "C"{fn glBindBuffer(target:u32,buffer:u32);}
fn main(){
 let r=fixtures::registry(false);let p=mesh3::Palette::new(&r).unwrap();let ctx=Context::new();let fb=Offscreen::new();let mut flat=Renderer::new().unwrap();flat.resize(W,H);let mut rev=0;
 // Strict signed selected center and initial body before GL creation.
 for bad in [Center{x:1_875_000,layer:0,z:0},Center{x:0,layer:-65,z:0},Center{x:0,layer:63,z:0},Center{x:0,layer:0,z:-1_875_000}]{
  assert!(matches!(SceneService::new(&r,41,bad,initial(),PAYLOAD,SURFACE,budgets(0)),Err(ServiceError::Session(SessionError::Center))));
 }
 for bad in [[8.5,1.,8.5],[f32::NAN,14.001,28.],[0.,14.001,28.]]{
  assert!(SceneService::new(&r,41,Center{x:0,layer:0,z:0},bad,PAYLOAD,SURFACE,budgets(0)).is_err());
 }
 let a=route(&r,1024*1024,&fb,&mut flat,&p,&mut rev);let b=route(&r,512*1024,&fb,&mut flat,&p,&mut rev);
 assert!(a.cache>0,"low configured float cache should fit some scene");assert_eq!(a.frames.len(),b.frames.len());
 for(x,y)in a.frames.iter().zip(&b.frames){same(x,y)}
 assert_eq!(a.walk_calls,b.walk_calls);assert_eq!(a.max_y.to_bits(),b.max_y.to_bits());
 // Actual owner cap refusal before transition, no broader budget retry.
 let c=Center{x:0,layer:0,z:0};let mut s=SceneService::new(&r,41,c,initial(),SMALL,SURFACE,budgets(0)).unwrap();
 let(px,_)=compare(&mut s,&fb,&mut flat,&p,&mut rev);let old=state(&s);
 assert_eq!(s.begin_teleport(Center{x:100,layer:0,z:100},initial()),Err(ServiceError::Session(SessionError::Transition(TransitionError::Budget(BudgetError::Budget)))));
 unchanged(&s,&old);same(&px,&capture(&s,&fb));s.close().unwrap();
 flat.destroy();fb.destroy();ctx.destroy();
 // Separate actual EGL context for deliberate cleanup uncertainty. A
 // genuine GL error during destroy must never be converted to later
 // apparent successful reset/close. Keep exact front, then known context
 // retirement outside service, no cross-context delete.
 let ctx=Context::new();let fb=Offscreen::new();
 let mut broken=SceneService::new(&r,41,c,initial(),PAYLOAD,SURFACE,budgets(0)).unwrap();
 broken.draw().unwrap();let old=capture(&broken,&fb);unsafe{glBindBuffer(0xdead,0)}
 assert_eq!(broken.reset_renderer(),Err(ServiceError::Render(RenderError::RetirementUncertain)));
 assert_eq!(broken.reset_renderer(),Err(ServiceError::Render(RenderError::RetirementUncertain)));
 assert_eq!(broken.close(),Err(ServiceError::Render(RenderError::RetirementUncertain)));
 assert_eq!(broken.draw(),Err(ServiceError::Render(RenderError::RetirementUncertain)));
 same(&old,&capture(&broken,&fb));fb.destroy();ctx.destroy();drop(broken);
 // Separate target-retirement error: renderer already explicitly retired,
 // so injected actual error is observed at framebuffer/texture cleanup.
 // Old target names invalidated, receipt must no longer appear current.
 let ctx=Context::new();let mut gone=SceneService::new(&r,41,c,initial(),PAYLOAD,SURFACE,budgets(0)).unwrap();
 gone.draw().unwrap();gone.reset_renderer().unwrap();assert!(gone.front().unwrap().current);
 unsafe{glBindBuffer(0xdead,0)}
 assert_eq!(gone.close(),Err(ServiceError::Render(RenderError::RetirementUncertain)));
 assert!(gone.front().is_none());assert!(gone.front_handles().is_none());
 assert_eq!(gone.close(),Err(ServiceError::Render(RenderError::RetirementUncertain)));
 ctx.destroy();drop(gone);
 // Actual GL error delivered INSIDE the diagnostic back-frame draw,
 // potentially after clear/upload. Do not republish partial back or
 // claim discarded renderer cleanup verified. Exact stale front remains,
 // same-context draw/reset/close all refused until known context retirement.
 let ctx=Context::new();let fb=Offscreen::new();
 let mut ambiguous=SceneService::new(&r,41,c,initial(),PAYLOAD,SURFACE,budgets(0)).unwrap();
 ambiguous.draw().unwrap();let old=capture(&ambiguous,&fb);ambiguous.look(0.5,0.2).unwrap();
 assert!(!ambiguous.front().unwrap().current);ambiguous.inject_gl_error_during_draw();
 assert_eq!(ambiguous.draw(),Err(ServiceError::Render(RenderError::RetirementUncertain)));
 assert!(!ambiguous.front().unwrap().current);same(&old,&capture(&ambiguous,&fb));
 assert_eq!(ambiguous.reset_renderer(),Err(ServiceError::Render(RenderError::RetirementUncertain)));
 assert_eq!(ambiguous.draw(),Err(ServiceError::Render(RenderError::RetirementUncertain)));
 assert_eq!(ambiguous.close(),Err(ServiceError::Render(RenderError::RetirementUncertain)));
 fb.destroy();ctx.destroy();drop(ambiguous);
 println!("{{\"scope\":\"synthetic_original_3d_service_mesa\",\"route_frames_per_policy\":{},\"exact_pixels_per_policy\":{},\"walk_steps\":{},\"max_actual_global_feet_y\":{},\"low_cap_cache_frames\":{},\"low_cap_diagnostic_frames\":{},\"lower_cap_diagnostic_frames\":{},\"predraw_gl_error_front_preserved\":{},\"ambiguous_draw_front_preserved\":1,\"stale_front_checks\":{},\"retirement_uncertainty_refusals\":10,\"logical_attachment_bytes\":{},\"owner_budget_bytes\":{},\"owner_reserved_peak\":{},\"owner_metadata_peak\":{},\"proof_scratch_peak\":{},\"proof_inline_metadata\":{},\"cache_cpu_peak\":{},\"cache_gpu_peak\":{},\"cache_gpu_cap\":{},\"diagnostic_scratch_peak\":{},\"diagnostic_gpu_old_plus_new_peak\":{},\"lower_cap_cache_gpu_peak\":{},\"lower_cap_diagnostic_scratch_peak\":{},\"lower_cap_diagnostic_gpu_peak\":{}}}",
 a.frames.len(),a.frames.len()*W as usize*H as usize,a.walk_calls,a.max_y,a.cache,a.diag,b.diag,a.gl_failures+b.gl_failures,a.stale_fronts+b.stale_fronts,(W*H*16)as usize,PAYLOAD.bytes,
 a.owner_reserved_peak.max(b.owner_reserved_peak),a.owner_metadata_peak.max(b.owner_metadata_peak),a.memory.proof_scratch_peak.max(b.memory.proof_scratch_peak),a.memory.proof_inline_metadata,
 a.memory.cache_cpu_peak,a.memory.cache_gpu_peak,1024*1024,a.memory.diagnostic_scratch_peak,a.memory.diagnostic_gpu_peak,
 b.memory.cache_gpu_peak,b.memory.diagnostic_scratch_peak,b.memory.diagnostic_gpu_peak);
}
