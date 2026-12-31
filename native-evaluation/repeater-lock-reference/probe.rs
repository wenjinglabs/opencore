// SPDX-License-Identifier: Apache-2.0
mod lock;
use lock::{Bank,Circuit};
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(clock:i32,t:*mut Timespec)->i32;}
fn cpu()->u128{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u128*1_000_000_000+t.nsec as u128}
const N:usize=4096;const T:u64=4000;
#[derive(Clone,Copy,Debug)]enum Shape{Idle,Sparse,Rotating,Burst,Dense,Staggered,EveryTick}
fn run<const ACTIVE:bool>(shape:Shape)->(u128,u128,u64,u64,u64,u64,usize,Vec<Circuit>){
 let delays:Vec<_>=(0..N).map(|i|[2,4,8][i%3]).collect();let mut b=Bank::<ACTIVE>::new(&delays,0).unwrap();
 let mut edges=0;let mut visits=0;let mut edits=0;let mut rejected=0;let c=cpu();let s=Instant::now();
 for tick in 0..T{
    let cycle=(tick/32)as usize;let phase=tick%32;
    let count=match shape{Shape::Idle=>0,Shape::Sparse=>1,Shape::Rotating=>64,Shape::Burst=>if cycle%2==0{N}else{0},Shape::Dense=>N,Shape::Staggered=>512,Shape::EveryTick=>N};
    let start=(cycle*113)%N;
    if matches!(shape,Shape::EveryTick){
        for j in 0..N{let i=j;let r=if tick%3==0{let v=!b.cells()[i].desired_main;b.edit_main(i,v)}else{let v=!b.cells()[i].side.input;b.edit_side(i,v)};
            match r{Ok(v)=>edits+=u64::from(v),Err(lock::Error::Overlap)=>rejected+=1,Err(e)=>panic!("{e:?}")}
        }
    }else if [0,4,8].contains(&phase){for j in 0..count{
        let i=(start+j)%N;let r=if phase==0{b.edit_side(i,true)}else if phase==4{let v=!b.cells()[i].desired_main;b.edit_main(i,v)}else{b.edit_side(i,false)};
        edits+=u64::from(r.unwrap());
    }}
    let w=black_box(b.step().unwrap());edges+=u64::from(w.side_edges+w.main_edges);visits+=u64::from(w.side_visits+w.main_visits);
 }
 let wall=s.elapsed().as_nanos();let cpu=cpu()-c;assert_eq!(b.now(),T);assert!(b.invariant());(wall,cpu,edges,visits,edits,rejected,b.bytes(),b.cells().to_vec())
}
fn main(){
 println!("shape,pair,order,a_wall_ns,b_wall_ns,a_cpu_ns,b_cpu_ns,edges,a_visits,b_visits,edits,rejected,a_bytes,b_bytes");
 for shape in [Shape::Idle,Shape::Sparse,Shape::Rotating,Shape::Burst,Shape::Dense,Shape::Staggered,Shape::EveryTick]{
    let a=run::<false>(shape);let b=run::<true>(shape);assert_eq!((a.2,a.4,a.5,a.7),(b.2,b.4,b.5,b.7));
    for pair in 0..12{
      let(a,b)=if pair%2==0{(run::<false>(shape),run::<true>(shape))}else{let b=run::<true>(shape);let a=run::<false>(shape);(a,b)};
      assert_eq!((a.2,a.4,a.5,&a.7),(b.2,b.4,b.5,&b.7));
      println!("{shape:?},{pair},{},{},{},{},{},{},{},{},{},{},{},{}",if pair%2==0{"AB"}else{"BA"},a.0,b.0,a.1,b.1,a.2,a.3,b.3,a.4,a.5,a.6,b.6);
    }
 }
}
