// SPDX-License-Identifier: Apache-2.0
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(clock:i32,t:*mut Timespec)->i32;}
fn cpu()->u128{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u128*1_000_000_000+t.nsec as u128}
fn timed(f:impl FnOnce()->u64)->(u128,u128,u64){let c=cpu();let s=Instant::now();let x=f();(s.elapsed().as_nanos(),cpu()-c,x)}
fn main(){
 println!("radius,height,sections,work,pair,order,a_wall_ns,b_wall_ns,a_cpu_ns,b_cpu_ns,view_bytes");
 for(r,h)in[(1,1),(1,8),(3,4),(3,8)]{
    let s=Shape::new(r,h).unwrap();let f=Frame::new(s,-1_000_000,1_000_000,-4).unwrap();let keys=f.keys().collect::<Vec<_>>();let tags=keys.iter().map(|k|k.x as u32^k.y as u32^k.z as u32).collect::<Vec<_>>();let w=Window::new(f,&tags,2*s.count()).unwrap();let view=w.hot_lookup();
    for work in ["sequential","random","mixed"]{
      let mut seed=0x12345678u32;fn rng(x:&mut u32)->u32{*x^=*x<<13;*x^=*x>>17;*x^=*x<<5;*x}
      let queries=(0..100000).map(|j|{let i=if work=="sequential"{j%keys.len()}else{rng(&mut seed)as usize%keys.len()};let mut k=keys[i];if work=="mixed"&&j%3==0{k.y+=16}k}).collect::<Vec<_>>();
      for &k in &queries{assert_eq!(view.get(k),w.get(k))}
      for pair in 0..12{
        let run_a=||timed(||queries.iter().fold(0u64,|h,&k|h.rotate_left(1)^black_box(w.get_inline_baseline(k)).map_or(0,|e|u64::from(e.payload_tag)^e.generation)));
        let run_b=||timed(||queries.iter().fold(0u64,|h,&k|h.rotate_left(1)^black_box(view.get(k)).map_or(0,|e|u64::from(e.payload_tag)^e.generation)));
        let(a,b)=if pair%2==0{(run_a(),run_b())}else{let b=run_b();let a=run_a();(a,b)};assert_eq!(a.2,b.2);
        println!("{r},{h},{},{work},{pair},{},{},{},{},{},{}",s.count(),if pair%2==0{"AB"}else{"BA"},a.0,b.0,a.1,b.1,size_of::<HotLookup>());
      }
    }
 }
}
