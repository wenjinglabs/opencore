// Isolated allocation counts; existing output allocations are not counted as new.
#[cfg(bounded)]
mod a {
 use std::alloc::{GlobalAlloc,System,Layout};
 use std::sync::atomic::{AtomicBool,AtomicUsize,Ordering::Relaxed};
 static TRACK:AtomicBool=AtomicBool::new(false);static CALLS:AtomicUsize=AtomicUsize::new(0);
 pub struct Ledger;
 unsafe impl GlobalAlloc for Ledger{
    unsafe fn alloc(&self,l:Layout)->*mut u8{if TRACK.load(Relaxed){CALLS.fetch_add(1,Relaxed);}unsafe{System.alloc(l)}}
    unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{if TRACK.load(Relaxed){CALLS.fetch_add(1,Relaxed);}unsafe{System.realloc(p,l,n)}}
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{System.dealloc(p,l)}}
 }
 pub fn measured(f:impl FnOnce())->usize{CALLS.store(0,Relaxed);TRACK.store(true,Relaxed);f();TRACK.store(false,Relaxed);CALLS.load(Relaxed)}
}
#[cfg(bounded)] #[global_allocator] static ALLOC:a::Ledger=a::Ledger;
#[cfg(bounded)]
fn allocation(){
 let mut checks=0; let mut worst=0; let mut rejected_calls=0;
 for n in [255usize,4095,4096,4097,8193] {
  for kind in 0..4 {
    let mut v=Vec::new();let mut t=Vec::new();let m=match kind{1=>n.min(4096),2=>n/4,_=>n};
    for i in 0..n { let(q,tint)=quad(i,kind!=3&&i>0,53);v.extend(q);if i<m{t.push(tint);}}
    for cap in [0,n.next_multiple_of(4)-1,n.next_multiple_of(4),4*n] {
      let (c,r,k)=std::thread::scope(|sc|sc.spawn(||{
        let mut dst=Vec::with_capacity(cap);let expected=separate_oracle(&v,&t);
        let initial=dst.capacity();
        let mut warm_allocs=0;
        for i in 0..8 {
          dst.resize(dst.capacity().min(7),[0xfefe;6]);
          let calls=a::measured(||candidate::layout_into(&v,&t,&mut dst));
          assert_eq!(expected,dst,"n={n} kind={kind} cap={cap}");
          let retained=candidate::scratch();
          assert!(retained<=4096,"n={n} kind={kind} cap={cap} scratch={retained}");
          if expected.is_empty(){
             assert_eq!(dst.capacity(),initial);
             if i>0 {assert_eq!(calls,0,"warm rejection allocated: n={n} kind={kind} cap={cap}");}
             if cap>=n.next_multiple_of(4) {assert_eq!(calls,0,"direct/large failed path allocated even cold");}
          }
          if i>0&&expected.is_empty(){warm_allocs+=calls;}
        }
        (candidate::scratch(),warm_allocs,usize::from(expected.is_empty()))
      }).join().unwrap());
      checks+=8; worst=worst.max(c); rejected_calls+=r;
      assert!(k<=1);
    }
  }
 }
 println!("allocation lifecycle calls={checks}; peak retained scratch records={worst}; extra allocations across warmed rejects={rejected_calls}");
}
