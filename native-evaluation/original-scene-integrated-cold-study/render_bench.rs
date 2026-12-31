#![allow(dead_code)]
include!("modules.rs");
mod flat_render;mod diagnostic;mod fixtures;mod reference;mod packed_gl;mod presenter;mod service;
include!("egl_helpers.rs");include!("context.rs");
use std::{ffi::c_long,time::Instant,hint::black_box,io::{self,BufRead,Write}};
use service::SceneService;
use presenter::{Surface,RenderBudget,Receipt,RenderMode};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
#[inline]fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
const V:usize=16384;
fn budgets(cache:bool)->RenderBudget{
 RenderBudget{vertex_limit:V,proof_scratch_bytes:V*24,diagnostic_scratch_bytes:V*24,diagnostic_old_new_gpu_bytes:2*V*24,cache_cpu_bytes:512*1024,cache_gpu_bytes:if cache{1024*1024}else{0},attachment_bytes:(W*H*16)as usize}
}
fn capture(s:&SceneService,test:&Offscreen)->Pixels{
 let(fb,color,depth)=s.front_handles().expect("complete front");
 let borrow=Offscreen{scene:fb,capture:test.capture,tex:[color,depth,test.tex[2]],program:test.program,vao:test.vao,uniform:test.uniform};
 unsafe{glBindFramebuffer(FB,fb);}borrow.snapshot()
}
fn sample(r:&Registry,fb:&Offscreen,shifted:bool,cache:bool,reps:usize){
 let c=CASES[0];let pose=if shifted{spawn(c.center)}else{[19.2,14.001,28.]};
 let surface=Surface{width:W,height:H};let mut elapsed=[0u64;2];let mut sections=0;let mut modes=[0u64;2];let mut d=0;
 for _ in 0..reps{
  let (mut s,receipt,n,t,w)=if shifted{
   let mut s=SceneService::new(r,c.seed,center(c.center),pose,PAYLOAD,surface,budgets(cache)).unwrap();
   s.draw().unwrap();
   let t=cpu();let w=Instant::now();
   let token=s.begin_shift(shift([1,0,0])).unwrap();let mut n=0;while s.stage_next(token).unwrap(){n+=1}s.commit(token).unwrap();let receipt=s.draw().unwrap();(s,receipt,n,t,w)
  }else{
   let t=cpu();let w=Instant::now();let mut s=SceneService::new(r,c.seed,center(c.center),pose,PAYLOAD,surface,budgets(cache)).unwrap();let receipt=s.draw().unwrap();(s,receipt,18,t,w)
  };
  black_box(&receipt);elapsed[0]+=cpu()-t;elapsed[1]+=w.elapsed().as_nanos()as u64;sections+=n;
  assert!(s.front().unwrap().current);modes[if receipt.mode==RenderMode::FloatCache{0}else{1}]+=1;
  let px=capture(&s,fb);assert!(px.depth.chunks_exact(4).any(|q|q!=[255;4]));
  let ds=digest_session(s.session().unwrap());d=mix(d,ds);
  d=px.color.iter().chain(px.depth.iter()).fold(d,|h,&x|mix(h,x as u64));
  d=mix(d,receipt.sections as u64);d=mix(d,s.memory().attachment_logical_bytes as u64);d=mix(d,s.counters().1.complete);
  s.close().unwrap();
 }
 println!("{},{},{},{},{},{:016x}",elapsed[0],elapsed[1],sections,modes[0],modes[1],d);
}
fn main(){
 let r=registry(false);let ctx=Context::new();let fb=Offscreen::new();
 let input=io::stdin().lock();for line in input.lines(){let line=line.unwrap();let args:Vec<_>=line.split_whitespace().collect();if args.is_empty(){break}assert_eq!(args.len(),3);let reps=args[2].parse::<usize>().unwrap();assert!((1..=8).contains(&reps));
 sample(&r,&fb,args[0]=="shift_draw",args[1]=="cache",reps);io::stdout().flush().unwrap();
 }
 fb.destroy();ctx.destroy();
}
