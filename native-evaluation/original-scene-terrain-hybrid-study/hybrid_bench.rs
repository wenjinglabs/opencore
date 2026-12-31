// SPDX-License-Identifier: Apache-2.0
#![allow(dead_code)]
include!("hybrid_modules.rs");
use std::{ffi::c_long,time::Instant,hint::black_box};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
#[inline]fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
#[derive(Clone,Copy,Debug)]enum V{A,B,D}
#[derive(Clone,Copy,Debug)]enum Work{Open,ShiftCommit,ShiftCancel,TeleportCommit}
impl Work{fn label(self)->&'static str{match self{Self::Open=>"open",Self::ShiftCommit=>"shift_commit",Self::ShiftCancel=>"shift_cancel",Self::TeleportCommit=>"teleport_commit"}}}
#[derive(Debug,Clone,Copy)]struct Sample{cpu:u64,wall:u128,digest:u64,units:usize}
fn mix(h:u64,x:u64)->u64{h.rotate_left(7).wrapping_mul(0x9e3779b97f4a7c15)^x}
fn digest_cells(c:&[u16])->u64{c.iter().fold(0u64,|h,&x|mix(h,x as u64))}
macro_rules! raw_impl {($r:expr,$keys:expr,$seed:expr,$reps:expr,$m:ident)=>{{
 let t=$m::Terrain::new($r,$seed).unwrap();let mut out=[0u16;HOT_CELLS];let start_cpu=cpu();let start_wall=Instant::now();
 for _ in 0..$reps{for &k in $keys{t.cells(black_box(k),black_box(&mut out));black_box(&out);}}
 let wall=start_wall.elapsed().as_nanos();let cpu=cpu()-start_cpu;
 Sample{cpu,wall,digest:digest_cells(&out),units:$keys.len()*$reps}
}}}
#[inline(never)]fn raw_sample(r:&Registry,keys:&[Key],seed:u32,reps:usize,v:V)->Sample{
 match v{V::A=>raw_impl!(r,keys,seed,reps,original_a),V::B=>raw_impl!(r,keys,seed,reps,original_b),V::D=>raw_impl!(r,keys,seed,reps,original_d)}
}
macro_rules! check_sum {($s:expr)=>{{
 let x=&$s;let b=x.budget();let count=x.counters();
 let mut d=mix(x.revision(),x.epoch());for p in x.pose(){d=mix(d,p.to_bits()as u64)}
 for p in x.global_position(){d=mix(d,p.to_bits())}
 d=mix(d,b.current_bytes as u64);d=mix(d,b.peak_bytes as u64);d=mix(d,count.staged);
 // Exact immutable payload tags and logical memory outside timed region.
 for k in x.frame().keys(){let e=x.entry(k).unwrap();d=mix(d,e.payload_tag as u64);d=mix(d,e.generation);d=mix(d,e.revision)}
 d
}}}
macro_rules! session_impl {($r:expr,$case:expr,$reps:expr,$w:expr,$m:ident)=>{{
 let case=$case;let mut result=Sample{cpu:0,wall:0,digest:0,units:0};
 for _ in 0..$reps{
  let p=spawn(case.center);
  match $w{
   Work::Open=>{
    let st=cpu();let wall=Instant::now();
    let s=$m::OriginalSession::new(black_box($r),black_box(case.seed),black_box(center!($m,case.center)),black_box(p),PAYLOAD).unwrap();black_box(&s);
    let elapsed=wall.elapsed().as_nanos();result.cpu+=cpu()-st;result.wall+=elapsed;result.units+=18;
    result.digest=mix(result.digest,check_sum!(s));
   }
   work=>{
    let mut s=$m::OriginalSession::new($r,case.seed,center!($m,case.center),p,PAYLOAD).unwrap();
    let st=cpu();let wall=Instant::now();
    let token=if matches!(work,Work::TeleportCommit){s.begin_teleport(black_box(center!($m,case.target)),black_box(spawn(case.target))).unwrap()}else{s.begin_shift(black_box(shift!($m,case.shift))).unwrap()};
    let mut n=0;while s.stage_next(token).unwrap(){n+=1;}
    if matches!(work,Work::ShiftCancel){s.cancel(token).unwrap()}else{s.commit(token).unwrap()}
    black_box(&s);let elapsed=wall.elapsed().as_nanos();result.cpu+=cpu()-st;result.wall+=elapsed;result.units+=n;
    result.digest=mix(result.digest,check_sum!(s));
   }
  }
 }
 result
}}}
#[inline(never)]fn session_sample(r:&Registry,case:Case,reps:usize,work:Work,v:V)->Sample{
 match v{V::A=>session_impl!(r,case,reps,work,original_a),V::B=>session_impl!(r,case,reps,work,original_b),V::D=>session_impl!(r,case,reps,work,original_d)}
}
fn emit(case:&str,work:&str,compare:&str,p:usize,order:&str,a:Sample,b:Sample,reps:usize){
 assert_eq!(a.units,b.units);assert_eq!(a.digest,b.digest);
 println!("{case},{work},{compare},{p},{order},{reps},{},{},{},{},{},{:016x}",a.units,a.cpu,b.cpu,a.wall,b.wall,a.digest);
}
fn main(){
 let r=registry(true);let pairs=16;let raw_reps=64;let session_reps=8;
 println!("case,work,comparison,pair,order,repetitions,sections,a_cpu_ns,b_cpu_ns,a_wall_ns,b_wall_ns,exact_digest");
 for (name,seed,keys) in [
 ("near_even",41,(-4..4).flat_map(|x|(-2..2).map(move|z|Key{x,y:0,z})).collect::<Vec<_>>()),
 ("negative_odd",u32::MAX,(-511..-503).flat_map(|x|(481..485).map(move|z|Key{x,y:-63,z})).collect::<Vec<_>>()),
 ("extreme_mixed",0x9e3779b1,(1_874_997..=1_875_000).flat_map(|x|(-1_875_000..=-1_874_997).flat_map(move|z|[Key{x,y:-64,z},Key{x,y:63,z}])).collect::<Vec<_>>())]{
   for (cmp,base,v) in [("B_D",V::B,V::D),("A_D",V::A,V::D)]{
    black_box(raw_sample(&r,&keys,seed,2,base));black_box(raw_sample(&r,&keys,seed,2,v));
    for i in 0..pairs {let(a,b,order)=if i%2==0{(raw_sample(&r,&keys,seed,raw_reps,base),raw_sample(&r,&keys,seed,raw_reps,v),"AB")}else{let b=raw_sample(&r,&keys,seed,raw_reps,v);(raw_sample(&r,&keys,seed,raw_reps,base),b,"BA")};
      emit(name,"raw",cmp,i,order,a,b,raw_reps);}
   }
 }
 for case in CASES{
  for work in [Work::Open,Work::ShiftCommit,Work::ShiftCancel,Work::TeleportCommit]{
   for (cmp,base,v) in [("B_D",V::B,V::D),("A_D",V::A,V::D)]{
    black_box(session_sample(&r,case,1,work,base));black_box(session_sample(&r,case,1,work,v));
    for i in 0..pairs{let(a,b,order)=if i%2==0{(session_sample(&r,case,session_reps,work,base),session_sample(&r,case,session_reps,work,v),"AB")}else{let b=session_sample(&r,case,session_reps,work,v);(session_sample(&r,case,session_reps,work,base),b,"BA")};
      emit(case.name,work.label(),cmp,i,order,a,b,session_reps);}
   }
  }
 }
}
