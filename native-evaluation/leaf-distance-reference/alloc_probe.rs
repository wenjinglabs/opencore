//! Separate requested heap backing, no performance timing.
#![allow(dead_code)]mod leaf;mod workload;
use workload::*;use std::{alloc::{GlobalAlloc,Layout,System},cell::Cell};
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
fn run<const F:bool>(p:&Plan){C.with(|c|c.set(Count::default()));ACTIVE.with(|a|a.set(true));let mut w=make::<F>(p);let before=read();assert_eq!(before.live,w.backing());let mut c=Counts{digest:0xcbf29ce484222325,..Counts::default()};for phase in &p.phases{edit_phase(&mut w,phase,&mut c);tick_phase(&mut w,phase,&mut c);check_phase(&w,phase,&mut c)}check_end(p,&c);let end=read();assert_eq!(end.live,before.live);assert_eq!(end.peak,before.live);assert_eq!(end.allocs,before.allocs);assert_eq!(end.reallocs,before.reallocs);drop(w);let closed=read();ACTIVE.with(|a|a.set(false));assert_eq!(closed.live,0);
 println!("{},{},{},{},{},{},{},{},{},{:016x}",p.c.name,if F{"frontier"}else{"scan"},p.shape.len(),before.live,before.peak,before.allocs,end.allocs-before.allocs,end.reallocs-before.reallocs,closed.live,c.digest);
}
fn main(){println!("case,path,cells,requested,peak_requested,initial_allocs,edit_tick_allocs,edit_tick_reallocs,net_after_drop,digest");for c in CASES{let p=plan(c);run::<false>(&p);run::<true>(&p);}}
