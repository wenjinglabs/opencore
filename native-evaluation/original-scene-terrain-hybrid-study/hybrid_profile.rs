// SPDX-License-Identifier: Apache-2.0
//! Instrumentation-only actual path attribution, not normal benchmark.
//! Per-section CPU/wall clocks add overhead. No production source changes.
#![allow(dead_code)]
include!("hybrid_modules.rs");
mod prof{
 use crate::Key;
 use std::{cell::RefCell,ffi::c_long,time::Instant};
 #[repr(C)]struct Ts{sec:c_long,ns:c_long}
 unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
 fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
 #[derive(Clone,Copy)]pub struct Point{c:u64,w:Instant}
 #[inline(never)]pub fn now()->Point{Point{c:cpu(),w:Instant::now()}}
 pub fn delta(a:Point,b:Point)->[u64;2]{[b.c-a.c,b.w.duration_since(a.w).as_nanos()as u64]}
 #[derive(Clone,Copy,Debug)]pub struct Record{pub kind:&'static str,pub key:Key,pub bytes:usize,pub width:u8,pub fill:[u64;2],pub encode:[u64;2],pub admit:[u64;2]}
 thread_local!{static RECORDS:RefCell<Vec<Record>>=RefCell::new(Vec::with_capacity(512));}
 pub fn reset(){RECORDS.with(|r|r.borrow_mut().clear());}
 pub fn record(kind:&'static str,key:Key,bytes:usize,width:u8,p0:Point,p1:Point,p2:Point,p3:Point){
   RECORDS.with(|r|{let mut v=r.borrow_mut();assert!(v.len()<v.capacity());v.push(Record{kind,key,bytes,width,fill:delta(p0,p1),encode:delta(p1,p2),admit:delta(p2,p3)});});
 }
 pub fn drain(out:&mut Vec<Record>){RECORDS.with(|r|out.extend(r.borrow_mut().drain(..)));}
}
use prof::{Record,Point};
#[derive(Clone,Copy,Debug)]enum W{Open,Commit,Cancel,Teleport}
impl W{fn label(self)->&'static str{match self{W::Open=>"open",W::Commit=>"shift_commit",W::Cancel=>"shift_cancel",W::Teleport=>"teleport_commit"}}}
#[derive(Default)]struct Agg{total:[u64;2],count:[usize;2],bytes:[usize;2],fill:[[u64;2];2],encode:[[u64;2];2],admit:[[u64;2];2],max:[u64;3]}
impl Agg{
 fn add(&mut self,total:[u64;2],records:&[Record],kind:&str){
  for j in 0..2{self.total[j]+=total[j];}
  let mut sum=[0;2];
  for r in records{assert_eq!(r.kind,kind);let y=r.key.y.rem_euclid(2)as usize;self.count[y]+=1;self.bytes[y]+=r.bytes;
   for j in 0..2{self.fill[y][j]+=r.fill[j];self.encode[y][j]+=r.encode[j];self.admit[y][j]+=r.admit[j];sum[j]+=r.fill[j]+r.encode[j]+r.admit[j];}
   self.max[0]=self.max[0].max(r.fill[0]);self.max[1]=self.max[1].max(r.encode[0]);self.max[2]=self.max[2].max(r.admit[0]);
  }
  assert!(sum[0]<=total[0]&&sum[1]<=total[1],"phase partitions");
 }
 fn other(&self,j:usize)->u64{self.total[j]-(0..2).map(|y|self.fill[y][j]+self.encode[y][j]+self.admit[y][j]).sum::<u64>()}
 fn print(&self,case:Case,w:W,i:usize,order:&str,variant:&str){
  print!("{},{},{i},{order},{variant},4,{},{},{},{},{},{},",case.name,w.label(),self.count[0],self.count[1],self.bytes[0],self.bytes[1],self.total[0],self.total[1]);
  for j in 0..2 {for y in 0..2{print!("{},{},{},",self.fill[y][j],self.encode[y][j],self.admit[y][j]);}print!("{},",self.other(j));}
  println!("{},{},{}",self.max[0],self.max[1],self.max[2]);
 }
}
macro_rules! sample{($r:expr,$case:expr,$w:expr,$m:ident)=>{{
 let case=$case;let mut out=Agg::default();let mut records=Vec::with_capacity(64);
 for _ in 0..4{let p=spawn(case.center);
  match $w{
   W::Open=>{prof::reset();let t=prof::now();let session=$m::OriginalSession::new($r,case.seed,center!($m,case.center),p,PAYLOAD).unwrap();let elapsed=prof::delta(t,prof::now());records.clear();prof::drain(&mut records);assert_eq!(records.len(),18);out.add(elapsed,&records,"open");std::hint::black_box(&session);}
   w=>{let mut session=$m::OriginalSession::new($r,case.seed,center!($m,case.center),p,PAYLOAD).unwrap();prof::reset();
    let t=prof::now();let token=if matches!(w,W::Teleport){session.begin_teleport(center!($m,case.target),spawn(case.target)).unwrap()}else{session.begin_shift(shift!($m,case.shift)).unwrap()};
    let mut n=0;while session.stage_next(token).unwrap(){n+=1;}if matches!(w,W::Cancel){session.cancel(token).unwrap()}else{session.commit(token).unwrap()}let elapsed=prof::delta(t,prof::now());
    records.clear();prof::drain(&mut records);assert_eq!(records.len(),n);out.add(elapsed,&records,"stage");std::hint::black_box(&session);
   }
  }
 }out
}}}
fn main(){
 let r=registry(true);println!("case,work,pair,order,variant,ops,even_sections,odd_sections,even_wire_bytes,odd_wire_bytes,total_cpu_ns,total_wall_ns,fill_even_cpu_ns,encode_even_cpu_ns,admit_even_cpu_ns,fill_odd_cpu_ns,encode_odd_cpu_ns,admit_odd_cpu_ns,other_cpu_ns,fill_even_wall_ns,encode_even_wall_ns,admit_even_wall_ns,fill_odd_wall_ns,encode_odd_wall_ns,admit_odd_wall_ns,other_wall_ns,max_fill_cpu_ns,max_encode_cpu_ns,max_admit_cpu_ns");
 for case in CASES{for w in [W::Open,W::Commit,W::Cancel,W::Teleport]{
  for i in 0..8{
   let(b,d,o)=if i%2==0{(sample!(&r,case,w,original_b),sample!(&r,case,w,original_d),"BD")}else{let d=sample!(&r,case,w,original_d);(sample!(&r,case,w,original_b),d,"DB")};
   assert_eq!(b.count,d.count);assert_eq!(b.bytes,d.bytes);b.print(case,w,i,o,"B");d.print(case,w,i,o,"D");
  }
 }}
}
