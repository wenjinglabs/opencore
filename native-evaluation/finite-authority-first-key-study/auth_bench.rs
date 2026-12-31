#![allow(dead_code)]
include!("modules.rs");
include!("authority_routes.rs");
use std::{ffi::c_long,time::Instant,hint::black_box,io::{self,BufRead,Write}};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
#[inline]fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
fn sample(p:&Pack,r:&Registry,route:&str,n:usize)->(u64,u128,u64,usize){
 let mut s=prepared(p,r,route);let h=s.horizon();let bad=authority_stale(h);let mut d=0u64;let start=cpu();let wall=Instant::now();
 for i in 0..n{authority_control(black_box(&mut s),route,i,h,bad,&mut d)}black_box(s.game().pose());
 let c=cpu()-start;let w=wall.elapsed().as_nanos();(c,w,mix(state_digest(&s),d),n)
}
fn main(){
 let r=registry();let p=pack();
 for line in io::stdin().lock().lines(){let line=line.unwrap();let args:Vec<_>=line.split_whitespace().collect();if args.is_empty(){break}assert_eq!(args.len(),2);assert!(AUTH_ROUTES.contains(&args[0]));let n=args[1].parse::<usize>().unwrap();assert!((1..=250000).contains(&n));
  let(c,w,d,n)=sample(&p,&r,args[0],n);println!("{c},{w},{d:016x},{n}");io::stdout().flush().unwrap();
 }
}
