// SPDX-License-Identifier: Apache-2.0
//! Exact new selective epoch proof study. Actual canonical independent
//! RO/D224 scene, proof-only and complete actual fixed-size pbuffer draw.
#![allow(dead_code)]
mod owner;mod adapter;mod controller;mod world;mod flat_render;
mod materials{include!("materials.rs");}
mod mesh3;mod diagnostic;mod fixtures;mod reference;mod packed_gl;
mod original;mod presenter;
#[cfg(editable_route)]mod delta;
#[cfg(editable_route)]mod generator;
use owner::{Registry,BudgetLimits,HOT_BYTES,WIRE_BYTES};
use original::{OriginalSession,Center};
use presenter::{Presenter,Surface,RenderBudget,RenderMode,Receipt};
use flat_render::Renderer;
use std::{alloc::{GlobalAlloc,Layout,System},sync::atomic::{AtomicUsize,Ordering::Relaxed},time::Instant,io::{BufWriter,Write},fs::File};
include!("egl_helpers.rs");include!("context.rs");
static LIVE:AtomicUsize=AtomicUsize::new(0);static PEAK:AtomicUsize=AtomicUsize::new(0);static REQUESTS:AtomicUsize=AtomicUsize::new(0);static REALLOCS:AtomicUsize=AtomicUsize::new(0);
struct Meter;
fn add(n:usize){let v=LIVE.fetch_add(n,Relaxed)+n;PEAK.fetch_max(v,Relaxed);}
unsafe impl GlobalAlloc for Meter{
 unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){REQUESTS.fetch_add(1,Relaxed);add(l.size())}p}
 unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){REQUESTS.fetch_add(1,Relaxed);add(l.size())}p}
 unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{System.dealloc(p,l)};LIVE.fetch_sub(l.size(),Relaxed);}
 unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{let q=unsafe{System.realloc(p,l,n)};if !q.is_null(){REALLOCS.fetch_add(1,Relaxed);if n>=l.size(){add(n-l.size())}else{LIVE.fetch_sub(l.size()-n,Relaxed);}}q}
}
#[global_allocator]static ALLOC:Meter=Meter;
#[repr(C)]struct Ts{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(clock:i32,t:*mut Ts)->i32;}
fn cpu(c:i32)->u64{let mut t=Ts{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(c,&mut t)},0);t.sec as u64*1_000_000_000+t.nsec as u64}
const PAYLOAD:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
const C:Center=Center{x:-1,layer:-2,z:-1};const FEET:[f32;3]=[8.2,16.001,12.2];const V:usize=16384;
fn registry()->Registry{let mut a=adapter::ORIGINAL.to_vec();a.push(materials::UNSUPPORTED);Registry::new(&a).unwrap()}
fn budget(cache:bool)->RenderBudget{RenderBudget{vertex_limit:V,proof_scratch_bytes:V*24,diagnostic_scratch_bytes:V*24,diagnostic_old_new_gpu_bytes:2*V*24,cache_cpu_bytes:512*1024,cache_gpu_bytes:if cache{2*1024*1024}else{0},attachment_bytes:(W*H*16)as usize}}
fn spawn(c:Center)->[f32;3]{[19.2,(14-(c.layer*16).rem_euclid(32)).rem_euclid(32)as f32+0.001,(12-((c.z-1)*16).rem_euclid(32)).rem_euclid(32)as f32]}
fn far(i:usize)->Center{let x=if i%2==0{-1_874_999+i as i32}else{1_874_999-i as i32};Center{x,z:-x,layer:if i%2==0{-64+i as i32%16}else{62-i as i32%16}}}
fn make<'a>(r:&'a Registry,f:bool)->OriginalSession<'a>{
 let feet=if f{spawn(C)}else{FEET};
 #[cfg(not(editable_route))]{OriginalSession::new(r,41,C,feet,PAYLOAD).unwrap()}
 #[cfg(editable_route)]{let id=generator::identity(r,41,[0x26;16]).unwrap();let d=delta::Delta::new(id,generator::limits(128).unwrap()).unwrap();OriginalSession::new_editable(r,C,feet,PAYLOAD,d).unwrap()}
}
fn capture(p:&Presenter,q:&Offscreen)->Pixels{let(fb,color,depth)=p.front_handles().unwrap();let b=Offscreen{scene:fb,capture:q.capture,tex:[color,depth,q.tex[2]],program:q.program,vao:q.vao,uniform:q.uniform};unsafe{glBindFramebuffer(FB,fb)};b.snapshot()}
fn emit(w:&mut Option<BufWriter<File>>,d:&mut u64,v:u64){*d=(*d^v).wrapping_mul(0x100000001b3);if let Some(w)=w{w.write_all(&v.to_le_bytes()).unwrap()}}
fn inspect(s:&OriginalSession<'_>,r:Option<Receipt>,bytes:usize,w:&mut Option<BufWriter<File>>,d:&mut u64,all:bool){
 emit(w,d,bytes as u64);
 if let Some(r)=r{for v in [r.sequence,r.owner_id,r.owner_epoch,r.scene_revision,r.sections as u64,r.draws as u64,r.hits as u64,r.rebuilds as u64,r.upload_bytes as u64,if r.mode==RenderMode::FloatCache{1}else{2}]{emit(w,d,v)}}
 for v in [s.owner_id(),s.epoch(),s.revision()]{emit(w,d,v)}
 for v in s.pose(){emit(w,d,v.to_bits()as u64)}
 for v in s.global_position(){emit(w,d,v.to_bits())}
 for k in s.frame().keys(){let a=s.view(k).unwrap();for v in [k.x as u32 as u64,k.y as u32 as u64,k.z as u32 as u64,a.stamp.owner_id,a.stamp.generation,a.stamp.revision,a.stamp.metadata_revision,u64::from(a.stamp.dirty),u64::from(a.stamp.pinned),a.stamp.payload_tag as u64]{emit(w,d,v)}if all{for &x in a.cells{emit(w,d,x as u64)}}}
 #[cfg(editable_route)]{emit(w,d,s.delta().unwrap().revision());emit(w,d,s.saved_revision().unwrap());if all{let v=s.delta().unwrap().encode(&generator::base).unwrap();emit(w,d,v.len()as u64);for x in v{emit(w,d,x as u64)}}}
}
fn main(){
 let a:Vec<_>=std::env::args().collect();let mode=a[1].as_str();let exact=a.len()==3;
 let proof=mode.starts_with("proof-");let edit=mode.contains("edit");let jumpfar=mode.contains("far");let warm=!(edit||jumpfar);let cached=mode.ends_with("cache");
 assert!(matches!(mode,"proof-edit"|"proof-far"|"draw-edit-cache"|"draw-edit-diag"|"draw-far-diag"|"draw-warm-cache"));
 if edit{assert!(cfg!(editable_route));}
 let frames=if exact{if warm{12}else{10}}else{if proof&&edit{128}else if proof||jumpfar{12}else if edit{24}else{32}};
 let mut wire=if exact{Some(BufWriter::new(File::create(&a[2]).unwrap()))}else{None};
 let r=registry();let ctx=Context::new();let mut s=make(&r,jumpfar);let mut p=Presenter::new(&r,Surface{width:W,height:H},budget(cached)).unwrap();
 if proof{p.preflight_probe(&s).unwrap();}
 else{for _ in 0..3{p.draw(&s).unwrap();}}
 #[cfg(editable_route)]if edit{s.look(0.,1.50).unwrap();s.select_edit(7).unwrap();}
 let mut visual=if exact&&!proof{let fb=Offscreen::new();let mut flat=Renderer::new().unwrap();flat.resize(W,H);Some((fb,flat))}else{None};
 let mut rows=Vec::with_capacity(frames);let mut digest=0xcbf29ce484222325u64;
 for i in 0..frames{
  if jumpfar{let c=far(i);let t=s.begin_teleport(c,spawn(c)).unwrap();let mut n=0;while s.stage_next(t).unwrap(){n+=1;}assert_eq!(n,18);s.commit(t).unwrap();}
  else if edit{
   #[cfg(editable_route)]{let before=s.pose().map(f32::to_bits);let rev=s.delta().unwrap().revision();let action=if i%2==0{1}else{2};
   let got=s.edit_ray(rev,action).unwrap().expect("actual stamped ray");assert_eq!(got.after,if action==1{0}else{7});assert_eq!(got.delta_revision,rev+1);assert_eq!(s.pose().map(f32::to_bits),before);}
  }else{s.look(if i%3==0{-0.018}else{0.012},if i%4==0{0.008}else{-0.003}).unwrap();}
  let base=LIVE.load(Relaxed);PEAK.store(base,Relaxed);let ac=REQUESTS.load(Relaxed);let rr=REALLOCS.load(Relaxed);
  let start=Instant::now();let t0=cpu(3);let p0=cpu(2);
  let (receipt,proof_bytes)=if proof{(None,p.preflight_probe(std::hint::black_box(&s)).unwrap())}else{(Some(p.draw(std::hint::black_box(&s)).unwrap()),0)};
  let proc=cpu(2)-p0;let thread=cpu(3)-t0;let wall=start.elapsed().as_nanos()as u64;
  let alloc=REQUESTS.load(Relaxed)-ac;let realloc=REALLOCS.load(Relaxed)-rr;let extra=PEAK.load(Relaxed)-base;let live=LIVE.load(Relaxed);let mem=p.memory();
  let bytes=if proof{proof_bytes}else{p.preflight_probe(&s).unwrap()};
  if let Some(rc)=receipt{assert_eq!(rc.sections,18);assert_eq!((rc.owner_id,rc.owner_epoch,rc.scene_revision),(s.owner_id(),s.epoch(),s.revision()));assert!(p.front_status(&s).unwrap().current);
   if cached{assert_eq!(rc.mode,RenderMode::FloatCache)}else{assert_eq!(rc.mode,RenderMode::Diagnostic)}
   if warm{assert_eq!((rc.hits,rc.rebuilds,rc.upload_bytes,alloc,realloc),(18,0,0,0,0));}
  }
  if proof{assert_eq!((alloc,realloc,extra),(1,0,393216));}
  if exact{
   assert_eq!(p.independent_proof(&s),bytes);
   if let Some((fb,flat))=&mut visual{let got=capture(&p,fb);let sv=s.window().scene_view(W,H).unwrap();let(v,st)=reference::flat(sv.owner(),sv.anchor().key());assert_eq!(v.len(),st.known_faces as usize*6);fb.begin();flat.draw(&v,(i+1)as u64,sv.matrix()).unwrap();let want=fb.snapshot();assert_eq!(got.color,want.color);assert_eq!(got.depth,want.depth);
    let w=wire.as_mut().unwrap();w.write_all(&got.color).unwrap();w.write_all(&got.depth).unwrap();}
  }
  inspect(&s,receipt,bytes,&mut wire,&mut digest,exact||i+1==frames);
  let (draws,hits,rebuilds,uploads,selected)=receipt.map_or((0,0,0,0,0),|r|(r.draws,r.hits,r.rebuilds,r.upload_bytes,if r.mode==RenderMode::FloatCache{1}else{2}));
  rows.push((thread,proc,wall,alloc,realloc,extra,live,mem.proof_scratch_peak,bytes,draws,hits,rebuilds,uploads,selected));
 }
 p.close().unwrap();if let Some(w)=wire.as_mut(){w.flush().unwrap()}
 for(i,(t,pr,w,a,r,x,l,m,b,d,h,reb,u,sel))in rows.into_iter().enumerate(){println!("{mode},{i},{t},{pr},{w},{a},{r},{x},{l},{m},{b},{d},{h},{reb},{u},{sel},{digest:016x}")}
 ctx.destroy();
}
