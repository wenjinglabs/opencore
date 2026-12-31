// Single-thread, single case per process. An accounting allocator tracks requested
// bytes of Rust-owned heap objects, not RSS/PSS, stack, OS or allocator overhead.
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;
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
 let case=std::env::args().nth(1).unwrap(); let n=4096usize;
 let v:Vec<u32>=(0..n).map(|i|match case.as_str(){"uniform"=>0,"layered4"=>(i/1024) as u32,"states32"=>(i%32) as u32,"states32-high"=>65000+(i%32) as u32,"states300"=>(i%300) as u32,"states32-sparse"=>if i%32==31{65535}else{(i%32) as u32},"states32-wide"=>70000+(i%32) as u32,_=>panic!("bad fixture")}).collect();
 let base=LIVE.load(Relaxed); PEAK.store(base,Relaxed);
 let c=C::from_values(S::blocks(if case=="states32-wide" {32} else {16}),&v);
 let resident=LIVE.load(Relaxed)-base;
 let peak=PEAK.load(Relaxed)-base;
 let payload=c.heap_bytes(); let inline=size_of::<C>();let bits=c.bits();
 let mut out=[0u32;4096]; c.unpack(&mut out);assert_eq!(&v[..],&out[..]);
 let sample=|c:&C|{let now=Instant::now();for _ in 0..512{black_box(c).unpack(black_box(&mut out));black_box(&out[..]);} now.elapsed().as_nanos()/512};
 let mut sample=sample; for _ in 0..4{black_box(sample(&c));}
 let mut ns=[0u128;31]; for x in &mut ns{*x=sample(&c);} ns.sort_unstable();
 drop(c); let retained=LIVE.load(Relaxed)-base;
 println!("{case}: bits={bits} flat={} inline={inline} payload={payload} live_delta={resident} peak_delta={peak} after_drop={retained} unpack_batch_median_ns={} unpack_batch_p90_ns={}",n*4,ns[15],ns[27]);
}
