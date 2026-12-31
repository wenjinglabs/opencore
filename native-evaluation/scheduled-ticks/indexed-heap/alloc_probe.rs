//! Separate queue-only allocator accounting (not timing). Requested live
//! backing bytes, not RSS/allocator rounding or allocator internal scratch.
//! Token/trace/workload inputs allocated outside active tracking interval.
#![allow(dead_code)]
mod heap;mod workload;
use heap::{Indexed,queue::*};
use workload::{CASES,Case,run};
use std::{alloc::{GlobalAlloc,Layout,System},cell::Cell};
#[derive(Clone,Copy,Debug,Default)]struct Counter{live:usize,peak:usize,allocs:u64,reallocs:u64,deallocs:u64}
thread_local!{
    static ACTIVE:Cell<bool>=const{Cell::new(false)};
    static COUNTER:Cell<Counter>=const{Cell::new(Counter{live:0,peak:0,allocs:0,reallocs:0,deallocs:0})};
}
fn account(f:impl FnOnce(&mut Counter)){
    if ACTIVE.try_with(Cell::get).unwrap_or(false){COUNTER.with(|c|{let mut x=c.get();f(&mut x);x.peak=x.peak.max(x.live);c.set(x)})}
}
struct Tracking;
unsafe impl GlobalAlloc for Tracking{
    unsafe fn alloc(&self,l:Layout)->*mut u8{
        let p=unsafe{System.alloc(l)};if !p.is_null(){account(|x|{x.live+=l.size();x.allocs+=1;})}p
    }
    unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{
        let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){account(|x|{x.live+=l.size();x.allocs+=1;})}p
    }
    unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{
        let out=unsafe{System.realloc(p,l,n)};if !out.is_null(){account(|x|{x.live=x.live.checked_sub(l.size()).expect("tracked realloc")+n;x.reallocs+=1;})}out
    }
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){
        account(|x|{x.live=x.live.checked_sub(l.size()).expect("tracked drop");x.deallocs+=1;});
        unsafe{System.dealloc(p,l)}
    }
}
#[global_allocator]static ALLOC:Tracking=Tracking;
fn read()->Counter{COUNTER.with(Cell::get)}
fn measure<Q:TickQueue<u32>>(label:&str,c:Case,make:impl FnOnce()->Q,backing:impl Fn(&Q)->(usize,usize,usize),trim:impl FnOnce(&mut Q)->bool){
    let mut tokens=Vec::with_capacity(c.n as usize);
    // All queue allocations and deallocations between these boundaries.
    COUNTER.with(|x|x.set(Counter::default()));ACTIVE.with(|x|x.set(true));
    let mut q=make();let mut full=0;let mut full_back=(0,0,0);let mut empty=0;
    let d=run(&mut q,c,&mut tokens,None,|q,drained|{
        if drained{empty=read().live}else{full=read().live;full_back=backing(q)}
    });
    let end_back=backing(&q);let metrics=q.metrics();let before=read();assert_eq!(before.live,empty);
    let applied=trim(&mut q);let after_trim=read().live;
    if applied{assert_eq!(q.len(),0);assert_eq!(backing(&q).0,0);assert_eq!(after_trim,0)}
    drop(q);let final_count=read();ACTIVE.with(|x|x.set(false));assert_eq!(final_count.live,0);
    println!("{},{},{},{},{:016x},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
        c.name,label,d.operations(),d.emitted,d.hash,metrics.peak_live,size_of::<Q>(),full,before.peak,empty,
        before.allocs,before.reallocs,before.deallocs,final_count.deallocs,
        full_back.0,full_back.1,full_back.2,end_back.0,applied,after_trim,final_count.live);
}
fn main(){
    println!("case,path,operations,emitted,trace_digest,peak_live,inline_bytes,full_requested_bytes,peak_requested_bytes,empty_requested_bytes,allocs,reallocs,deallocs_before_drop,deallocs_after_drop,full_vector_backing_bytes,full_slot_capacity,full_heap_capacity,empty_vector_backing_bytes,trim_applied,post_trim_requested_bytes,post_drop_requested_bytes");
    for c in CASES{
        measure("sorted",c,||Sorted::<u32>::new(0,c.limit).unwrap(),|_|(0,0,0),|_|false);
        measure("wheel",c,||Wheel::<u32>::new(0,c.limit).unwrap(),|_|(0,0,0),|_|false);
        measure("indexed",c,||Indexed::<u32>::new(0,c.limit).unwrap(),|q|{let b=q.backing();(b.vector_backing_bytes,b.slot_capacity,b.heap_capacity)},|q|q.release_empty_capacity());
    }
}
