// SPDX-License-Identifier: Apache-2.0
//! Test/profiling only: counts exact *requested* Rust heap bytes, not RSS.
//! Single-thread benchmark. Allocation failure hook is used by directed tests.
use std::{alloc::{GlobalAlloc,Layout,System},sync::atomic::{AtomicBool,AtomicUsize,Ordering::Relaxed}};
pub struct Count;
static LIVE:AtomicUsize=AtomicUsize::new(0);
static ON:AtomicBool=AtomicBool::new(false);
static BASE:AtomicUsize=AtomicUsize::new(0);
static PEAK:AtomicUsize=AtomicUsize::new(0);
static N:AtomicUsize=AtomicUsize::new(0);
static BYTES:AtomicUsize=AtomicUsize::new(0);
static LARGE_N:AtomicUsize=AtomicUsize::new(0);
static LARGE_BYTES:AtomicUsize=AtomicUsize::new(0);
static EXACT:AtomicUsize=AtomicUsize::new(0);
static EXACT_N:AtomicUsize=AtomicUsize::new(0);
static FAIL_EXACT:AtomicUsize=AtomicUsize::new(0);
fn add(size:usize,old:usize){
 let live=if size>=old{LIVE.fetch_add(size-old,Relaxed)+size-old}else{LIVE.fetch_sub(old-size,Relaxed)-(old-size)};
 if ON.load(Relaxed){
  N.fetch_add(1,Relaxed);BYTES.fetch_add(size,Relaxed);
  if size>=4096{LARGE_N.fetch_add(1,Relaxed);LARGE_BYTES.fetch_add(size,Relaxed);}
  if size==EXACT.load(Relaxed){EXACT_N.fetch_add(1,Relaxed);}
  PEAK.fetch_max(live.saturating_sub(BASE.load(Relaxed)),Relaxed);
 }
}
unsafe impl GlobalAlloc for Count{
 unsafe fn alloc(&self,l:Layout)->*mut u8{if l.size()==FAIL_EXACT.load(Relaxed){return std::ptr::null_mut()}let p=unsafe{System.alloc(l)};if !p.is_null(){add(l.size(),0)}p}
 unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{if l.size()==FAIL_EXACT.load(Relaxed){return std::ptr::null_mut()}let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){add(l.size(),0)}p}
 unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{if n==FAIL_EXACT.load(Relaxed){return std::ptr::null_mut()}let q=unsafe{System.realloc(p,l,n)};if !q.is_null(){add(n,l.size())}q}
 unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{System.dealloc(p,l)};LIVE.fetch_sub(l.size(),Relaxed);}
}
#[cfg(not(wire_plain))]
#[global_allocator]static ALLOC:Count=Count;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Stats{pub n:usize,pub bytes:usize,pub peak:usize,pub large_n:usize,pub large_bytes:usize,pub exact_n:usize}
pub fn begin(exact:usize){assert!(!ON.load(Relaxed));BASE.store(LIVE.load(Relaxed),Relaxed);for x in [&PEAK,&N,&BYTES,&LARGE_N,&LARGE_BYTES,&EXACT_N]{x.store(0,Relaxed)}EXACT.store(exact,Relaxed);ON.store(true,Relaxed)}
pub fn end()->Stats{ON.store(false,Relaxed);Stats{n:N.load(Relaxed),bytes:BYTES.load(Relaxed),peak:PEAK.load(Relaxed),large_n:LARGE_N.load(Relaxed),large_bytes:LARGE_BYTES.load(Relaxed),exact_n:EXACT_N.load(Relaxed)}}
pub fn fail_exact(n:usize){FAIL_EXACT.store(n,Relaxed)}
