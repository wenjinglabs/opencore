// SPDX-License-Identifier: Apache-2.0
//! Exact same real read-only OriginalSession workloads, old vs common
//! optional editor None. Host CPU only, no Android FPS/energy inference.
#![allow(dead_code)]
mod owner;mod adapter;mod controller;mod world;mod flat_render;
mod materials{include!("materials.rs");}
mod mesh3;mod diagnostic;mod fixtures;mod reference;mod packed_gl;
mod original;mod presenter;
#[cfg(common_editor)]mod delta;
#[cfg(common_editor)]mod generator;
use owner::{Registry,BudgetLimits,HOT_BYTES,WIRE_BYTES};
use original::{OriginalSession,Center};
use std::{time::Instant,hint::black_box};
const B:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
#[repr(C)]struct Ts{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(clock:i32,t:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);(t.sec as u64)*1_000_000_000+t.nsec as u64}
fn reg()->Registry{let mut v=adapter::ORIGINAL.to_vec();v.push(materials::UNSUPPORTED);Registry::new(&v).unwrap()}
fn spawn(c:Center)->[f32;3]{let y=(14-(c.layer*16).rem_euclid(32)).rem_euclid(32)as f32+0.001;let z=(12-((c.z-1)*16).rem_euclid(32)).rem_euclid(32)as f32;[19.2,y,z]}
fn mix(h:&mut u64,v:u64){*h=(*h^v).wrapping_mul(0x100000001b3)}
fn pose(h:&mut u64,s:&OriginalSession<'_>){
 for x in s.pose(){mix(h,x.to_bits()as u64)}
 for x in s.global_position(){mix(h,x.to_bits())}
 mix(h,s.revision());mix(h,s.epoch());
}
fn all(h:&mut u64,s:&OriginalSession<'_>){
 pose(h,s);for f in s.window().scene_view(160,120).unwrap().matrix(){mix(h,f.to_bits()as u64)}
 for k in s.frame().keys(){
  let v=s.view(k).unwrap();mix(h,k.x as u32 as u64);mix(h,k.y as u32 as u64);mix(h,k.z as u32 as u64);
  mix(h,v.stamp.owner_id);mix(h,v.stamp.generation);mix(h,v.stamp.revision);mix(h,v.stamp.metadata_revision);mix(h,u64::from(v.stamp.dirty));
  for &x in v.cells{mix(h,x as u64)}
 }
}
fn main(){
 let arg:Vec<_>=std::env::args().collect();let mode=arg.get(1).map(String::as_str).unwrap_or("hot");let oracle=mode=="oracle";let mut rng=0xa4204381_12345678u64;
 let r=reg();let c=Center{x:0,layer:0,z:0};let start=spawn(c);
 let mut s=OriginalSession::new(&r,41,c,start,B).unwrap();let mut digest=0xcbf29ce484222325u64;
 let t0=cpu();let w0=Instant::now();let mut operations=0usize;
 if mode=="hot"||oracle{
  let n=if oracle{100_000}else{60_000};
  for i in 0..n{
   rng=rng.wrapping_mul(6364136223846793005).wrapping_add(1);
   let a=((rng>>16)as i16)as f32/32768.;let b=((rng>>40)as i16)as f32/32768.;
   match i%5{
    0=>s.look(black_box(a*0.15),black_box(b*0.10)).unwrap(),
    1=>s.jump(0.013,black_box(a),black_box(b)).unwrap(),
    _=>s.step(0.016,black_box(a),black_box(b)).unwrap(),
   }
   if i%257==256{s.teleport_current(start).unwrap()}
   if oracle||i%16==0{pose(&mut digest,&s)}
  }operations+=n;
 }
 if mode=="cold"||oracle{
  let n=if oracle{32}else{12};
  for i in 0..n{
   let edge=(i%2)==0;let x=if edge{-1_874_999+(i as i32)}else{1_874_999-(i as i32)};
   let z=-x;let y=if i%2==0{-64+(i as i32)%16}else{62-(i as i32)%16};
   let target=Center{x,layer:y,z};let t=s.begin_teleport(target,spawn(target)).unwrap();
   let mut count=0;while s.stage_next(t).unwrap(){count+=1;assert!(count<=18);}
   s.commit(t).unwrap();assert_eq!(s.center(),target);assert_eq!(count,18);pose(&mut digest,&s);
   if oracle{all(&mut digest,&s)}operations+=1;
  }
 }
 let elapsed=cpu()-t0;let wall=w0.elapsed().as_nanos();all(&mut digest,&s);
 let m=s.owner_memory();let b=s.budget();
 println!("{mode},{operations},{digest:016x},{elapsed},{wall},{},{},{},{},{},{},{},{}",
   size_of::<OriginalSession<'static>>(),size_of::<adapter::WindowSession<'static>>(),b.current_bytes,b.peak_bytes,m.resident_bytes,m.staged_bytes,m.metadata_bytes,s.revision());
}
