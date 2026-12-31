// SPDX-License-Identifier: Apache-2.0
mod repeater;
use repeater::{Bank,Node};
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(clock:i32,t:*mut Timespec)->i32;}
fn cpu()->u128{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u128*1_000_000_000+t.nsec as u128}
const N:usize=4096;const T:u64=4000;
#[derive(Clone,Copy,Debug)]enum Shape{Idle,Sparse,Rotating,Burst,Dense,Staggered}
fn run<const WHEEL:bool,const SLOTS:usize>(shape:Shape)->(u128,u128,u64,u64,usize,Vec<Node>){
 let delays:Vec<_>=(0..N).map(|i|[2,4,8][i%3]).collect();
 let mut b=Bank::<WHEEL,SLOTS>::new(&delays,0).unwrap();let mut edges=0u64;let mut visits=0u64;
 let c=cpu();let s=Instant::now();
 for tick in 0..T{
    let count=match shape{Shape::Idle=>0,Shape::Sparse=>1,Shape::Rotating=>64,Shape::Burst=>if tick%64==0{N}else{0},Shape::Dense=>N,Shape::Staggered=>512};
    let start=(tick as usize*113)%N;
    for j in 0..count{let i=(start+j)%N;let v=!b.nodes()[i].input;b.edit(i,v).unwrap();}
    let w=black_box(b.step().unwrap());edges+=u64::from(w.edges);visits+=u64::from(w.visited);
 }
 let wall=s.elapsed().as_nanos();let cpu=cpu()-c;
 assert_eq!(b.clock(),T);assert!(b.invariant());(wall,cpu,edges,visits,b.bytes(),b.nodes().to_vec())
}
fn main(){
 let wide=std::env::args().nth(1).as_deref()==Some("wide");
 println!("shape,pair,order,a_wall_ns,b_wall_ns,a_cpu_ns,b_cpu_ns,edges,a_visits,b_visits,a_bytes,b_bytes");
 for shape in [Shape::Idle,Shape::Sparse,Shape::Rotating,Shape::Burst,Shape::Dense,Shape::Staggered]{
    let a=run::<false,8>(shape);let b=if wide{run::<true,16>(shape)}else{run::<true,8>(shape)};assert_eq!(a.2,b.2);assert_eq!(a.5,b.5);
    for pair in 0..12{
      let candidate=||if wide{run::<true,16>(shape)}else{run::<true,8>(shape)};
      let(a,b)=if pair%2==0{(run::<false,8>(shape),candidate())}else{let b=candidate();let a=run::<false,8>(shape);(a,b)};
      assert_eq!(a.2,b.2);assert_eq!(a.5,b.5);
      println!("{shape:?},{pair},{},{},{},{},{},{},{},{},{},{}",if pair%2==0{"AB"}else{"BA"},a.0,b.0,a.1,b.1,a.2,a.3,b.3,a.4,b.4);
    }
 }
}
