// SPDX-License-Identifier: Apache-2.0
// Separate allocation probe, never used for CPU timing.
mod window;
use window::{Window,Frame,Shape,Key};
use std::{alloc::{GlobalAlloc,Layout,System},collections::BTreeMap,sync::atomic::{AtomicUsize,Ordering::Relaxed}};
static LIVE:AtomicUsize=AtomicUsize::new(0);
struct Count;
unsafe impl GlobalAlloc for Count{
    unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){LIVE.fetch_add(l.size(),Relaxed);}p}
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){LIVE.fetch_sub(l.size(),Relaxed);unsafe{System.dealloc(p,l)}}
    unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{let q=unsafe{System.realloc(p,l,n)};if !q.is_null(){if n>=l.size(){LIVE.fetch_add(n-l.size(),Relaxed);}else{LIVE.fetch_sub(l.size()-n,Relaxed);}}q}
}
#[global_allocator]static A:Count=Count;
fn tag(k:Key)->u32{(k.x as u32).wrapping_mul(31)^(k.y as u32).wrapping_mul(7)^k.z as u32}
fn main(){
 println!("radius,height,sections,ring_requested,map_requested,ring_vec_backing,staged_peak_metadata");
 for(r,h)in[(1,1),(1,8),(3,4),(3,8)]{
    let s=Shape::new(r,h).unwrap();let f=Frame::new(s,-1_000_000,1_000_000,-4).unwrap();let keys=f.keys().collect::<Vec<_>>();let tags=keys.iter().copied().map(tag).collect::<Vec<_>>();
    let before=LIVE.load(Relaxed);let mut w=Window::new(f,&tags,2*s.count()).unwrap();let ring=LIVE.load(Relaxed)-before;
    let before_map=LIVE.load(Relaxed);let map=keys.iter().copied().map(|k|(k,w.get(k).unwrap())).collect::<BTreeMap<_,_>>();
    let mem=LIVE.load(Relaxed)-before_map;std::hint::black_box(&map);drop(map);
    assert_eq!(LIVE.load(Relaxed),before_map);assert_eq!(ring,w.backing());
    let target=Frame::new(s,1000,-1000,8).unwrap();let t=w.begin(target).unwrap();assert_eq!(w.incoming(t).unwrap().len(),s.count());
    let peak=w.peak_pending_backing();w.cancel(t).unwrap();assert_eq!(LIVE.load(Relaxed),before_map);
    println!("{r},{h},{},{ring},{mem},{},{peak}",s.count(),w.backing());drop(w);
 }
}
