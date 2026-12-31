// SPDX-License-Identifier: Apache-2.0
//! Separate uninstrumented registry/actual owner cold and transition timing.
use crate::{owner::{Registry,BudgetLimits,HOT_BYTES,WIRE_BYTES},original::{OriginalSession,Center},manifest::{self,Pack},finite,crafting::{Inventory,Stack},delta::Delta,generator};
use std::{time::Instant,hint::black_box};
const W:[u8;16]=*b"resident-probe01";const SEED:i32=41;const C:Center=Center{x:-1,layer:-2,z:-1};const FEET:[f32;3]=[8.2,16.001,12.2];
const L:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
const DEMO:&str=include_str!("native-mod-manifest/samples/native-demo.nmod");
fn reg()->Registry{let mut a=crate::adapter::ORIGINAL.to_vec();a.push(crate::materials::UNSUPPORTED);Registry::new(&a).unwrap()}
fn pack()->Pack{manifest::assemble(&[DEMO]).unwrap()}
fn stock(p:&Pack)->Inventory{let mut a=[None;8];a[0]=Some(Stack{item:p.item_by_name("native_demo:slate_chunk").unwrap(),count:8});Inventory::from_slots(p,&a).unwrap()}
#[repr(C)]struct Ts{sec:i64,ns:i64}
unsafe extern "C"{fn clock_gettime(id:i32,t:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
fn measure<T>(f:impl FnOnce()->T)->(T,u64,u128){let wall=Instant::now();let c=cpu();let t=black_box(f());(t,cpu()-c,wall.elapsed().as_nanos())}
fn combine(h:u64,v:u64)->u64{(h.rotate_left(11)^v).wrapping_mul(0x9e3779b185ebca87)}
fn bytes(h:u64,v:&[u8])->u64{v.iter().fold(h,|h,&x|combine(h,u64::from(x)))}
fn state(s:&OriginalSession<'_>)->u64{
 let mut h=0x1234u64;
 for k in s.frame().keys(){let v=s.view(k).unwrap();h=combine(h,k.x as u64);h=combine(h,k.y as u64);h=combine(h,k.z as u64);h=combine(h,v.stamp.generation);h=combine(h,v.stamp.revision);h=combine(h,v.stamp.metadata_revision);for &w in v.cells{h=combine(h,u64::from(w));}}
 for x in s.pose(){h=combine(h,u64::from(x.to_bits()))}h=combine(h,s.revision());h
}
fn original<'r>(r:&'r Registry,editable:bool)->OriginalSession<'r>{
 if editable{let d=Delta::new(generator::identity(r,SEED,W).unwrap(),generator::limits(16384).unwrap()).unwrap();OriginalSession::new_editable(r,C,FEET,L,d).unwrap()}
 else{OriginalSession::new(r,SEED as u32,C,FEET,L).unwrap()}
}
fn transition(s:&mut OriginalSession<'_>,abort:bool)->usize{
 let c=Center{x:0,layer:-2,z:-1};let t=s.begin_teleport(c,[19.2,14.001,12.]).unwrap();let mut n=0;
 while s.stage_next(t).unwrap(){n+=1;if abort&&n==3{break}}
 if abort{s.cancel(t).unwrap()}else{s.commit(t).unwrap()}n
}
fn emit(mode:&str,sample:usize,work:usize,cpu:u64,wall:u128,h:u64){println!("{mode},{sample},{work},{cpu},{wall},{h:016x}")}
pub fn run(){
 let a:Vec<_>=std::env::args().collect();assert_eq!(a.len(),3);let mode=&a[1];let reps=a[2].parse::<usize>().unwrap();assert!(reps>0&&reps<=32);
 let r=reg();let p=pack();let custom:Vec<_>=(0..256).map(|i|format!("authored:block_{i:04}\tz=y\ta=x")).collect();let lines:Vec<_>=custom.iter().map(String::as_str).collect();
 // Exact static expected identity computed independently outside timers; full
 // game/owner semantic state and real snapshot tests checked separately.
 println!("mode,sample,work,cpu_ns,wall_ns,digest");
 for sample in 0..reps{
  match mode.as_str(){
   "builtin-new"|"original-registry-new"|"extension256-new"=>{
    let f=||match mode.as_str(){"builtin-new"=>Registry::builtin_only(),"original-registry-new"=>reg(),_=>Registry::new(&lines).unwrap()};
    let n=if mode=="extension256-new"{12}else{128};let mut h=0;
    let (_,c,w)=measure(||{for _ in 0..n{let q=black_box(f());h=bytes(h,&q.fingerprint());black_box(q);}});
    emit(mode,sample,n,c,w,h);
   }
   "pack-new"=>{let n=16;let(h,c,w)=measure(||{let mut h=0;for _ in 0..n{let q=black_box(pack());h=bytes(h,&q.fingerprint());black_box(q);}h});emit(mode,sample,n,c,w,h)}
   "builtin-canonical"|"builtin-roundtrip"=>{
    let n=1000;let (h,c,w)=measure(||{let mut h=0;for _ in 0..n{for raw in 0..115u16{
     let id=r.from_raw(black_box(raw)).unwrap();let s=r.canonical(id).unwrap();
     if mode=="builtin-roundtrip"{h=combine(h,u64::from(r.parse_line(black_box(s)).unwrap().raw()))}
     // Bounded read of actual string content, no pointer identity or
     // string-only replacement. Hash one byte/len, not whole string.
     h=combine(h,u64::from(s.as_bytes()[s.len()-1])+s.len()as u64);
    }}h});emit(mode,sample,n*115,c,w,h);
   }
   "readonly-open"|"editable-open"=>{
    let(s,c,w)=measure(||original(&r,mode=="editable-open"));let h=state(&s);
    emit(mode,sample,18,c,w,h);drop(s)
   }
   "finite-open"=>{
    let(s,c,w)=measure(||finite::Session::new(&p,&r,SEED,W,C,FEET,L,generator::limits(16384).unwrap(),stock(&p)).unwrap());
    let h=bytes(state(s.game()),&s.snapshot(s.horizon()).unwrap().0);emit(mode,sample,18,c,w,h);drop(s)
   }
   "readonly-commit"|"editable-commit"|"editable-abort"=>{
    let mut s=original(&r,mode!="readonly-commit");
    let(n,c,w)=measure(||transition(&mut s,mode=="editable-abort"));let h=state(&s);
    emit(mode,sample,n,c,w,h);drop(s);
   }
   _=>panic!("unknown bench case")
  }
 }
}
