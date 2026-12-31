#![allow(dead_code)]
include!("modules.rs");
use std::{ffi::c_long,time::Instant,hint::black_box,io::{self,BufRead,Write}};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
#[inline]fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
fn motion(p:&Pack,r:&Registry,route:&str,n:usize)->(u64,u128,u64,usize){
 let mut s=prepared(p,r,route);let start=cpu();let wall=Instant::now();
 for i in 0..n{control(black_box(&mut s),route,i)}black_box(s.game().pose());
 let c=cpu()-start;let w=wall.elapsed().as_nanos();(c,w,state_digest(&s),n)
}
type BoxQuery=([i32;3],[i32;3]);
fn queries(name:&str,n:usize)->Vec<BoxQuery>{
 let mut rnd=0x123456789abcdeu64;let mut random=||{rnd^=rnd<<13;rnd^=rnd>>7;rnd^=rnd<<17;rnd};
 (0..n).map(|i|{
 let q=random();let x=(q%47)as i32;let y=((q>>8)%30)as i32;let z=((q>>16)%47)as i32;
 let lo=match name{
  "air_same"=>[17+x%13,26+y%3,17+z%13],
  "solid_first"=>[1+x%13,1+y%7,1+z%13],
  "seam_query"=>[if i%2==0{15}else{31},if i%3==0{15}else{12},if i%4==0{31}else{15}],
  "mixed_query"=>[x,y,z],
  "outside_query"=>[if i%2==0{-1}else{47},y,z],
  _=>panic!("fixed query")
 };let hi=[lo[0]+1,lo[1]+2,lo[2]+1];(lo,hi)
 }).collect()
}
fn raw(s:&Session,q:&[BoxQuery])->(u64,u128,u64,usize){
 let wld=s.game().window();let mut d=0u64;let start=cpu();let wall=Instant::now();
 for &(lo,hi) in q{let hit=wld.study_collision_box(black_box(lo),black_box(hi));d=mix(d,u64::from(hit));}
 let c=cpu()-start;let w=wall.elapsed().as_nanos();(c,w,d,q.len())
}
fn main(){
 let r=registry();let p=pack();let input=io::stdin().lock();
 for line in input.lines(){let line=line.unwrap();let args:Vec<_>=line.split_whitespace().collect();if args.is_empty(){break}assert_eq!(args.len(),2);let n=args[1].parse::<usize>().unwrap();assert!((1..=250000).contains(&n));
  let(c,w,d,n)=if ROUTES.contains(&args[0]){motion(&p,&r,args[0],n)}else{let s=new(&p,&r);let q=queries(args[0],n);raw(&s,&q)};
  println!("{c},{w},{d:016x},{n}");io::stdout().flush().unwrap();
 }
}
