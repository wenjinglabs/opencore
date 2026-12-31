//! Separate requested allocation accounting. Consumer state/fixture excluded.
#![allow(dead_code)]mod heap;mod workload;
use heap::queue::Event;use workload::*;use std::{alloc::{GlobalAlloc,Layout,System},cell::Cell};
#[derive(Clone,Copy,Default)]struct Count{live:usize,peak:usize,local_peak:usize,allocs:u64,reallocs:u64}
thread_local!{static ACTIVE:Cell<bool>=const{Cell::new(false)};static C:Cell<Count>=const{Cell::new(Count{live:0,peak:0,local_peak:0,allocs:0,reallocs:0})};}
fn acc(f:impl FnOnce(&mut Count)){if ACTIVE.try_with(Cell::get).unwrap_or(false){C.with(|c|{let mut x=c.get();f(&mut x);x.peak=x.peak.max(x.live);x.local_peak=x.local_peak.max(x.live);c.set(x)})}}
struct Track;unsafe impl GlobalAlloc for Track{
 unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){acc(|x|{x.live+=l.size();x.allocs+=1})}p}
 unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){acc(|x|{x.live+=l.size();x.allocs+=1})}p}
 unsafe fn realloc(&self,p:*mut u8,l:Layout,s:usize)->*mut u8{let p=unsafe{System.realloc(p,l,s)};if !p.is_null(){acc(|x|{x.live=x.live.checked_sub(l.size()).unwrap()+s;x.reallocs+=1})}p}
 unsafe fn dealloc(&self,p:*mut u8,l:Layout){acc(|x|x.live=x.live.checked_sub(l.size()).unwrap());unsafe{System.dealloc(p,l)}}
}
#[global_allocator]static A:Track=Track;
fn read()->Count{C.with(Cell::get)}fn reset(){C.with(|c|{let mut x=c.get();x.local_peak=x.live;c.set(x)})}
fn main(){println!("case,path,old_requested,setup_peak,buffer_requested,before_run,run_peak,after_run,retained_queue,run_allocs,run_reallocs,net_after_drop,digest");
 for c in CASES{let p=plan(c);for i in 0..4{let mut state=consumer_state();C.with(|c|c.set(Count::default()));ACTIVE.with(|x|x.set(true));let mut q=make(&p);let old=read();let mut out=if i==0{vec![]}else{vec![SENTINEL;c.cap]};let buf=out.capacity()*size_of::<Event<u64>>();let before=read();assert_eq!(before.live,old.live+buf);reset();
    let z=match i{0=>run::<0>(&p,&mut q,&mut out,&mut state),1=>run::<1>(&p,&mut q,&mut out,&mut state),2=>run::<2>(&p,&mut q,&mut out,&mut state),3=>run::<3>(&p,&mut q,&mut out,&mut state),_=>unreachable!()};let end=read();assert_eq!(before.allocs,end.allocs);assert_eq!(before.reallocs,end.reallocs);assert_eq!(end.local_peak,before.live);assert!(end.live<=before.live);assert_eq!(z.digest,p.digest);
    let retained=end.live-buf;drop(out);drop(q);let closed=read();ACTIVE.with(|x|x.set(false));assert_eq!(closed.live,0);assert_eq!(state,p.state);
    println!("{},{},{},{},{buf},{},{},{},{retained},{},{},{},{:016x}",c.name,PATHS[i],old.live,old.peak,before.live,end.local_peak,end.live,end.allocs-before.allocs,end.reallocs-before.reallocs,closed.live,z.digest);
 }}
}
