// SPDX-License-Identifier: Apache-2.0
//! Synthetic deterministic actual editable original scene, no disk ACKs.
//! Timed paths: controller, ray edits, loaded-saved delta window move,
//! complete constructor/drop. Whole-file CAS is covered in separate JDK.
#![allow(dead_code)]
mod owner;mod adapter;mod controller;mod world;mod flat_render;
mod materials{include!("materials.rs");}
mod mesh3;mod diagnostic;mod fixtures;mod reference;mod packed_gl;
mod original;mod presenter;mod delta;mod generator;
use owner::{Registry,BudgetLimits,HOT_BYTES,WIRE_BYTES};
use original::{OriginalSession,Center};
use delta::{Delta,Key};
use std::{time::Instant,hint::black_box,cell::RefCell,fs::File,io::{BufWriter,Write}};
const B:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
const C:Center=Center{x:-1,layer:-2,z:-1};
const FEET:[f32;3]=[8.2,16.001,12.2];
#[repr(C)]struct Ts{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(clock:i32,t:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);(t.sec as u64)*1_000_000_000+t.nsec as u64}
fn reg()->Registry{let mut v=adapter::ORIGINAL.to_vec();v.push(materials::UNSUPPORTED);Registry::new(&v).unwrap()}
fn spawn(c:Center)->[f32;3]{let y=(14-(c.layer*16).rem_euclid(32)).rem_euclid(32)as f32+0.001;let z=(12-((c.z-1)*16).rem_euclid(32)).rem_euclid(32)as f32;[19.2,y,z]}
fn target(i:usize)->Center{
 let x=if i%2==0{-1_874_999+(i as i32)}else{1_874_999-(i as i32)};
 Center{x,layer:if i%2==0{-64+(i as i32)%16}else{62-(i as i32)%16},z:-x}
}
fn loaded(reg:&Registry,cold:bool)->Delta{
 let id=generator::identity(reg,41,[0x33;16]).unwrap();
 let mut d=Delta::new(id,generator::limits(2048).unwrap()).unwrap();
 // Valid nonempty saved fixture, 24 entries in each of 32 far-window
 // center sections, local y0/1 away from checked spawn body.
 if cold{for i in 0..32{let t=target(i);for cell in 0..24{let k=Key{x:t.x,y:t.layer,z:t.z,cell};
 let before=generator::base(id,k);assert!(d.edit(d.revision(),k,before,(before+1)%8,&generator::base).unwrap());}}}
 d
}
thread_local!{static TRACE:RefCell<Option<BufWriter<File>>>=const{RefCell::new(None)}}
fn mix(h:&mut u64,v:u64,exact:bool){
 if exact{TRACE.with(|f|f.borrow_mut().as_mut().unwrap().write_all(&v.to_le_bytes()).unwrap());}
 *h=(*h^v).wrapping_mul(0x100000001b3)
}
fn pose(h:&mut u64,s:&OriginalSession<'_>,exact:bool){
 for x in s.pose(){mix(h,x.to_bits()as u64,exact)}
 for x in s.global_position(){mix(h,x.to_bits(),exact)}
 mix(h,s.revision(),exact);mix(h,s.epoch(),exact);mix(h,s.delta().unwrap().revision(),exact);mix(h,s.saved_revision().unwrap(),exact);
}
fn all(h:&mut u64,s:&OriginalSession<'_>,exact:bool){
 pose(h,s,exact);for f in s.window().scene_view(160,120).unwrap().matrix(){mix(h,f.to_bits()as u64,exact)}
 for k in s.frame().keys(){
  let v=s.view(k).unwrap();mix(h,k.x as u32 as u64,exact);mix(h,k.y as u32 as u64,exact);mix(h,k.z as u32 as u64,exact);
  mix(h,v.stamp.owner_id,exact);mix(h,v.stamp.generation,exact);mix(h,v.stamp.revision,exact);mix(h,v.stamp.metadata_revision,exact);mix(h,u64::from(v.stamp.dirty),exact);mix(h,v.stamp.payload_tag as u64,exact);
  for &x in v.cells{mix(h,x as u64,exact)}
 }
 for b in s.delta().unwrap().encode(&generator::base).unwrap(){mix(h,b as u64,exact)}
 s.verify_edit_resident().unwrap();
}
fn main(){
 let args:Vec<_>=std::env::args().collect();let mode=args[1].as_str();let exact=args.len()==3;assert!(matches!(mode,"edit-step"|"edit-ray"|"edit-cold"|"edit-open"));
 if exact{TRACE.with(|f|*f.borrow_mut()=Some(BufWriter::new(File::create(&args[2]).unwrap())));}
 let r=reg();let cold=mode=="edit-cold"||mode=="edit-open";let start=if cold{spawn(C)}else{FEET};
 let mut s=OriginalSession::new_editable(&r,C,start,B,loaded(&r,cold)).unwrap();
 let mut h=0xcbf29ce484222325u64;let mut rng=0xa4204381_12345678u64;
 let mut changed=0usize;let mut operations=0usize;
 if mode=="edit-ray"{s.look(0.,1.50).unwrap();s.select_edit(7).unwrap();}
 let t=cpu();let w=Instant::now();
 match mode{
  "edit-step"=>for i in 0..if exact{100_000}else{60_000}{
   rng=rng.wrapping_mul(6364136223846793005).wrapping_add(1);
   let a=((rng>>16)as i16)as f32/32768.;let b=((rng>>40)as i16)as f32/32768.;
   match i%5{0=>s.look(black_box(a*0.15),black_box(b*0.10)).unwrap(),1=>s.jump(0.013,black_box(a),black_box(b)).unwrap(),_=>s.step(0.016,black_box(a),black_box(b)).unwrap()}
   if i%257==256{s.teleport_current(start).unwrap()}
   if exact||i%16==0{pose(&mut h,&s,exact)}
   operations+=1;
  },
  "edit-ray"=>for i in 0..if exact{20_000}else{10_000}{
   let action=if i%2==0{1}else{2};let rev=s.delta().unwrap().revision();let p=s.pose().map(f32::to_bits);
   let r=s.edit_ray(rev,black_box(action)).unwrap().expect("actual alternating successful ray");
   assert_eq!(s.pose().map(f32::to_bits),p);assert_eq!(r.after,if action==1{0}else{7});assert_eq!(r.delta_revision,rev+1);
   if exact||i%16==0{for v in [r.key.x as u32 as u64,r.key.y as u32 as u64,r.key.z as u32 as u64,r.key.cell as u64,r.before as u64,r.after as u64,r.delta_revision,r.stamp.owner_id,r.stamp.generation,r.stamp.revision,r.stamp.metadata_revision]{mix(&mut h,v,exact)}}
   operations+=1;changed+=1;
   if exact&&i%4096==4095{all(&mut h,&s,exact)}
  },
  "edit-cold"=>for i in 0..if exact{32}else{12}{
   assert_eq!(s.saved_revision().unwrap(),s.delta().unwrap().revision());
   let c=target(i);let token=s.begin_teleport(c,spawn(c)).unwrap();let mut n=0;while s.stage_next(token).unwrap(){n+=1;assert!(n<=18)}s.commit(token).unwrap();assert_eq!(n,18);assert_eq!(s.center(),c);pose(&mut h,&s,exact);if exact{all(&mut h,&s,exact)}
   operations+=1;
  },
  "edit-open"=>for i in 0..if exact{32}else{12}{
   // Includes validated seed-bound loaded Delta creation; both candidates
   // perform the same work and same release; no save or disk operation.
   let c=target(i);let fresh=OriginalSession::new_editable(&r,c,spawn(c),B,loaded(&r,true)).unwrap();
   pose(&mut h,&fresh,exact);if exact{all(&mut h,&fresh,exact)}drop(fresh);operations+=1;
  },
  _=>unreachable!()
 }
 let elapsed=cpu()-t;let wall=w.elapsed().as_nanos();all(&mut h,&s,exact);
 if exact{TRACE.with(|f|f.borrow_mut().take().unwrap().flush().unwrap());}
 let m=s.owner_memory();let b=s.budget();
 println!("{mode},{operations},{h:016x},{elapsed},{wall},{},{},{},{},{},{},{},{},{},{},{}",size_of::<OriginalSession<'static>>(),size_of::<adapter::WindowSession<'static>>(),b.current_bytes,b.peak_bytes,m.resident_bytes,m.staged_bytes,m.metadata_bytes,s.revision(),s.delta().unwrap().revision(),s.delta().unwrap().backing(),changed);
}
