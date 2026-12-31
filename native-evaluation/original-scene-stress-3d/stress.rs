// SPDX-License-Identifier: Apache-2.0
//! Deterministic host-only sustained original scene service stress.
#![allow(dead_code)]
mod owner;mod adapter;mod controller;mod world;mod flat_render;
mod materials{include!("materials.rs");}
mod mesh3;mod diagnostic;mod fixtures;mod reference;mod packed_gl;
mod original;mod presenter;mod service;
use owner::{Registry,BudgetLimits,HOT_BYTES,WIRE_BYTES,Key,Entry,HOT_CELLS,BudgetError};
use original::{Center,Shift,SessionError,MoveToken,Terrain};
use presenter::{Surface,RenderBudget,RenderMode,RenderError,Receipt,Memory};
use service::{SceneService,ServiceError,Lifecycle};
use adapter::TransitionError;
use flat_render::Renderer;
use std::{alloc::{GlobalAlloc,Layout,System},sync::atomic::{AtomicUsize,Ordering::Relaxed},time::Instant};
include!("egl_helpers.rs");include!("context.rs");
// Counts requested Rust System allocations only. C EGL/Mesa, stack, allocator
// metadata, fragmentation/RSS, GPU physical memory and other processes excluded.
// System.realloc observes only net requested live on success, not its internal
// transient old/new allocation overlap. No concurrent Rust workers in this harness.
// No logger/allocation/lock/FFI in these hooks beyond System itself.
struct Meter;
static LIVE:AtomicUsize=AtomicUsize::new(0);
static PEAK:AtomicUsize=AtomicUsize::new(0);
fn add(n:usize){let old=LIVE.fetch_add(n,Relaxed);PEAK.fetch_max(old+n,Relaxed);}
unsafe impl GlobalAlloc for Meter{
 unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){add(l.size())}p}
 unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){add(l.size())}p}
 unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{System.dealloc(p,l)};LIVE.fetch_sub(l.size(),Relaxed);}
 unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{let q=unsafe{System.realloc(p,l,n)};if !q.is_null(){if n>=l.size(){add(n-l.size())}else{LIVE.fetch_sub(l.size()-n,Relaxed);}}q}
}
#[global_allocator]static ALLOC:Meter=Meter;
fn live()->usize{LIVE.load(Relaxed)}
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(clock:i32,t:*mut Timespec)->i32;}
fn cpu()->u64{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(2,&mut t)},0);assert!(t.sec>=0&&(0..1_000_000_000).contains(&t.nsec));t.sec as u64*1_000_000_000+t.nsec as u64}
#[derive(Clone,Copy,Debug,Default)]struct Time{cpu_ns:u64,wall_ns:u64}
struct Clock{c:u64,w:Instant}
impl Clock{fn start()->Self{let w=Instant::now();let c=cpu();Self{c,w}}fn stop(self)->Time{Time{cpu_ns:cpu()-self.c,wall_ns:self.w.elapsed().as_nanos() as u64}}}
impl Time{fn add(&mut self,t:Time){self.cpu_ns+=t.cpu_ns;self.wall_ns+=t.wall_ns;}}
const PAYLOAD:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
const SMALL:BudgetLimits=BudgetLimits{bytes:18*HOT_BYTES+2*WIRE_BYTES,slots:20,jobs:1};
const V:usize=16384;const SURFACE:Surface=Surface{width:W,height:H};const DT:f32=1./60.;
const N:usize=3600;const DRAW_EVERY:usize=15;const SEGMENT:usize=600;const FRAME_COUNT:usize=1+N/DRAW_EVERY+8*(N/SEGMENT);
const CENTERS:[Center;6]=[
 Center{x:0,layer:0,z:0},Center{x:-101,layer:2,z:99},
 Center{x:1_874_998,layer:-64,z:-1_874_998},Center{x:-1_874_998,layer:60,z:1_874_997},
 Center{x:101,layer:-4,z:-99},Center{x:0,layer:0,z:0},
];
fn budgets(cache:usize)->RenderBudget{RenderBudget{vertex_limit:V,proof_scratch_bytes:V*24,diagnostic_scratch_bytes:V*24,
 diagnostic_old_new_gpu_bytes:2*V*24,cache_cpu_bytes:512*1024,cache_gpu_bytes:cache,attachment_bytes:(W*H*16)as usize}}
