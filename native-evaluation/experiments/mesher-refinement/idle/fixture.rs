use mesher::{TerrainVertex,TerrainSource,sides,packed};
use std::hint::black_box;
#[cfg(ledger)]
mod counts{
 use std::alloc::{GlobalAlloc,Layout,System};
 use std::sync::atomic::{AtomicBool,AtomicU64,Ordering::Relaxed};
 static ENABLE:AtomicBool=AtomicBool::new(false);
 static A:AtomicU64=AtomicU64::new(0); static R:AtomicU64=AtomicU64::new(0); static D:AtomicU64=AtomicU64::new(0);
 struct G;#[global_allocator]static GLOB:G=G;
 unsafe impl GlobalAlloc for G{
   unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null()&&ENABLE.load(Relaxed){A.fetch_add(1,Relaxed);}p}
   unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null()&&ENABLE.load(Relaxed){A.fetch_add(1,Relaxed);}p}
   unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{let p=unsafe{System.realloc(p,l,n)};if !p.is_null()&&ENABLE.load(Relaxed){R.fetch_add(1,Relaxed);}p}
   unsafe fn dealloc(&self,p:*mut u8,l:Layout){if ENABLE.load(Relaxed){D.fetch_add(1,Relaxed);}unsafe{System.dealloc(p,l)}}
 }
 pub fn start(){A.store(0,Relaxed);R.store(0,Relaxed);D.store(0,Relaxed);ENABLE.store(true,Relaxed);}
 pub fn stop()->[u64;3]{ENABLE.store(false,Relaxed);[A.load(Relaxed),R.load(Relaxed),D.load(Relaxed)]}
}
fn clock()->u64{
 #[repr(C)]struct Ts{sec:i64,ns:i64}
 unsafe extern "C" {fn clock_gettime(id:i32,out:*mut Ts)->i32;}
 let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64
}
fn measured<F:FnOnce()>(f:F)->[u64;3]{
 #[cfg(ledger)]{counts::start();f();counts::stop()}
 #[cfg(not(ledger))]{let t=clock();f();[clock()-t,0,0]}
}
#[derive(Clone)]struct Scene{
 v:Vec<TerrainVertex>,t:Vec<u32>,s:Vec<TerrainSource>,
}
fn scene(n:usize)->Scene{
 let mut input=Scene{v:Vec::with_capacity(4*n),t:Vec::with_capacity(n),s:Vec::with_capacity(n)};
 for i in 0..n{
  let x=(i%16)as f32;let y=((i/256)%16)as f32+if i%11==0{0.5}else{0.0};let z=((i/16)%16)as f32;
  let mut corners=[(0,0),(0,1),(1,1),(1,0)];
  if i%3==0 {corners.reverse()}
  for (j,(dx,dz)) in corners.into_iter().enumerate(){
   let g=((i+j)%256)as u32;
   input.v.push(TerrainVertex{pos:[x+dx as f32,y,z+dz as f32],uv:[dx*32768,dz*32768],layer:if i%5==0{mesher::OPAQUE_LAYER|7}else{7},light:0x40f0,color:0xff00_0000|g*0x010101});
  }
  input.t.push(packed::WHITE);
  input.s.push(TerrainSource::new(i as u32,[(i%16)as i32,((i/256)%16)as i32,((i/16)%16)as i32],0,false));
 }
 input
}
struct Buffers{v:Vec<TerrainVertex>,t:Vec<u32>,s:Vec<TerrainSource>,p:Vec<[u32;6]>,sides:sides::Sides}
impl Buffers{
 fn new()->Self{Self{v:vec![],t:vec![],s:vec![],p:vec![],sides:sides::Sides::default()}}
 fn refill(&mut self,i:&Scene){
  // Retain output vectors: sorting swaps tint/source ownership with its TLS.
  self.v.clear();self.v.extend_from_slice(&i.v);
  self.t.clear();self.t.extend_from_slice(&i.t);
  self.s.clear();self.s.extend_from_slice(&i.s);
 }
 fn sort_pack(&mut self){
  self.sides=sides::sort_sourced(black_box(&mut self.v),black_box(&mut self.t),black_box(&mut self.s));
  packed::layout_into(black_box(&self.v),black_box(&self.t),black_box(&mut self.p));
  black_box(&self.p);
 }
 fn equals(&self,b:&Self){
  assert_eq!(self.sides,b.sides);assert_eq!(self.p,b.p);assert_eq!(self.t,b.t);assert_eq!(self.s,b.s);
  assert_eq!(self.v.len(),b.v.len());assert!(self.v.iter().zip(&b.v).all(|(x,y)|mesher::words(x)==mesher::words(y)));
 }
}
fn expected(i:&Scene)->Buffers{let mut b=Buffers::new();b.refill(i);b.sort_pack();b}
fn usage()->usize{mesher::scratch_caps().iter().sum()}
#[derive(Debug)]
struct ResultRow{pre:usize,retained:usize,after:usize,idle:[u64;3],resume:[u64;3],steady:[u64;3]}
fn run(policy:u8,prev:&Scene,next:&Scene,exp_prev:&Buffers,exp_next:&Buffers)->ResultRow{
 std::thread::scope(|s|s.spawn(move||{
  let mut b=Buffers::new();
  // Each trial starts fresh TLS; reach warm active state with 4 matching meshes.
  for _ in 0..4{b.refill(prev);b.sort_pack();b.equals(exp_prev)}
  let pre=usage();assert!(pre>0);
  // Model physical idle with already-tested hook. No sleep/time-of-day wait.
  let idle=measured(||match policy{0=>{},1=>actual_streaming_override(),2=>mesher::bounded_release(),_=>unreachable!()});
  let retained=usage();match policy{0=>assert_eq!(pre,retained),1=>assert_eq!(retained,0),2=>assert!(retained<=80*1024),_=>{}}
  b.refill(next);
  let resume=measured(||b.sort_pack());
  let after=usage();b.equals(exp_next);
  let mut steady=[0;3];
  for _ in 0..8{b.refill(next);let t=measured(||b.sort_pack());b.equals(exp_next);for i in 0..3{steady[i]+=t[i]}}
  ResultRow{pre,retained,after,idle,resume,steady}
 }).join().unwrap())
}
fn repeated(policy:u8,n:usize){
 let i=scene(n);let expected=expected(&i);mesher::release_worker_scratch();
 std::thread::scope(|scope|scope.spawn(||{
 let mut b=Buffers::new();
 for _ in 0..4{
  b.refill(&i);b.sort_pack();b.equals(&expected);
  let prev=usage();
  if policy==1{actual_streaming_override()}else if policy==2{mesher::bounded_release()}
  let after=usage();
  if policy==1{assert_eq!(after,0)}else if policy==2{assert!(after<=80*1024)}else{assert_eq!(after,prev)}
  b.refill(&i);b.sort_pack();b.equals(&expected);
 }
 }).join().unwrap());
}
fn main(){
 for n in [512,600] {for p in 0..3{repeated(p,n)}}
 let pairs:usize=std::env::args().nth(1).unwrap().parse().unwrap();
 let mode=if cfg!(ledger){"alloc"}else{"ns"};
 println!("mode,case,pair,order,policy,pre_bytes,retained_bytes,next_bytes,idle_x,idle_realloc,idle_free,resume_x,resume_realloc,resume_free,steady8_x,steady8_realloc,steady8_free");
 for (name,n,m) in [("small_small",256,256),("under_cap",512,512),("over_cap",600,600),("mid_mid",1024,1024),("large_large",4096,4096),("large_small",4096,256),("small_large",256,4096)]{
  let prev=scene(n);let next=scene(m);let before=expected(&prev);let after=expected(&next);mesher::release_worker_scratch();
  for pair in 0..pairs{
   let order=[[0,1,2],[1,2,0],[2,0,1],[2,1,0],[0,2,1],[1,0,2]][pair%6];
   for v in order{
    let r=run(v,&prev,&next,&before,&after);let [a,b,c]=r.idle;let [d,e,f]=r.resume;let [g,h,i]=r.steady;
    println!("{mode},{name},{pair},{},{},{},{},{},{a},{b},{c},{d},{e},{f},{g},{h},{i}",pair%6,v,r.pre,r.retained,r.after);
   }
  }
 }
}
