#![allow(dead_code)]
include!("modules.rs");
use std::{hint::black_box,time::Instant};
mod prof{
 use std::{ffi::c_long,cell::Cell,time::Instant};
 #[repr(C)]struct Ts{sec:c_long,ns:c_long}
 unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
 fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
 #[derive(Clone,Copy)]pub struct Point{c:u64,w:Instant}
 #[inline(never)]pub fn now()->Point{Point{c:cpu(),w:Instant::now()}}
 fn delta(a:Point,b:Point)->[u64;2]{[b.c-a.c,b.w.duration_since(a.w).as_nanos()as u64]}
 thread_local!{static ACTIVE:Cell<bool>=const{Cell::new(false)};static V:Cell<[[u64;2];10]>=const{Cell::new([[0;2];10])};}
 pub fn start()->Point{V.with(|v|v.set([[0;2];10]));ACTIVE.with(|x|x.set(true));now()}
 pub fn add(i:usize,p:Point){let end=now();if ACTIVE.with(Cell::get){let d=delta(p,end);V.with(|v|{let mut a=v.get();for j in 0..2{a[i][j]+=d[j]}v.set(a)})}}
 pub fn stop(p:Point)->([u64;2],[[u64;2];10]){let total=delta(p,now());ACTIVE.with(|x|x.set(false));let a=V.with(Cell::get);for j in 0..2{assert!(a.iter().map(|x|x[j]).sum::<u64>()<=total[j]);}(total,a)}
}
fn main(){
 let r=registry(true);let ui=registry(false);
 println!("case,work,sample,ops,sections,cpu_ns,wall_ns,validate_cpu,pack_cpu,dominant_cpu,encode_crc_cpu,header_cpu,parse_crc_cpu,parse_payload_cpu,alloc_cpu,decode_cpu,terrain_cpu,other_cpu,validate_wall,pack_wall,dominant_wall,encode_crc_wall,header_wall,parse_crc_wall,parse_payload_wall,alloc_wall,decode_wall,terrain_wall,other_wall,digest");
 for case in CASES.into_iter().map(|c|(c,c.name,spawn(c.center),&r)).chain(std::iter::once((CASES[0],"ui_exact",[19.2,14.001,28.],&ui))){
 let (c,name,pose,r)=case;
 for work in ["open","shift_commit","shift_cancel","teleport_commit"]{if name=="ui_exact"&&work!="open"{continue}
 for i in 0..8{let mut total=[0;2];let mut spans=[[0;2];10];let mut n=0;let mut digest=0;
 for _ in 0..4{
 let (result,cnt,x)=if work=="open"{
  let t=prof::start();let s=original::OriginalSession::new(r,c.seed,center(c.center),pose,PAYLOAD).unwrap();black_box(&s);
  (prof::stop(t),18,digest_session(&s))
 }else{
  let mut s=original::OriginalSession::new(r,c.seed,center(c.center),pose,PAYLOAD).unwrap();
  let t=prof::start();let tok=if work=="teleport_commit"{s.begin_teleport(center(c.target),spawn(c.target)).unwrap()}else{s.begin_shift(shift(c.shift)).unwrap()};let mut k=0;
  while s.stage_next(tok).unwrap(){k+=1}if work=="shift_cancel"{s.cancel(tok).unwrap()}else{s.commit(tok).unwrap()}black_box(&s);
  (prof::stop(t),k,digest_session(&s))
 };
 n+=cnt;digest=mix(digest,x);
 for j in 0..2{total[j]+=result.0[j];for k in 0..10{spans[k][j]+=result.1[k][j];}}
 }
 print!("{name},{work},{i},4,{n},{},{}",total[0],total[1]);for j in 0..2{for a in spans{print!(",{}",a[j]);}print!(",{}",total[j]-spans.iter().map(|a|a[j]).sum::<u64>());}println!(",{digest:016x}");
 }}
 }
}
