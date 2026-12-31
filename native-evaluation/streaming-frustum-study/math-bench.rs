// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
use owner::{Key,Format,Limits as OwnerLimits,HOT_BYTES,codec::MAX_BYTES};
use section_play::{Session,Frame};
use fixtures::{registry,inputs,refs};
use std::{ffi::c_long,hint::black_box,time::Instant};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
fn main(){
 let reg=registry();println!("radius,repeat,frames,boxes,cpu_ns,wall_ns,culled,table_bytes");
 for r in [0u8,1,2,3]{
  let f=Frame::new(Key{x:-1,z:-1},r,0).unwrap();let area=(2*r as usize+1).pow(2);
  let src=inputs(&reg,None,f,r,Format::Mcc1,fixtures::shape_flat);
  let mut s=Session::<true>::load(&reg,f,OwnerLimits{max_owned_payloads:2*area+1,max_owned_payload_bytes:2*area*HOT_BYTES+MAX_BYTES},Format::Mcc1,&refs(&src),[8.5,1.01,8.5]).unwrap();
  let mut matrices=Vec::new();
  for i in 0..36{
   s.step(0.,0.,0.,0.19,if i%6==0{0.31}else if i%6==3{-0.31}else{0.},0).unwrap();
   matrices.push(s.view_projection(160./120.));
  }
  let offsets:Vec<_>=(-i32::from(r)..=i32::from(r)).flat_map(|x|(-i32::from(r)..=i32::from(r)).map(move|z|[16.*x as f32,0.,16.*z as f32])).collect();
  for repeat in 0..12{
   let n=1_000;let c=cpu();let w=Instant::now();let mut rejected=0usize;
   for _ in 0..n{for m in &matrices{let f=frustum::Frustum::new(black_box(m),i32::from(r)).unwrap();for &o in &offsets{rejected+=usize::from(f.culled(black_box(o)));}}}
   black_box(rejected);let elapsed=w.elapsed().as_nanos();let c=cpu()-c;
   println!("{r},{repeat},{},{},{c},{elapsed},{rejected},{}",n*matrices.len(),n*matrices.len()*area,frustum::Frustum::new(&matrices[0],i32::from(r)).unwrap().backing_bytes());
  }
 }
}
