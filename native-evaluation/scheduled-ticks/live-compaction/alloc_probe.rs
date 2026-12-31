//! Actual requested heap backing for queue-only operations, separate timing.
#![allow(dead_code)]
mod heap;mod workload;
use heap::queue::*;
use workload::{PEAK,CASES,setup,compact,phase};
use std::{alloc::{GlobalAlloc,Layout,System},cell::Cell};
#[derive(Clone,Copy,Debug,Default)]struct Count{live:usize,peak:usize,allocs:u64,reallocs:u64,deallocs:u64}
thread_local!{
    static ACTIVE:Cell<bool>=const{Cell::new(false)};
    static C:Cell<Count>=const{Cell::new(Count{live:0,peak:0,allocs:0,reallocs:0,deallocs:0})};
}
fn account(f:impl FnOnce(&mut Count)){
    if ACTIVE.try_with(Cell::get).unwrap_or(false){C.with(|c|{let mut x=c.get();f(&mut x);x.peak=x.peak.max(x.live);c.set(x)})}
}
struct Tracking;
unsafe impl GlobalAlloc for Tracking{
    unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){account(|x|{x.live+=l.size();x.allocs+=1;})}p}
    unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){account(|x|{x.live+=l.size();x.allocs+=1;})}p}
    unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{let y=unsafe{System.realloc(p,l,n)};if !y.is_null(){account(|x|{x.live=x.live.checked_sub(l.size()).unwrap()+n;x.reallocs+=1;})}y}
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){account(|x|{x.live=x.live.checked_sub(l.size()).unwrap();x.deallocs+=1;});unsafe{System.dealloc(p,l)}}
}
#[global_allocator]static TRACK:Tracking=Tracking;
fn read()->Count{C.with(Cell::get)}
fn reset_peak(){C.with(|c|{let mut x=c.get();x.peak=x.live;c.set(x)})}
fn main(){
    println!("case,path,initial_live,phase_ops,phase_emitted,phase_digest,phase_live,setup_peak_requested,before_requested,compaction_peak_requested,after_requested,phase_peak_requested,phase_end_requested,before_vector_bytes,after_vector_bytes,compaction_peak_vector_bytes,compaction_allocations,compaction_reallocations,phase_allocations,phase_reallocations,net_after_drop_requested");
    for c in CASES{for do_compact in [false,true]{
        let mut tokens=Vec::with_capacity(PEAK);C.with(|x|x.set(Count::default()));ACTIVE.with(|x|x.set(true));
        let mut q=setup(c,&mut tokens);let before=read();let before_v=q.backing().vector_backing_bytes;reset_peak();
        let rep=if do_compact{Some(compact(&mut q))}else{None};
        let after=read();let after_v=q.backing().vector_backing_bytes;
        if let Some(r)=rep{
            // Exact full queue requested peak includes unchanged key
            // index nodes, not hypothetical physical allocator RSS.
            assert_eq!(after.peak,before.live+r.new_vector_bytes);
            assert_eq!(before.live-after.live,r.old_vector_bytes-r.new_vector_bytes);
            assert_eq!(after.allocs-before.allocs,2);assert_eq!(after.reallocs-before.reallocs,0);
        }else{assert_eq!(after.live,before.live)}
        reset_peak();let work=phase(&mut q,c,&mut tokens,None);let end=read();drop(q);
        let closed=read();ACTIVE.with(|x|x.set(false));assert_eq!(closed.live,0);
        println!("{},{},{},{},{},{:016x},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            c.label,if do_compact{"compact"}else{"retain"},c.live,work.ops,work.emitted,work.digest,work.live,before.peak,before.live,after.peak,after.live,end.peak,end.live,
            before_v,after_v,rep.map_or(before_v,|r|r.peak_vector_bytes),after.allocs-before.allocs,after.reallocs-before.reallocs,end.allocs-after.allocs,end.reallocs-after.reallocs,closed.live);
    }}
}
