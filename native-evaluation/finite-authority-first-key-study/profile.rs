#![allow(dead_code)]
include!("modules.rs");
include!("authority_routes.rs");
mod profile_authority{
 use std::{cell::Cell,ffi::c_long,time::Instant};
 #[repr(C)]struct Ts{sec:c_long,ns:c_long}
 unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
 fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
 #[derive(Clone,Copy)]pub struct Span{cpu:u64,wall:Instant}
 #[derive(Clone,Copy,Default,Debug)]pub struct Stats{pub horizons:u64,pub owners:u64,pub keys:u64,pub entries:u64,pub horizon_cpu:u64,pub horizon_wall:u64,pub key_cpu:u64,pub key_wall:u64,pub entry_cpu:u64,pub entry_wall:u64}
 thread_local!{static ENABLE:Cell<bool>=const{Cell::new(false)};static H:Cell<Option<Span>>=const{Cell::new(None)};static O:Cell<Option<Span>>=const{Cell::new(None)};static S:Cell<Stats>=Cell::new(Stats::default());}
 fn stamp()->Span{Span{cpu:cpu(),wall:Instant::now()}}
 fn change(f:impl FnOnce(&mut Stats)){S.with(|s|{let mut v=s.get();f(&mut v);s.set(v);})}
 pub fn start()->Span{H.with(|a|assert!(a.get().is_none()));O.with(|a|assert!(a.get().is_none()));S.with(|s|s.set(Stats::default()));ENABLE.with(|e|e.set(true));stamp()}
 pub fn stop(t:Span)->(Stats,u64,u64){ENABLE.with(|e|e.set(false));H.with(|a|assert!(a.get().is_none()));O.with(|a|assert!(a.get().is_none()));let q=stamp();let c=q.cpu-t.cpu;let w=q.wall.duration_since(t.wall).as_nanos()as u64;let s=S.with(Cell::get);(s,c,w)}
 pub fn horizon_begin(){if !ENABLE.with(Cell::get){return}H.with(|a|{assert!(a.get().is_none());a.set(Some(stamp()))})}
 pub fn horizon_end(){if !ENABLE.with(Cell::get){return}let q=stamp();H.with(|a|{let t=a.take().unwrap();change(|s|{s.horizons+=1;s.horizon_cpu+=q.cpu-t.cpu;s.horizon_wall+=q.wall.duration_since(t.wall).as_nanos()as u64})})}
 pub fn owner_begin(){if !ENABLE.with(Cell::get){return}O.with(|a|{assert!(a.get().is_none());a.set(Some(stamp()))})}
 pub fn key_end(){if !ENABLE.with(Cell::get){return}let q=stamp();O.with(|a|{let t=a.replace(Some(q)).unwrap();change(|s|{s.keys+=1;s.key_cpu+=q.cpu-t.cpu;s.key_wall+=q.wall.duration_since(t.wall).as_nanos()as u64})})}
 pub fn owner_end(){if !ENABLE.with(Cell::get){return}let q=stamp();O.with(|a|{let t=a.take().unwrap();change(|s|{s.owners+=1;s.entries+=1;s.entry_cpu+=q.cpu-t.cpu;s.entry_wall+=q.wall.duration_since(t.wall).as_nanos()as u64})})}
}
fn main(){
 let r=registry();let p=pack();println!("route,ops,horizons,owners,keys,entries,horizon_cpu_ns,horizon_wall_ns,key_cpu_ns,key_wall_ns,entry_cpu_ns,entry_wall_ns,total_cpu_ns,total_wall_ns,digest");
 for route in AUTH_ROUTES{
  let mut s=prepared(&p,&r,route);let h=s.horizon();let bad=authority_stale(h);let mut d=0u64;let n=10000;let t=profile_authority::start();
  for i in 0..n{authority_control(&mut s,route,i,h,bad,&mut d)}
  let(q,c,w)=profile_authority::stop(t);eprintln!("{route}: horizon {} owner {} key {} entry {}",q.horizons,q.owners,q.keys,q.entries);
  println!("{route},{n},{},{},{},{},{},{},{},{},{},{},{},{},{:016x}",q.horizons,q.owners,q.keys,q.entries,q.horizon_cpu,q.horizon_wall,q.key_cpu,q.key_wall,q.entry_cpu,q.entry_wall,c,w,mix(state_digest(&s),d));
 }
}
