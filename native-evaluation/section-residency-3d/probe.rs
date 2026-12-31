// SPDX-License-Identifier: Apache-2.0
mod window;
use window::{Window,Frame,Shape,Key};
use std::{collections::BTreeMap,hint::black_box,time::Instant};
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(clock:i32,t:*mut Timespec)->i32;}
fn cpu()->u128{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u128*1_000_000_000+t.nsec as u128}
fn time(f:impl FnOnce()->u64)->(u128,u128,u64){let c=cpu();let s=Instant::now();let x=f();(s.elapsed().as_nanos(),cpu()-c,x)}
fn tag(k:Key)->u32{(k.x as u32).wrapping_mul(31)^(k.y as u32).wrapping_mul(7)^k.z as u32}
fn main(){
 println!("radius,height,sections,work,pair,order,a_wall_ns,b_wall_ns,a_cpu_ns,b_cpu_ns,ring_backing");
 for (r,h)in [(1,1),(1,8),(3,4),(3,8)]{
    let s=Shape::new(r,h).unwrap();let f=Frame::new(s,-1_000_000,1_000_000,-4).unwrap();
    let keys=f.keys().collect::<Vec<_>>();let tags=keys.iter().copied().map(tag).collect::<Vec<_>>();let w=Window::new(f,&tags,2*s.count()).unwrap();
    let m=keys.iter().copied().map(|k|(k,w.get(k).unwrap())).collect::<BTreeMap<_,_>>();
    for work in ["sequential","random","mixed"]{
      let mut seed=0x12345678u32;fn rng(x:&mut u32)->u32{*x^=*x<<13;*x^=*x>>17;*x^=*x<<5;*x}
      let queries=(0..100000).map(|j|{let i=if work=="sequential"{j%keys.len()}else{rng(&mut seed)as usize%keys.len()};let mut k=keys[i];if work=="mixed"&&j%3==0{k.y+=16}k}).collect::<Vec<_>>();
      for &k in &queries{assert_eq!(m.get(&k).copied(),w.get(k))}
      for pair in 0..12{
        let run_a=||time(||queries.iter().fold(0u64,|h,&k|h.rotate_left(1)^black_box(m.get(&k).copied()).map_or(0,|e|u64::from(e.payload_tag)^e.generation)));
        let run_b=||time(||queries.iter().fold(0u64,|h,&k|h.rotate_left(1)^black_box(w.get(k)).map_or(0,|e|u64::from(e.payload_tag)^e.generation)));
        let(a,b)=if pair%2==0{(run_a(),run_b())}else{let b=run_b();let a=run_a();(a,b)};assert_eq!(a.2,b.2);
        println!("{r},{h},{},{work},{pair},{},{},{},{},{},{}",s.count(),if pair%2==0{"AB"}else{"BA"},a.0,b.0,a.1,b.1,w.backing());
      }
    }
 }
}
