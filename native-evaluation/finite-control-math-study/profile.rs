#![allow(dead_code)]
include!("modules.rs");
include!("math_routes.rs");
mod profile_math{
 use std::{cell::Cell,ffi::c_long,time::Instant};
 #[repr(C)]struct Ts{sec:c_long,ns:c_long}
 unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
 fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
 #[derive(Clone,Copy)]struct Active{cpu:u64,wall:Instant,dt_zero:bool}
 #[derive(Clone,Copy,Default,Debug)]pub struct Stats{pub calls:u64,pub dt_zero:u64,pub idle_finite_positive:u64,pub nonfinite_yaw:u64,pub sum_le_one:u64,pub mag_gt_one:u64,pub rounding_one:u64,pub skip_z:u64,pub skip_n_sqrt:u64,pub cpu:u64,pub wall:u64}
 thread_local!{static ENABLE:Cell<bool>=const{Cell::new(false)};static ACTIVE:Cell<Option<Active>>=const{Cell::new(None)};static S:Cell<Stats>=Cell::new(Stats::default());}
 fn change(f:impl FnOnce(&mut Stats)){S.with(|s|{let mut v=s.get();f(&mut v);s.set(v);})}
 pub fn start()->(u64,Instant){ACTIVE.with(|a|assert!(a.get().is_none()));S.with(|s|s.set(Stats::default()));ENABLE.with(|e|e.set(true));(cpu(),Instant::now())}
 pub fn stop(t:(u64,Instant))->(Stats,u64,u64){ENABLE.with(|e|e.set(false));ACTIVE.with(|a|assert!(a.get().is_none()));let c=cpu()-t.0;let w=t.1.elapsed().as_nanos()as u64;let s=S.with(Cell::get);assert!(s.cpu<=c&&s.wall<=w);(s,c,w)}
 pub fn begin(dt:f32){if !ENABLE.with(Cell::get){return}ACTIVE.with(|a|{assert!(a.get().is_none());a.set(Some(Active{cpu:cpu(),wall:Instant::now(),dt_zero:dt==0.0}))});}
 pub fn classify(s:f32,f:f32,sum:f32,mag:f32,yaw:f32){if !ENABLE.with(Cell::get){return}
  let z=ACTIVE.with(|a|a.get().unwrap().dt_zero);let idle=!z&&s==0.0&&f==0.0&&yaw.is_finite();let skip=z||idle;
  change(|x|{x.calls+=1;x.dt_zero+=u64::from(z);x.idle_finite_positive+=u64::from(idle);x.nonfinite_yaw+=u64::from(!yaw.is_finite());x.sum_le_one+=u64::from(sum<=1.0);x.mag_gt_one+=u64::from(mag>1.0);x.rounding_one+=u64::from(sum>1.0&&mag==1.0);x.skip_z+=u64::from(skip);x.skip_n_sqrt+=u64::from(skip||sum<=1.0);})
 }
 pub fn end(){if !ENABLE.with(Cell::get){return}let c=cpu();let w=Instant::now();ACTIVE.with(|a|{let q=a.take().unwrap();change(|x|{x.cpu+=c-q.cpu;x.wall+=w.duration_since(q.wall).as_nanos()as u64})});}
}
fn main(){
 let r=registry();let p=pack();
 println!("route,ops,calls,dt_zero,idle_finite_positive,nonfinite_yaw,sum_le_one,mag_gt_one,rounding_one,skip_z,skip_n_sqrt,vector_cpu_ns,vector_wall_ns,total_cpu_ns,total_wall_ns,digest");
 for route in ALL_ROUTES{let mut s=prepared(&p,&r,route);let n=10000;let t=profile_math::start();for i in 0..n{control_full(&mut s,route,i)}let(q,c,w)=profile_math::stop(t);
  println!("{route},{n},{},{},{},{},{},{},{},{},{},{},{},{},{},{:016x}",q.calls,q.dt_zero,q.idle_finite_positive,q.nonfinite_yaw,q.sum_le_one,q.mag_gt_one,q.rounding_one,q.skip_z,q.skip_n_sqrt,q.cpu,q.wall,c,w,state_digest(&s));
 }
}
