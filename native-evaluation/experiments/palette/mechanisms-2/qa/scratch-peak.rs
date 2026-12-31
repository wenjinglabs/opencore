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
 let case=std::env::args().nth(1).unwrap();
 let v:Vec<_>=(0..4096u32).map(|i|match case.as_str(){
   "high32"=>65000+i%32,"broad32"=>(i%32)*2113,"collision64"=>(i%64)*1024,
   "broad512"=>((i%512)*40503+0xabcd)&65535,"broad513"=>((i%513)*40503+0xabcd)&65535,
   "dense1024"=>60000+i%1024,"unique4096"=>(i*40503+0xabcd)&65535,
   "wide4096"=>0xffff_ffff-i*65537,"lateoutlier"=>if i==4095{u32::MAX}else{((i%512)*40503)&65535},_=>panic!() }).collect();
 let start=LIVE.load(Relaxed);PEAK.store(start,Relaxed);
 let c=C::from_values(S::blocks(32),&v);let peak=PEAK.load(Relaxed)-start; let v_live=LIVE.load(Relaxed)-start;
 let resident=LIVE.load(Relaxed);PEAK.store(resident,Relaxed);let p=c.pack();let packpeak=PEAK.load(Relaxed)-resident;
 black_box(&p);drop(p);drop(c);let after=LIVE.load(Relaxed)-start;
 println!("{case},{peak},{v_live},{packpeak},{after}");
}
