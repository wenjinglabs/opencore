// SPDX-License-Identifier: Apache-2.0
//! Outside-specialized-materializer controls. Same actual scalar generator,
//! exact checked base and read-only original controller. No disk/render.
use crate::{owner::{Registry,BudgetLimits,Key,HOT_CELLS,HOT_BYTES,WIRE_BYTES},generator,delta,original::{OriginalSession,Center}};
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Ts{sec:i64,ns:i64}
unsafe extern "C"{fn clock_gettime(id:i32,t:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
const C:Center=Center{x:-1,layer:-2,z:-1};const D:Center=Center{x:0,layer:-2,z:-1};
const L:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
mod old{include!("literal_terrain.rs");}
fn rng(x:&mut u32)->u32{*x^=*x<<13;*x^=*x>>17;*x^=*x<<5;*x}
fn mix(h:u64,v:u64)->u64{(h^v).wrapping_mul(0x100000001b3)}
fn xyz(k:delta::Key)->[i32;3]{let i=k.cell as usize;[k.x*16+(i%16)as i32,k.y*16+(i/256)as i32,k.z*16+((i/16)%16)as i32]}
fn state(s:&OriginalSession<'_>,ids:&[u16;8],seed:i32)->u64{
 let mut h=0xcbf29ce484222325;
 for k in s.frame().keys(){let v=s.view(k).unwrap();for (i,&w)in v.cells.iter().enumerate(){
  let [x,y,z]=xyz(delta::Key{x:k.x,y:k.y,z:k.z,cell:i as u16});assert_eq!(w,ids[old::terrain_material(seed as u32,x,y,z)as usize]);h=mix(h,u64::from(w));}}
 for v in s.pose(){h=mix(h,u64::from(v.to_bits()))}h
}
fn create(r:&Registry)->OriginalSession<'_>{OriginalSession::new(r,41,C,[8.2,16.001,12.2],L).unwrap()}
fn shift(s:&mut OriginalSession<'_>,step:usize){let (c,feet)=if step%2==0{(D,[19.2,14.001,12.])}else{(C,[8.2,16.001,12.2])};let t=s.begin_teleport(c,feet).unwrap();let mut n=0;while s.stage_next(t).unwrap(){n+=1}assert_eq!(n,6);s.commit(t).unwrap();}
pub fn run(){
 let a:Vec<_>=std::env::args().collect();assert_eq!(a.len(),3);let mode=a[1].as_str();let n=a[2].parse::<usize>().unwrap();assert!((1..=16).contains(&n));
 let mut s=0xabcc5d79;let mut lines=crate::adapter::ORIGINAL.to_vec();lines.push(crate::materials::UNSUPPORTED);let r=Registry::new(&lines).unwrap();
 let ids:[u16;8]=std::array::from_fn(|i|r.parse_line(crate::adapter::ORIGINAL[i]).unwrap().raw());
 let id=generator::identity(&r,41,*b"column-control01").unwrap();
 let keys:Vec<_>=(0..16384).map(|_|delta::Key{x:(rng(&mut s)%3_750_001)as i32-1_875_000,y:(rng(&mut s)%128)as i32-64,z:(rng(&mut s)%3_750_001)as i32-1_875_000,cell:(rng(&mut s)%4096)as u16}).collect();
 let mut exp=0xcbf29ce484222325u64;
 for _ in 0..64{for &k in &keys{let [x,y,z]=xyz(k);exp=mix(exp,u64::from(old::terrain_material(id.seed as u32,x,y,z)));}}
 println!("mode,sample,cpu_ns,wall_ns,digest");
 for sample in 0..n{
  let mut got=0xcbf29ce484222325u64;
  if matches!(mode,"scalar"|"base"){
   let c=cpu();let w=Instant::now();
   if mode=="scalar"{for _ in 0..64{for &k in black_box(&keys){let [x,y,z]=xyz(k);got=mix(got,u64::from(crate::original::terrain_material(black_box(id.seed as u32),x,y,z)));}}}
   else{for _ in 0..64{for &k in black_box(&keys){got=mix(got,u64::from(generator::base(black_box(id),k)));}}}
   let c=cpu()-c;let w=w.elapsed().as_nanos();assert_eq!(got,exp);println!("{mode},{sample},{c},{w},{got:016x}");
  }else if mode=="ro-open"{
   let c=cpu();let w=Instant::now();for _ in 0..16{let q=create(&r);black_box(&q);drop(q);}let c=cpu()-c;let w=w.elapsed().as_nanos();
   let q=create(&r);got=state(&q,&ids,41);println!("{mode},{sample},{c},{w},{got:016x}");
  }else{
   assert_eq!(mode,"ro-shift");let mut q=create(&r);
   let c=cpu();let w=Instant::now();for step in 0..16{shift(&mut q,step);black_box(&q);}let c=cpu()-c;let w=w.elapsed().as_nanos();
   got=state(&q,&ids,41);println!("{mode},{sample},{c},{w},{got:016x}");
  }
 }
}
