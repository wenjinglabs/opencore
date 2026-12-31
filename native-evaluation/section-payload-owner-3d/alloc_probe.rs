//! Separate requested heap accounting, no CPU timing / physical RSS.
#![allow(dead_code)]mod owner;mod workload;
use owner::*;use workload::*;use std::{alloc::{GlobalAlloc,Layout,System},cell::Cell};
#[derive(Clone,Copy,Default,Debug)]struct Counter{live:usize,peak:usize,allocs:u64,reallocs:u64}
thread_local!{static ACTIVE:Cell<bool>=const{Cell::new(false)};static C:Cell<Counter>=const{Cell::new(Counter{live:0,peak:0,allocs:0,reallocs:0})};}
fn count(f:impl FnOnce(&mut Counter)){if ACTIVE.try_with(Cell::get).unwrap_or(false){C.with(|c|{let mut n=c.get();f(&mut n);n.peak=n.peak.max(n.live);c.set(n);})}}
struct Track;
unsafe impl GlobalAlloc for Track{
 unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){count(|n|{n.live+=l.size();n.allocs+=1})}p}
 unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){count(|n|{n.live+=l.size();n.allocs+=1})}p}
 unsafe fn realloc(&self,p:*mut u8,l:Layout,size:usize)->*mut u8{let p=unsafe{System.realloc(p,l,size)};if !p.is_null(){count(|n|{n.live=n.live.checked_sub(l.size()).unwrap()+size;n.reallocs+=1})}p}
 unsafe fn dealloc(&self,p:*mut u8,l:Layout){count(|n|n.live=n.live.checked_sub(l.size()).unwrap());unsafe{System.dealloc(p,l)}}
}
#[global_allocator]static A:Track=Track;
fn start(){C.with(|x|x.set(Counter::default()));ACTIVE.with(|x|x.set(true));}fn read()->Counter{C.with(Cell::get)}fn stop()->Counter{ACTIVE.with(|x|x.set(false));read()}
fn main(){
 println!("mode,radius,height,resident,live_requested,peak_requested,allocs,reallocs,net_after_drop,payload_bytes,metadata_bytes,peak_retained_payload,peak_reserved_payload,peak_metadata");
 for (r,h) in CASES{let s=ShapeCase{r,h};let reg=reg();let frame=s.start();let input=encoded(&reg,frame);let refs:Vec<_>=input.iter().map(|x|x.bytes()).collect();let n=refs.len();
  start();let o=PayloadOwner::new(&reg,frame,limits(frame),&refs).unwrap();let m=o.memory();let c=read();assert_eq!(c.live,m.resident_bytes+m.metadata_bytes);drop(o);let end=stop();assert_eq!(end.live,0);
  println!("initial,{r},{h},{n},{},{},{},{},{},{},{},{},{},{}",c.live,c.peak,c.allocs,c.reallocs,end.live,m.resident_bytes,m.metadata_bytes,m.peak_retained_bytes,m.peak_reserved_bytes,m.peak_metadata_bytes);
  let o=init(&reg,frame,&input);start();let map=map(&o);let c=read();assert_eq!(map.len(),n);drop(map);let end=stop();assert_eq!(end.live,0);
  println!("borrowed_map,{r},{h},{n},{},{},{},{},{},0,{},0,0,0",c.live,c.peak,c.allocs,c.reallocs,end.live,c.live);
 }
 for (r,h)in [(1,2),(3,8)]{let s=ShapeCase{r,h};let reg=reg();let frame=s.start();let input=encoded(&reg,frame);let refs:Vec<_>=input.iter().map(|x|x.bytes()).collect();let n=refs.len();
  for mode in MOVES{let cases=stages(&reg,s,mode);start();let mut o=PayloadOwner::new(&reg,frame,limits(frame),&refs).unwrap();
   for a in &cases{let t=o.begin(a.target).unwrap();let m=o.memory();assert_eq!(read().live,m.resident_bytes+m.staged_bytes+m.metadata_bytes);
    for (&key,b)in a.keys.iter().zip(&a.bytes){o.stage(t,key,b.bytes()).unwrap();let m=o.memory();assert_eq!(read().live,m.resident_bytes+m.staged_bytes+m.metadata_bytes)}
    let before=read();o.commit(t).unwrap();let after=read();assert_eq!(before.allocs,after.allocs);assert_eq!(before.reallocs,after.reallocs);let m=o.memory();assert_eq!(after.live,m.resident_bytes+m.metadata_bytes);
   }
   let m=o.memory();let c=read();assert!(c.peak<=m.peak_reserved_bytes+m.peak_metadata_bytes);drop(o);let end=stop();assert_eq!(end.live,0);
   println!("{mode},{r},{h},{n},{},{},{},{},{},{},{},{},{},{}",c.live,c.peak,c.allocs,c.reallocs,end.live,m.resident_bytes,m.metadata_bytes,m.peak_retained_bytes,m.peak_reserved_bytes,m.peak_metadata_bytes);
  }
 }
}
