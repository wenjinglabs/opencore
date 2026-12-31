// Fixed live worker cohort. Inputs allocated before t0 and held until after t1; barrier controls. An accounting allocator tracks requested
// bytes of Rust-owned heap objects, not RSS/PSS, stack, OS or allocator overhead.
use std::alloc::{GlobalAlloc, Layout, System};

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
 use std::sync::{Arc, Barrier};
 let count:usize=std::env::args().nth(1).unwrap().parse().unwrap();
 let case=std::env::args().nth(2).unwrap();let setup=Arc::new(Barrier::new(count+1)); let go=Arc::new(Barrier::new(count+1));
 let end=Arc::new(Barrier::new(count+1));let leave=Arc::new(Barrier::new(count+1));
 std::thread::scope(|scope|{
   for _ in 0..count{
     let (setup,go,end,leave)=(setup.clone(),go.clone(),end.clone(),leave.clone());let case=case.as_str();
     scope.spawn(move||{
       let values:Vec<_>=(0..4096u32).map(|i|match case{"high"=>65000+i%32,"high512"=>64000+i%512,"boundary"=>65520+i%32,"page"=>64248+i%32,"broad"=>((i%32)*2113)%65536,"hash"=>i.wrapping_mul(1000003),"unique"=>i,"shift"=>65000+i%32,"sparse"=>(i%32)*2114 + u32::from(i%32==31),"wide"=>70000+i%32,_=>i%32}).collect();
       let shifted=if case=="shift"{vec![(0..4096u32).map(|i| i%32).collect::<Vec<_>>(),(0..4096u32).map(|i|(i%32)*2101).collect(),(0..4096u32).map(|i|u32::MAX-(i%512)).collect(),(0..4096u32).map(|i| 64000+(i%128)).collect()]}else{vec![]};
       setup.wait();go.wait();
       if case!="control"{
           let c=C::from_values(S::blocks(32),&values);
           assert_eq!(c.get(16),values[16]);drop(c);
           for v in &shifted{let c=C::from_values(S::blocks(32),v);assert_eq!(c.get(20),v[20]);drop(c);}
       }
       end.wait();leave.wait();std::hint::black_box((values,shifted));
     });
   }
   setup.wait();let before=LIVE.load(Relaxed);go.wait();end.wait();let after=LIVE.load(Relaxed);
   let delta=after as isize-before as isize;leave.wait();
   println!("workers={count} case={case} live_delta_after_section_drop={delta} perf_counter=allocator_requested_bytes");
 });
}
