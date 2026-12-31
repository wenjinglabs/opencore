//! Actual thread-local requested map-build and hot-operation allocation counts.
mod workload;use local_ring::*;use workload::*;use std::{alloc::{GlobalAlloc,Layout,System},cell::Cell};
#[derive(Clone,Copy,Default)]struct Count{live:usize,peak:usize,allocs:u64,reallocs:u64}
thread_local!{static ACTIVE:Cell<bool>=const{Cell::new(false)};static C:Cell<Count>=const{Cell::new(Count{live:0,peak:0,allocs:0,reallocs:0})};}
fn acc(f:impl FnOnce(&mut Count)){if ACTIVE.try_with(Cell::get).unwrap_or(false){C.with(|c|{let mut x=c.get();f(&mut x);x.peak=x.peak.max(x.live);c.set(x)})}}
struct Track;unsafe impl GlobalAlloc for Track{
 unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){acc(|x|{x.live+=l.size();x.allocs+=1})}p}
 unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){acc(|x|{x.live+=l.size();x.allocs+=1})}p}
 unsafe fn realloc(&self,p:*mut u8,l:Layout,s:usize)->*mut u8{let p=unsafe{System.realloc(p,l,s)};if !p.is_null(){acc(|x|{x.live=x.live.checked_sub(l.size()).unwrap()+s;x.reallocs+=1})}p}
 unsafe fn dealloc(&self,p:*mut u8,l:Layout){acc(|x|x.live=x.live.checked_sub(l.size()).unwrap());unsafe{System.dealloc(p,l)}}
}
#[global_allocator]static A:Track=Track;fn read()->Count{C.with(Cell::get)}
fn start(){C.with(|c|c.set(Count::default()));ACTIVE.with(|a|a.set(true));}
fn finish()->Count{let c=read();ACTIVE.with(|a|a.set(false));assert_eq!(c.live,0);assert_eq!(c.peak,0);assert_eq!(c.allocs,0);assert_eq!(c.reallocs,0);c}
fn main(){
 let r=registry();println!("operation,shape,mode,path,operations,allocs,reallocs,peak_requested,net_requested,sidecar_bytes,session_extra_bytes");
 for(rad,h)in[(1,2),(3,8)]{let f=frame(rad,h,-3,-64,-4);let codes=[air(&r),rock(&r),0,r.parse_line("native_demo:unsupported").unwrap().raw()];let o=init(&r,f,|c|sample(c,codes));let local=LocalFrame::from_frame(f);
  start();let map=LocalLookup::new(&o);let c=finish();println!("map_build,r{rad}h{h},geometry,ring,1,{},{},{},{},{},{}",c.allocs,c.reallocs,c.peak,c.live,map_bytes(),ring_size_diff());
  let q=raw_queries(&r,f,"local_seam");let want=raw_expected(&q);
  // Use values from actual committed owner, independent selected scope.
  for p in 0..2{start();let got=std::hint::black_box(raw_run(&o,&map,local,&q,p));assert_eq!(got,want);let c=finish();println!("raw,r{rad}h{h},local_seam,{},{},{},{},{},{},{},{}",if p==0{"direct"}else{"ring"},q.len(),c.allocs,c.reallocs,c.peak,c.live,if p==0{0}else{map_bytes()},if p==0{0}else{ring_size_diff()});}
 }
 for mode in MOTION_CASES{let(mut a,mut b)=setup_motion(&r,mode);let q=controls(mode);
   start();let ha=motion_run(&mut a,&q);let ca=finish();start();let hb=motion_run(&mut b,&q);let cb=finish();assert_eq!(ha,hb);
   for(p,c)in[("direct",ca),("ring",cb)]{println!("motion,r1h2,{mode},{p},{},{},{},{},{},{},{}",q.len(),c.allocs,c.reallocs,c.peak,c.live,if p=="ring"{map_bytes()}else{0},if p=="ring"{ring_size_diff()}else{0});}
 }
 let(a,b)=setup_motion(&r,"mixed");for mode in RAY_CASES{let q=rays(mode);start();let ha=ray_run(&q,|x|ray_a(&a,x.o,x.d,x.reach));let ca=finish();start();let hb=ray_run(&q,|x|ray_b(&b,x.o,x.d,x.reach));let cb=finish();assert_eq!(ha,hb);
   for(p,c)in[("direct",ca),("ring",cb)]{println!("ray,r1h2,{mode},{p},{},{},{},{},{},{},{}",q.len(),c.allocs,c.reallocs,c.peak,c.live,if p=="ring"{map_bytes()}else{0},if p=="ring"{ring_size_diff()}else{0});}
 }
}
