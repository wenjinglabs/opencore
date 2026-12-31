// SPDX-License-Identifier: Apache-2.0
//! Requested Rust heap bytes only, for single-thread source probe.
//! No RSS, allocator rounding, stack, OS, renderer or physical peak claim.
use std::{alloc::{GlobalAlloc,Layout,System},sync::atomic::{AtomicUsize,AtomicBool,Ordering::Relaxed}};
static LIVE:AtomicUsize=AtomicUsize::new(0);
static ON:AtomicBool=AtomicBool::new(false);
static START:AtomicUsize=AtomicUsize::new(0);
static MAX:AtomicUsize=AtomicUsize::new(0);
static REQUESTS:AtomicUsize=AtomicUsize::new(0);
static REQUEST_BYTES:AtomicUsize=AtomicUsize::new(0);
pub struct Count;
fn add(n:usize,old:usize){
 let live=if n>=old{LIVE.fetch_add(n-old,Relaxed)+n-old}else{LIVE.fetch_sub(old-n,Relaxed)-(old-n)};
 if ON.load(Relaxed){REQUESTS.fetch_add(1,Relaxed);REQUEST_BYTES.fetch_add(n,Relaxed);MAX.fetch_max(live,Relaxed);}
}
unsafe impl GlobalAlloc for Count{
 unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){add(l.size(),0)}p}
 unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){add(l.size(),0)}p}
 unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{let q=unsafe{System.realloc(p,l,n)};if !q.is_null(){add(n,l.size())}q}
 unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{System.dealloc(p,l)};LIVE.fetch_sub(l.size(),Relaxed);}
}
#[cfg(not(resident_plain))]
#[global_allocator]static ALLOC:Count=Count;
pub fn live()->usize{LIVE.load(Relaxed)}
#[derive(Clone,Copy,Debug)]pub struct M{pub start:usize,pub end:usize,pub peak:usize,pub n:usize,pub requested:usize}
pub fn measure<T>(f:impl FnOnce()->T)->(T,M){
 let start=live();START.store(start,Relaxed);MAX.store(start,Relaxed);REQUESTS.store(0,Relaxed);REQUEST_BYTES.store(0,Relaxed);ON.store(true,Relaxed);
 let v=std::hint::black_box(f());ON.store(false,Relaxed);
 (v,M{start,end:live(),peak:MAX.load(Relaxed),n:REQUESTS.load(Relaxed),requested:REQUEST_BYTES.load(Relaxed)})
}
