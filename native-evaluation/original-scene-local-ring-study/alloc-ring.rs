// Actual warmed Rust allocation calls for full scene/render/default swap.
// GL driver's C heap and inline objects excluded, same actual contexts.
include!("modules-ring.rs");include!("egl_helpers.rs");include!("fixture-copy.rs");include!("pbuffer.rs");include!("fixture-ring.rs");include!("workload-ring.rs");
use std::alloc::{GlobalAlloc,Layout,System};use std::cell::Cell;
#[derive(Clone,Copy,Default,Debug,PartialEq,Eq)]struct Counts{alloc:u64,realloc:u64,free:u64,requested_new:u64,requested_realloc:u64,freed:u64,delta:i64,peak_delta:i64}
std::thread_local!{static ACTIVE:Cell<bool>=const{Cell::new(false)};static COUNTS:Cell<Counts>=const{Cell::new(Counts{alloc:0,realloc:0,free:0,requested_new:0,requested_realloc:0,freed:0,delta:0,peak_delta:0})};}
fn upd(f:impl FnOnce(&mut Counts)){if ACTIVE.try_with(Cell::get).unwrap_or(false){COUNTS.with(|c|{let mut x=c.get();f(&mut x);x.peak_delta=x.peak_delta.max(x.delta);c.set(x)})}}
struct Track;
unsafe impl GlobalAlloc for Track{
 unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){upd(|x|{x.alloc+=1;x.requested_new+=l.size()as u64;x.delta+=l.size()as i64})}p}
 unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){upd(|x|{x.alloc+=1;x.requested_new+=l.size()as u64;x.delta+=l.size()as i64})}p}
 unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{let z=unsafe{System.realloc(p,l,n)};if !z.is_null(){upd(|x|{x.realloc+=1;x.requested_realloc+=n as u64;x.delta+=n as i64-l.size()as i64})}z}
 unsafe fn dealloc(&self,p:*mut u8,l:Layout){upd(|x|{x.free+=1;x.freed+=l.size()as u64;x.delta-=l.size()as i64});unsafe{System.dealloc(p,l)}}
}
#[global_allocator]static A:Track=Track;
fn start(){COUNTS.with(|c|c.set(Counts::default()));ACTIVE.with(|a|a.set(true))}
fn stop()->Counts{ACTIVE.with(|a|a.set(false));COUNTS.with(Cell::get)}
fn run(a:&mut impl Engine,profile:&str)->(u64,Counts){start();let mut h=0xcbf29ce484222325;for i in 0..REPS{let x=cpu_scene(a,profile,i);let r=a.draw();let s=a.swap();assert_eq!(r,s.source);h=fold(h,x.pose_digest);h=fold(h,x.ray_digest);h=fold(h,r.sequence)}(h,stop())}
fn main(){
 let r=fixtures::registry(false);let(map,_,full)=storage_sizes();println!("width,height,mode,profile,path,frames,allocs,reallocs,frees,new_requested,realloc_requested,freed,net_requested_delta,peak_requested_delta,owner_payload_bytes,owner_metadata_bytes,renderer_cpu_named,renderer_gpu_live,attachment_bytes,map_inline,service_extra,digest");
 let sz=Surface{width:160,height:120};let p=Pbuffer::new(sz,RGBA8).unwrap();let ctx=CopyContext::new().unwrap();let rc=rp::CopyContext::new().unwrap();
 for cache in[0,1024*1024]{for profile in["static","mixed","contact"]{
  let mut a=Base::new(&r,&ctx,sz,cache,center(),start_pose(profile));let mut b=Ring::new(&r,&rc,sz,cache,center(),start_pose(profile));assert_eq!(a.draw(),b.draw());assert_eq!(a.swap(),b.swap());
  let(ha,m)=run(&mut a,profile);let(hb,n)=run(&mut b,profile);assert_eq!(ha,hb);assert_eq!(m,n);same_pose(&a,&b,sz.width as f32/sz.height as f32);assert_eq!(a.owner_memory(),b.owner_memory());assert_eq!(a.memory(),b.memory());let owner=a.owner_memory();let mem=a.memory();
  for (i,x)in[(0,m),(1,n)]{println!("{},{},{},{profile},{},{REPS},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{ha:016x}",sz.width,sz.height,if cache==0{"diagnostic"}else{"float_cache"},if i==0{"direct"}else{"ring"},x.alloc,x.realloc,x.free,x.requested_new,x.requested_realloc,x.freed,x.delta,x.peak_delta,owner.resident_bytes,owner.metadata_bytes,mem.cpu_named,mem.gpu_live,mem.attachment,if i==0{0}else{map},if i==0{0}else{full});}
  a.close();b.close();
 }}p.destroy();
}
