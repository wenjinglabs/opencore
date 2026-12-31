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
 let fi=std::env::args().nth(1).unwrap(); let n=4096usize;
 let v:Vec<u32>=(0..n).map(|i|match fi.as_str(){"high32"=>65000+(i%32) as u32,"broad32"=>((i%32)*2101) as u32,"high512"=>65000+((i*37)%512) as u32,"hash"=>70000+(i%32) as u32,"lowbit_collide64"=>((i%64)*1024) as u32,"broad513"=>(((i*37)%513)*127) as u32,"broad4096"=>(((i*37)%4096)*15) as u32,_=>panic!("bad fixture")}).collect();
 let base=LIVE.load(Relaxed);PEAK.store(base,Relaxed);
 let c=C::from_values(S::blocks(32),black_box(&v));let resident=LIVE.load(Relaxed)-base;
 let peak=PEAK.load(Relaxed)-base;
 for (i,&x) in v.iter().enumerate(){assert_eq!(x,c.get(i));}
 drop(c);let retained=LIVE.load(Relaxed)-base;assert!(peak>=resident && resident>=retained);
 println!("{fi},{resident},{peak},{retained}");
}
