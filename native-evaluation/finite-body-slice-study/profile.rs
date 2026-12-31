#![allow(dead_code)]
include!("modules.rs");
mod prof{
 use std::{cell::Cell,ffi::c_long,time::Instant};
 #[repr(C)]struct Ts{sec:c_long,ns:c_long}
 unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
 fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
 #[derive(Clone,Copy)]struct Active{cpu:u64,wall:Instant,same:bool,cells:u64}
 #[derive(Clone,Copy,Debug,Default)]pub struct Stats{
  pub boxes:u64,pub same:u64,pub same_multi_reads:u64,pub same_cells:u64,pub other_cells:u64,pub cells:u64,pub contact:u64,pub hit:u64,pub box_cpu:u64,pub box_wall:u64,pub unboxed:u64,pub outside:u64,pub empty:u64
 }
 thread_local!{static ENABLE:Cell<bool>=const{Cell::new(false)};static ACTIVE:Cell<Option<Active>>=const{Cell::new(None)};static S:Cell<Stats>=Cell::new(Stats::default());}
 fn change(f:impl FnOnce(&mut Stats)){S.with(|s|{let mut v=s.get();f(&mut v);s.set(v);})}
 pub fn start()->(u64,Instant){ACTIVE.with(|a|assert!(a.get().is_none()));S.with(|s|s.set(Stats::default()));ENABLE.with(|e|e.set(true));(cpu(),Instant::now())}
 pub fn stop(t:(u64,Instant))->(Stats,u64,u64){ENABLE.with(|e|e.set(false));ACTIVE.with(|a|assert!(a.get().is_none()));let total=cpu()-t.0;let wall=t.1.elapsed().as_nanos()as u64;let s=S.with(Cell::get);assert!(s.box_cpu<=total&&s.box_wall<=wall);(s,total,wall)}
 pub fn begin(min:[i32;3],max:[i32;3],contact:bool){if !ENABLE.with(Cell::get){return}
  let empty=(0..3).any(|i|min[i]>max[i]);let outside=!empty&&(0..3).any(|i|min[i]<0||max[i]>=[48,32,48][i]);let same=!empty&&!outside&&(0..3).all(|i|min[i]>>4==max[i]>>4);
  change(|s|{s.boxes+=1;s.same+=u64::from(same);s.contact+=u64::from(contact);s.outside+=u64::from(outside);s.empty+=u64::from(empty);});ACTIVE.with(|a|{assert!(a.get().is_none());a.set(Some(Active{cpu:cpu(),wall:Instant::now(),same,cells:0}))});
 }
 pub fn cell(){if !ENABLE.with(Cell::get){return}ACTIVE.with(|a|{if let Some(mut v)=a.get(){v.cells+=1;a.set(Some(v));}else{change(|s|s.unboxed+=1)}})}
 pub fn end(hit:bool){if !ENABLE.with(Cell::get){return}let c=cpu();let w=Instant::now();ACTIVE.with(|a|{let x=a.take().unwrap();change(|s|{s.cells+=x.cells;s.hit+=u64::from(hit);if x.same{s.same_cells+=x.cells;s.same_multi_reads+=u64::from(x.cells>1)}else{s.other_cells+=x.cells} s.box_cpu+=c-x.cpu;s.box_wall+=w.duration_since(x.wall).as_nanos()as u64;})})}
}
fn main(){
 let r=registry();let p=pack();
 println!("route,ops,boxes,same,same_multi_reads,same_cells,other_cells,cells,contact,hit,outside,empty,unboxed,box_cpu_ns,box_wall_ns,total_cpu_ns,total_wall_ns,digest");
 for route in ROUTES{
  let mut s=prepared(&p,&r,route);let n=10000;
  let t=prof::start();for i in 0..n{control(&mut s,route,i)}let(st,c,w)=prof::stop(t);
  println!("{},{n},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:016x}",route,st.boxes,st.same,st.same_multi_reads,st.same_cells,st.other_cells,st.cells,st.contact,st.hit,st.outside,st.empty,st.unboxed,st.box_cpu,st.box_wall,c,w,state_digest(&s));
 }
}
