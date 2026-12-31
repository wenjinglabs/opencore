// Single-thread, single case per process. An accounting allocator tracks requested
// bytes of Rust-owned heap objects, not RSS/PSS, stack, OS or allocator overhead.
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use qa::paletted::{PalettedContainer as C, Strategy as S};
struct Meter;
static LIVE:AtomicUsize=AtomicUsize::new(0);
static PEAK:AtomicUsize=AtomicUsize::new(0);
fn plus(n:usize){let now=LIVE.fetch_add(n,Relaxed)+n;PEAK.fetch_max(now,Relaxed);}
unsafe impl GlobalAlloc for Meter{
    unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)}; if !p.is_null(){plus(l.size())};p}
    unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){plus(l.size())};p}
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{System.dealloc(p,l)};LIVE.fetch_sub(l.size(),Relaxed);}
    unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{let q=unsafe{System.realloc(p,l,n)};if !q.is_null(){if n>=l.size(){plus(n-l.size());}else{LIVE.fetch_sub(l.size()-n,Relaxed);}}q}
}
#[global_allocator] static A:Meter=Meter;
fn main(){
 let n=4096u32; let cluster:Vec<_>=(0..n).map(|i|65000+i%32).collect();
 let wide:Vec<_>=(0..n).map(|i|(i%32)*2114+u32::from(i%32==31)).collect();
 let base=LIVE.load(Relaxed);
 let probe=|a:&[u32]|{ let c=C::from_values(S::blocks(16),a); black_box(&c); drop(c); LIVE.load(Relaxed)-base };
 let before=probe(&cluster);let spread=probe(&wide);let after=probe(&cluster);
 println!("retained_bytes_after_cluster={before} after_spread={spread} after_cluster_again={after}");
}
