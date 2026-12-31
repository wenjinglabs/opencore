// Requested backing only. Separate instrumented build, no timing comparison.
#[derive(Clone,Copy,Default,Debug)]pub struct Counter{pub live:usize,pub peak:usize,pub allocs:u64,pub reallocs:u64,pub cumulative:u64}
#[cfg(alloc_probe)]mod tracking{
 use super::Counter;
 use std::{alloc::{GlobalAlloc,Layout,System},cell::Cell};
 thread_local!{static ACTIVE:Cell<bool>=const{Cell::new(false)};static C:Cell<Counter>=const{Cell::new(Counter{live:0,peak:0,allocs:0,reallocs:0,cumulative:0})};}
 fn count(f:impl FnOnce(&mut Counter)){if ACTIVE.try_with(Cell::get).unwrap_or(false){C.with(|c|{let mut n=c.get();f(&mut n);n.peak=n.peak.max(n.live);c.set(n);})}}
 struct Track;
 unsafe impl GlobalAlloc for Track{
  unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){count(|n|{n.live+=l.size();n.allocs+=1;n.cumulative+=l.size()as u64})}p}
  unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){count(|n|{n.live+=l.size();n.allocs+=1;n.cumulative+=l.size()as u64})}p}
  unsafe fn realloc(&self,p:*mut u8,l:Layout,size:usize)->*mut u8{let p=unsafe{System.realloc(p,l,size)};if !p.is_null(){count(|n|{n.live=n.live.checked_sub(l.size()).unwrap()+size;n.reallocs+=1;n.cumulative+=size as u64})}p}
  unsafe fn dealloc(&self,p:*mut u8,l:Layout){count(|n|n.live=n.live.checked_sub(l.size()).unwrap());unsafe{System.dealloc(p,l)}}
 }
 #[global_allocator]static A:Track=Track;
 pub fn start(){C.with(|x|x.set(Counter::default()));ACTIVE.with(|x|x.set(true));}
 pub fn read()->Counter{C.with(Cell::get)}
 pub fn phase(){C.with(|x|{let l=x.get().live;x.set(Counter{live:l,peak:l,..Default::default()});})}
 pub fn stop(){assert_eq!(read().live,0);ACTIVE.with(|x|x.set(false));}
 pub fn abort(){ACTIVE.with(|x|x.set(false));C.with(|x|x.set(Counter::default()));}
}
#[cfg(alloc_probe)]pub use tracking::*;
#[cfg(not(alloc_probe))]pub fn start(){}
#[cfg(not(alloc_probe))]pub fn read()->Counter{Counter::default()}
#[cfg(not(alloc_probe))]pub fn phase(){}
#[cfg(not(alloc_probe))]pub fn stop(){}

#[cfg(not(alloc_probe))]pub fn abort(){}
