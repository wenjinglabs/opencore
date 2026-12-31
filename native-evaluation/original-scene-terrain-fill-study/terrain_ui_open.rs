// SPDX-License-Identifier: Apache-2.0
//! Exact default 0.21/0.22 read-only preview open pose, independent of
//! dyadic keep-pose shift benchmark. No fallback/pose change in engine.
#![allow(dead_code)]
include!("terrain_modules.rs");
use std::{ffi::c_long,time::Instant,hint::black_box};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
macro_rules! open {($r:expr,$m:ident)=>{{
 let(mut c,mut w)=(0,0);let mut digest=0u64;
 for _ in 0..8{
  let st=cpu();let t=Instant::now();
  let s=$m::OriginalSession::new(black_box($r),black_box(41),center!($m,[0,0,0]),black_box([19.2,14.001,28.]),PAYLOAD).unwrap();black_box(&s);
  w+=t.elapsed().as_nanos();c+=cpu()-st;
  for k in s.frame().keys(){let e=s.entry(k).unwrap();digest=digest.rotate_left(7)^(e.payload_tag as u64);}
  assert_eq!(s.pose()[0].to_bits(),19.2f32.to_bits());assert_eq!(s.pose()[1].to_bits(),14.001f32.to_bits());
 }(c,w,digest)
}}}
fn main(){
 let r=registry(false);println!("case,work,comparison,pair,order,repetitions,sections,a_cpu_ns,b_cpu_ns,a_wall_ns,b_wall_ns,exact_digest");
 for cmp in ["A_B","A_C"]{for i in 0..16{
  let(a,b,o)=if i%2==0{let a=open!(&r,original_a);let b=if cmp=="A_B"{open!(&r,original_b)}else{open!(&r,original_c)};(a,b,"AB")}
   else{let b=if cmp=="A_B"{open!(&r,original_b)}else{open!(&r,original_c)};(open!(&r,original_a),b,"BA")};
  assert_eq!(a.2,b.2);println!("ui_exact,open,{cmp},{i},{o},8,144,{},{},{},{},{:016x}",a.0,b.0,a.1,b.1,a.2);
 }}
}