fn same(a:&Pixels,b:&Pixels){assert_eq!(a.color,b.color);assert_eq!(a.depth,b.depth);}
fn capture(s:&SceneService<'_>,test:&Offscreen)->Pixels{
 let(fb,color,depth)=s.front_handles().expect("complete front");
 let borrow=Offscreen{scene:fb,capture:test.capture,tex:[color,depth,test.tex[2]],program:test.program,vao:test.vao,uniform:test.uniform};
 unsafe{glBindFramebuffer(FB,fb);}borrow.snapshot()
}
#[derive(Clone,Copy,PartialEq,Eq,Debug)]struct Trace{center:Center,epoch:u64,revision:u64,pose:[u32;6],global:[u64;3]}
fn trace(s:&SceneService<'_>)->Trace{let w=s.session().unwrap();Trace{center:w.center(),epoch:w.epoch(),revision:w.revision(),pose:w.pose().map(f32::to_bits),global:w.global_position().map(f64::to_bits)}}
#[derive(PartialEq,Eq)]struct Exact{trace:Trace,cells:Vec<(Key,Entry,Box<[u16;HOT_CELLS]>)>}
fn exact(s:&SceneService<'_>)->Exact{let w=s.session().unwrap();Exact{trace:trace(s),cells:w.frame().keys().map(|k|{let c=w.view(k).unwrap();(k,c.stamp,Box::new(*c.cells))}).collect()}}
fn unchanged(s:&SceneService<'_>,old:&Exact){let w=s.session().unwrap();assert_eq!(trace(s),old.trace);assert_eq!(w.frame().keys().count(),old.cells.len());
 for(k,stamp,raw)in &old.cells{let v=w.view(*k).unwrap();assert_eq!(v.stamp,*stamp);assert_eq!(v.cells,raw.as_ref());}}
fn verify_world(s:&SceneService<'_>,terrain:Terrain)->usize{
 let w=s.session().unwrap();let mut n=0;assert_eq!(w.frame().keys().count(),18);
 for k in w.frame().keys(){let v=w.view(k).unwrap();assert_eq!(v.stamp.key,k);assert!(!v.stamp.dirty&&!v.stamp.pinned);
  for(i,&raw)in v.cells.iter().enumerate(){assert_eq!(raw,terrain.raw(k.x*16+(i%16)as i32,k.y*16+(i/256)as i32,k.z*16+((i/16)%16)as i32));n+=1}
 }n
}
fn verify_body(s:&SceneService<'_>){
 let w=s.session().unwrap();let p=w.pose();assert!(p.iter().all(|x|x.is_finite()));assert!(w.window().clear_body());
 let f=w.local_frame();let pt=[p[0],p[1],p[2]];assert!(!f.wall(pt));
 let a=f.anchor();assert_eq!(w.global_position(),std::array::from_fn(|i|f64::from(a[i])+f64::from(p[i])));
 let(lo,hi)=controller::body_cells(pt);for y in lo[1]..=hi[1]{for x in lo[0]..=hi[0]{for z in lo[2]..=hi[2]{assert_eq!(w.cell([x,y,z]),controller::CellKind::KnownAir)}}}
}
fn spawn(c:Center)->[f32;3]{
 let y=(14-(c.layer*16).rem_euclid(32)).rem_euclid(32)as f32+0.001;
 let z=(12-((c.z-1)*16).rem_euclid(32)).rem_euclid(32)as f32;[19.2,y,z]
}
fn normalize(s:&mut SceneService<'_>){let p=s.session().unwrap().pose();let yaw=if p[3]>std::f32::consts::PI{std::f32::consts::TAU-p[3]}else{-p[3]};s.look(yaw,p[4]).unwrap();let p=s.session().unwrap().pose();assert_eq!((p[3],p[4]),(0.,0.));}
#[derive(Clone,Copy,Debug)]struct Row{tick:usize,receipt:Receipt,t:Time,live_before:usize,live_after:usize,trace:Trace}
#[derive(Default)]struct Stats{
 frame_cache:usize,frame_diag:usize,selections:u64,draws:u64,hits:u64,rebuilds:u64,upload_bytes:u64,
 exact_pixels:usize,exact_cells:usize,step_count:usize,turns:usize,jumps:usize,climbs:usize,shifts:usize,teleports:usize,
 invalid:usize,pending_checks:usize,stale_checks:usize,hot_memory_checks:usize,
 step_time:Time,turn_time:Time,transition_time:Time,draw_time:Time,
 owner_peak:usize,owner_meta_peak:usize,mem:Memory,rust_ready_peak:usize,rust_op_peak:usize,rust_baseline:usize,
}
fn check_budget(s:&SceneService<'_>,st:&mut Stats,cap:usize,ready:bool){
 let w=s.session().unwrap();let b=w.budget();let o=w.owner_memory();let m=s.memory();let limits=budgets(cap);
 assert_eq!(b.limits,PAYLOAD);assert!(b.current_bytes<=PAYLOAD.bytes&&b.peak_bytes<=PAYLOAD.bytes&&b.peak_slots<=PAYLOAD.slots&&b.peak_jobs<=PAYLOAD.jobs);
 assert_eq!(o.resident_payloads,18);assert_eq!(o.resident_bytes,18*HOT_BYTES);
 if ready{assert_eq!((b.current_bytes,b.current_slots,b.current_jobs),(18*HOT_BYTES,18,0));assert_eq!(o.staged_payloads,0);assert_eq!(o.staged_bytes,0);}
 assert_eq!(m.attachment_logical_bytes,limits.attachment_bytes);assert!(m.cache_cpu_peak<=limits.cache_cpu_bytes&&m.cache_gpu_peak<=limits.cache_gpu_bytes);
 assert!(m.diagnostic_scratch_peak<=limits.diagnostic_scratch_bytes&&m.diagnostic_gpu_peak<=limits.diagnostic_old_new_gpu_bytes&&m.proof_scratch_peak<=limits.proof_scratch_bytes);
 st.owner_peak=st.owner_peak.max(b.peak_bytes);st.owner_meta_peak=st.owner_meta_peak.max(o.peak_metadata_bytes);st.mem=m;
}
fn stage_all(s:&mut SceneService<'_>,tok:MoveToken,st:&mut Stats,cap:usize,measure:bool){
 let mut n=0;loop{let timer=Clock::start();let more=s.stage_next(tok).unwrap();let time=timer.stop();if measure{st.transition_time.add(time)}if !more{break}n+=1;assert!(n<=18);check_budget(s,st,cap,false)}
 assert!(matches!(s.lifecycle(),Lifecycle::Pending{staged,total} if staged==total));
}
fn transition(s:&mut SceneService<'_>,move_to:Option<Center>,shift:Option<Shift>,terrain:Terrain,st:&mut Stats,cap:usize){
 let old=exact(s);let old_receipt=s.front();let p=s.session().unwrap().pose();let global=s.session().unwrap().global_position();
 let timer=Clock::start();
 let t=if let Some(c)=move_to{s.begin_teleport(c,spawn(c)).unwrap()}else{s.begin_shift(shift.unwrap()).unwrap()};
 st.transition_time.add(timer.stop());assert!(matches!(s.lifecycle(),Lifecycle::Pending{..}));stage_all(s,t,st,cap,true);
 // Service begin/stage/commit calls timed individually. Budget, exact data
 // and image checks are excluded from accumulated transition time.
 unchanged(s,&old);assert_eq!(s.front(),old_receipt);
 let timer=Clock::start();s.commit(t).unwrap();st.transition_time.add(timer.stop());
 let w=s.session().unwrap();assert_eq!(w.epoch(),old.trace.epoch+1);assert_eq!(w.revision(),old.trace.revision+1);
 assert_eq!(w.pose()[3..5].iter().map(|x|x.to_bits()).collect::<Vec<_>>(),p[3..5].iter().map(|x|x.to_bits()).collect::<Vec<_>>());
 if let Some(c)=move_to{assert_eq!(w.center(),c);assert_eq!(&w.pose()[..3],&spawn(c));assert_eq!(w.pose()[5],0.);st.teleports+=1;}
 else{assert_eq!(w.global_position(),global);assert_eq!(w.pose()[5].to_bits(),p[5].to_bits());let d=shift.unwrap();assert_eq!(w.center(),Center{x:old.trace.center.x+d.dx,layer:old.trace.center.layer+d.dy,z:old.trace.center.z+d.dz});st.shifts+=1}
 if let Some(f)=s.front(){assert!(!f.current);assert_eq!(Some(f.receipt),old_receipt.map(|x|x.receipt));st.stale_checks+=1}
 verify_body(s);st.exact_cells+=verify_world(s,terrain);check_budget(s,st,cap,true);
}
fn render(s:&mut SceneService<'_>,fb:&Offscreen,flat:&mut Renderer,flat_rev:&mut u64,st:&mut Stats,rows:&mut Vec<Row>,tick:usize,cap:usize){
 let before=live();PEAK.store(before,Relaxed);let timer=Clock::start();let rc=s.draw().unwrap();let t=timer.stop();let after=live();
 st.draw_time.add(t);st.rust_ready_peak=st.rust_ready_peak.max(after);st.rust_op_peak=st.rust_op_peak.max(PEAK.load(Relaxed));
 // Same epoch+mode repeated full frame must not grow Rust-owned backing.
 if let Some(prev)=rows.last(){if prev.receipt.owner_epoch==rc.owner_epoch&&prev.receipt.mode==rc.mode{assert_eq!(after,prev.live_after);st.hot_memory_checks+=1}}
 assert_eq!(s.front().unwrap().receipt,rc);assert!(s.front().unwrap().current);
 let w=s.session().unwrap();let view=w.window().scene_view(W,H).unwrap();assert_eq!((rc.owner_id,rc.owner_epoch,rc.scene_revision),(w.owner_id(),w.epoch(),w.revision()));assert_eq!(rc.sections,18);
 let actual=capture(s,fb);let(v,stats)=reference::flat(view.owner(),view.anchor().key());assert_eq!(v.len(),stats.known_faces as usize*6);*flat_rev+=1;
 fb.begin();flat.draw(&v,*flat_rev,view.matrix()).unwrap();same(&actual,&fb.snapshot());
 st.exact_pixels+=(W*H)as usize;st.draws+=rc.draws as u64;st.hits+=rc.hits as u64;st.rebuilds+=rc.rebuilds as u64;st.upload_bytes+=rc.upload_bytes as u64;
 match rc.mode{RenderMode::FloatCache=>st.frame_cache+=1,RenderMode::Diagnostic=>st.frame_diag+=1};
 rows.push(Row{tick,receipt:rc,t,live_before:before,live_after:after,trace:trace(s)});check_budget(s,st,cap,true);
}
fn adversarial(s:&mut SceneService<'_>,fb:&Offscreen,st:&mut Stats,cap:usize,segment:usize){
 let old=exact(s);let old_px=capture(s,fb);let old_front=s.front().unwrap();assert!(old_front.current);
 let mut denied=0;
 for d in [Shift{dx:2,dy:0,dz:0},Shift{dx:0,dy:0,dz:0}]{
  assert_eq!(s.begin_shift(d),Err(ServiceError::Session(SessionError::Delta)));denied+=1;unchanged(s,&old);
 }
 assert!(s.begin_teleport(Center{x:1_875_000,layer:0,z:0},[19.2,14.001,28.]).is_err());denied+=1;
 let p=s.session().unwrap().pose();assert!(s.teleport_current([f32::NAN,p[1],p[2]]).is_err());denied+=1;
 let mut c=CENTERS[(segment+1)%CENTERS.len()];if c==s.session().unwrap().center(){c=CENTERS[1]}let b=s.begin_teleport(c,[8.5,2.5,8.5]).unwrap();stage_all(s,b,st,cap,false);
 assert_eq!(s.commit(b),Err(ServiceError::Session(SessionError::Transition(TransitionError::Blocked))));denied+=1;
 unchanged(s,&old);assert_eq!(s.front(),Some(old_front));same(&old_px,&capture(s,fb));s.cancel(b).unwrap();
 let t=s.begin_teleport(c,spawn(c)).unwrap();
 assert_eq!(s.commit(t),Err(ServiceError::Session(SessionError::Incomplete)));denied+=1;
 for a in [s.step(DT,1.,1.),s.look(0.1,0.1),s.jump(DT,1.,0.),s.teleport_current([p[0],p[1],p[2]])]{
  assert_eq!(a,Err(ServiceError::Session(SessionError::Pending)));denied+=1;st.pending_checks+=1
 }
 assert_eq!(s.close(),Err(ServiceError::Pending));denied+=1;st.pending_checks+=1;
 assert_eq!(s.corrupt_stage_for_test(t),Err(ServiceError::Session(SessionError::Transition(TransitionError::Budget(BudgetError::Owner(owner::OwnerError::Codec(owner::codec::Error::Checksum)))))));denied+=1;
 stage_all(s,t,st,cap,false);unchanged(s,&old);assert_eq!(s.front(),Some(old_front));same(&old_px,&capture(s,fb));
 s.cancel(t).unwrap();assert_eq!(s.commit(t),Err(ServiceError::Session(SessionError::Stale)));denied+=1;
 unchanged(s,&old);assert_eq!(s.front(),Some(old_front));same(&old_px,&capture(s,fb));
 st.invalid+=denied;check_budget(s,st,cap,true);
}
fn run(r:&Registry,cap:usize,expected:Option<&[Trace]>,traces:&mut Vec<Trace>,rows:&mut Vec<Row>)->Stats{
 let ctx=Context::new();let fb=Offscreen::new();let mut flat=Renderer::new().unwrap();flat.resize(W,H);let mut flat_rev=0;
 let before_service=live();
 let mut s=SceneService::new(r,41,CENTERS[0],spawn(CENTERS[0]),PAYLOAD,SURFACE,budgets(cap)).unwrap();
 let terrain=Terrain::new(r,41).unwrap();let mut st=Stats{rust_baseline:before_service,..Stats::default()};st.exact_cells+=verify_world(&s,terrain);
 render(&mut s,&fb,&mut flat,&mut flat_rev,&mut st,rows,0,cap);
 let(mut climbed,mut max_y)=(false,s.session().unwrap().global_position()[1]);
 for tick in 1..=N{
  let segment=(tick-1)/SEGMENT;let k=(tick-1)%SEGMENT;
  if k==0{if segment!=0{transition(&mut s,Some(CENTERS[segment]),None,terrain,&mut st,cap);}
   normalize(&mut s);climbed=false;max_y=s.session().unwrap().global_position()[1];
  }
  // Deliberate stair traverse in every segment; actual controller step.
  let mut strafe=0.;let mut forward=0.;let mut jump=false;
  if k<330&&!climbed{
   strafe=1.;jump=k%36==0;
   let target=f64::from(CENTERS[segment].x*16)+12.25;
   if s.session().unwrap().global_position()[0]>=target{climbed=true;strafe=0.;jump=false}
  }
  if k==330{let pos=s.session().unwrap().global_position();assert!(climbed&&pos[1]>=f64::from(CENTERS[segment].layer*16)+16.5,"climb {segment} {pos:?} max={max_y}");st.climbs+=1}
  // At settled stairs move exact three-axis and single-axis overlaps,
  // reversing before further walking. z direction follows the actual
  // modulo corridor coordinate; avoid unrepresentable changes by using
  // known exact currently unchanged integer-z, sub-16 rebases.
  if [340,360,380,400].contains(&k){
   let z=if s.session().unwrap().pose()[2]>=16.{1}else{-1};
   let d=match k{340=>Shift{dx:1,dy:1,dz:z},360=>Shift{dx:1,dy:0,dz:0},380=>Shift{dx:0,dy:1,dz:0},_=>Shift{dx:0,dy:0,dz:z}};
   transition(&mut s,None,Some(d),terrain,&mut st,cap);
   render(&mut s,&fb,&mut flat,&mut flat_rev,&mut st,rows,tick,cap);
   transition(&mut s,None,Some(Shift{dx:-d.dx,dy:-d.dy,dz:-d.dz}),terrain,&mut st,cap);
   render(&mut s,&fb,&mut flat,&mut flat_rev,&mut st,rows,tick,cap);
  }
  // Mixed bounded subsequent turns/forward/back/sideways/jump.
  if k>=420{
   if k%30==0{let timer=Clock::start();s.look(if k%60==0{0.42}else{-0.19},if k%60==0{-0.17}else{0.11}).unwrap();st.turn_time.add(timer.stop());st.turns+=1;}
   match k/30%4{0=>{strafe=0.4;forward=0.6},1=>{strafe=-0.4;forward=0.6},2=>{strafe=0.0;forward=-0.7},_=>{strafe=0.6;forward=0.0}}
   jump=k%43==0;
  }
  let timer=Clock::start();if jump{s.jump(DT,strafe,forward).unwrap();st.jumps+=1}else{s.step(DT,strafe,forward).unwrap();}st.step_time.add(timer.stop());st.step_count+=1;
  max_y=max_y.max(s.session().unwrap().global_position()[1]);verify_body(&s);
  let tr=trace(&s);if let Some(exp)=expected{assert_eq!(tr,exp[tick-1],"tick {tick}")}else{traces.push(tr)}
  if tick%DRAW_EVERY==0{render(&mut s,&fb,&mut flat,&mut flat_rev,&mut st,rows,tick,cap);
   if k==SEGMENT-1{adversarial(&mut s,&fb,&mut st,cap,segment)}
  }
  check_budget(&s,&mut st,cap,true);
 }
 assert_eq!(st.step_count,N);assert_eq!(st.climbs,CENTERS.len());assert_eq!(st.teleports,CENTERS.len()-1);assert_eq!(st.shifts,8*CENTERS.len());
 let (c,rc)=s.counters();assert_eq!(c.commits,(st.teleports+st.shifts)as u64);assert_eq!(rc.complete,rows.len()as u64);assert_eq!(rc.failed,0);
 assert_eq!(rc.cache_frames,st.frame_cache as u64);assert_eq!(rc.diagnostic_frames,st.frame_diag as u64);assert_eq!(rows.len(),FRAME_COUNT);
 st.selections=rc.switches;assert_eq!(st.selections,1+rows.windows(2).filter(|p|p[0].receipt.mode!=p[1].receipt.mode).count()as u64);
 assert!(st.hot_memory_checks>100);assert_eq!(c.cancels,2*CENTERS.len() as u64);
 let before_close=live();s.close().unwrap();assert_eq!(s.lifecycle(),Lifecycle::Closed);assert!(s.front().is_none());assert!(s.front_handles().is_none());
 assert_eq!(s.draw(),Err(ServiceError::Closed));assert_eq!(s.step(DT,0.,0.),Err(ServiceError::Closed));
 assert_eq!(s.memory().attachment_logical_bytes,0);assert_eq!(s.memory().renderer_cpu_named,0);assert_eq!(s.memory().renderer_logical_gpu_live,0);
 drop(s);assert_eq!(live(),before_service,"Rust allocation must return after exact service close/drop; last live={before_close}");
 flat.destroy();fb.destroy();ctx.destroy();st
}
fn retirement(r:&Registry)->usize{
 // Dedicated extra context and low owner cap failures, no production changes.
 let ctx=Context::new();let fb=Offscreen::new();let mut s=SceneService::new(r,41,CENTERS[0],spawn(CENTERS[0]),SMALL,SURFACE,budgets(0)).unwrap();
 let q=s.draw().unwrap();let old=exact(&s);let px=capture(&s,&fb);
 assert_eq!(s.begin_teleport(CENTERS[2],spawn(CENTERS[2])),Err(ServiceError::Session(SessionError::Transition(TransitionError::Budget(BudgetError::Budget)))));
 unchanged(&s,&old);assert_eq!(s.front().unwrap().receipt,q);same(&px,&capture(&s,&fb));
 s.look(0.1,0.2).unwrap();assert!(!s.front().unwrap().current);s.inject_gl_error_next();
 assert_eq!(s.draw(),Err(ServiceError::Render(RenderError::Gl)));same(&px,&capture(&s,&fb));s.reset_renderer().unwrap();
 s.draw().unwrap();let px=capture(&s,&fb);s.look(0.1,0.1).unwrap();s.inject_gl_error_during_draw();
 assert_eq!(s.draw(),Err(ServiceError::Render(RenderError::RetirementUncertain)));assert!(!s.front().unwrap().current);same(&px,&capture(&s,&fb));
 for e in [s.reset_renderer(),s.close()]{assert_eq!(e,Err(ServiceError::Render(RenderError::RetirementUncertain)));}
 assert_eq!(s.draw(),Err(ServiceError::Render(RenderError::RetirementUncertain)));fb.destroy();ctx.destroy();assert!(s.front().is_none());drop(s);7
}
fn output(cap:usize,s:&Stats,rows:&[Row]){
 for row in rows{let r=row.receipt;println!("{{\"type\":\"draw\",\"cap\":{},\"tick\":{},\"sequence\":{},\"epoch\":{},\"revision\":{},\"mode\":\"{}\",\"sections\":{},\"draws\":{},\"hits\":{},\"rebuilds\":{},\"upload_bytes\":{},\"cpu_ns\":{},\"wall_ns\":{},\"rust_live_before\":{},\"rust_live_after\":{}}}",
 cap,row.tick,r.sequence,r.owner_epoch,r.scene_revision,if r.mode==RenderMode::FloatCache{"cache"}else{"diagnostic"},r.sections,r.draws,r.hits,r.rebuilds,r.upload_bytes,row.t.cpu_ns,row.t.wall_ns,row.live_before,row.live_after)}
 println!("{{\"type\":\"summary\",\"cap\":{},\"ticks\":{},\"turns\":{},\"jumps\":{},\"climbs\":{},\"shifts\":{},\"teleports\":{},\"invalid\":{},\"pending_checks\":{},\"stale_checks\":{},\"exact_cells\":{},\"exact_pixels\":{},\"hot_memory_checks\":{},\"frames_cache\":{},\"frames_diagnostic\":{},\"mode_selections\":{},\"draws\":{},\"hits\":{},\"rebuilds\":{},\"upload_bytes\":{},\"step_cpu_ns\":{},\"step_wall_ns\":{},\"turn_cpu_ns\":{},\"turn_wall_ns\":{},\"transition_cpu_ns\":{},\"transition_wall_ns\":{},\"draw_cpu_ns\":{},\"draw_wall_ns\":{},\"owner_peak\":{},\"owner_metadata_peak\":{},\"proof_peak\":{},\"proof_metadata\":{},\"cache_cpu_peak\":{},\"cache_gpu_peak\":{},\"diagnostic_cpu_peak\":{},\"diagnostic_gpu_peak\":{},\"attachment_bytes\":{},\"rust_baseline\":{},\"rust_ready_peak\":{},\"rust_draw_peak\":{},\"rust_ready_delta_peak\":{},\"rust_draw_delta_peak\":{},\"service_rust_close_exact\":true}}",
 cap,s.step_count,s.turns,s.jumps,s.climbs,s.shifts,s.teleports,s.invalid,s.pending_checks,s.stale_checks,s.exact_cells,s.exact_pixels,s.hot_memory_checks,s.frame_cache,s.frame_diag,s.selections,s.draws,s.hits,s.rebuilds,s.upload_bytes,
 s.step_time.cpu_ns,s.step_time.wall_ns,s.turn_time.cpu_ns,s.turn_time.wall_ns,s.transition_time.cpu_ns,s.transition_time.wall_ns,s.draw_time.cpu_ns,s.draw_time.wall_ns,
 s.owner_peak,s.owner_meta_peak,s.mem.proof_scratch_peak,s.mem.proof_inline_metadata,s.mem.cache_cpu_peak,s.mem.cache_gpu_peak,s.mem.diagnostic_scratch_peak,s.mem.diagnostic_gpu_peak,s.mem.attachment_logical_bytes,s.rust_baseline,s.rust_ready_peak,s.rust_op_peak,s.rust_ready_peak-s.rust_baseline,s.rust_op_peak-s.rust_baseline);
}
fn main(){
 let mut args=std::env::args();let _=args.next();let reverse=match args.next().as_deref(){None=>false,Some("--low-first")=>true,Some(_)=>panic!("only --low-first supported")};assert!(args.next().is_none());drop(args);
 let caps=if reverse{[512*1024,1024*1024]}else{[1024*1024,512*1024]};
 // Warm Rust stdout once before entering any allocation baselines.
 println!("{{\"type\":\"metadata\",\"schema\":1,\"policy_order\":[{},{}],\"ticks_per_second\":60,\"draw_every_ticks\":{},\"logical_checkpoints_seconds\":[15,30,60],\"width\":{},\"height\":{},\"clock\":\"process_cpu_and_monotonic_wall_ns\",\"scope\":\"host_mesa_offscreen_not_displayed_fps\"}}",caps[0],caps[1],DRAW_EVERY,W,H);
 let r=fixtures::registry(false);let mut traces=Vec::with_capacity(N);let mut unused=Vec::new();let mut a=Vec::with_capacity(FRAME_COUNT);let mut b=Vec::with_capacity(FRAME_COUNT);
 let x=run(&r,caps[0],None,&mut traces,&mut a);let y=run(&r,caps[1],Some(&traces),&mut unused,&mut b);
 assert_eq!(traces.len(),N);assert_eq!(x.climbs,y.climbs);assert_eq!((x.step_count,x.turns,x.jumps,x.teleports,x.shifts,x.invalid,x.pending_checks,x.stale_checks,x.exact_cells,x.exact_pixels),(y.step_count,y.turns,y.jumps,y.teleports,y.shifts,y.invalid,y.pending_checks,y.stale_checks,y.exact_cells,y.exact_pixels));
 let(high,low)=if reverse{(&y,&x)}else{(&x,&y)};
 assert!(high.frame_cache>0&&high.frame_diag>0);assert_eq!(low.frame_cache,0);
 for(i,j)in a.iter().zip(&b){assert_eq!((i.tick,i.receipt.owner_epoch,i.receipt.scene_revision),(j.tick,j.receipt.owner_epoch,j.receipt.scene_revision));assert_eq!(i.trace,j.trace);}
 output(caps[0],&x,&a);output(caps[1],&y,&b);
 let n=retirement(&r);println!("{{\"type\":\"end\",\"pose_parity_ticks\":{},\"frame_pose_parity\":{},\"retirement_and_cap_checks\":{},\"status\":\"ok\"}}",N,FRAME_COUNT,n);
}
