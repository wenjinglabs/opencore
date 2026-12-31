fn words(q:&TerrainVertex)->[u32;6]{
    [q.pos[0].to_bits(),q.pos[1].to_bits(),q.pos[2].to_bits(),u32::from(q.uv[0])|u32::from(q.uv[1])<<16,u32::from(q.layer)|u32::from(q.light)<<16,q.color]
}
use std::alloc::{GlobalAlloc,Layout,System};
use std::sync::atomic::{AtomicBool,AtomicUsize,AtomicIsize,Ordering::Relaxed};
static ON:AtomicBool=AtomicBool::new(false);
static ALLOC:AtomicUsize=AtomicUsize::new(0);
static REALLOC:AtomicUsize=AtomicUsize::new(0);
static REQUESTED:AtomicUsize=AtomicUsize::new(0);
static LIVE:AtomicIsize=AtomicIsize::new(0);
static PEAK:AtomicIsize=AtomicIsize::new(0);
static OVERLAP:AtomicIsize=AtomicIsize::new(0);
static FREE:AtomicUsize=AtomicUsize::new(0);
fn bump(n:isize){let live=LIVE.fetch_add(n,Relaxed)+n;PEAK.fetch_max(live,Relaxed);OVERLAP.fetch_max(live,Relaxed);}
#[derive(Debug)]
struct Count {alloc:usize,realloc:usize,free:usize,sum_requested:usize,live_end:isize,peak:isize,possible_overlap:isize}

struct A;
#[global_allocator] static G:A=A;
unsafe impl GlobalAlloc for A {
  unsafe fn alloc(&self,l:Layout)->*mut u8 {
    if ON.load(Relaxed){ALLOC.fetch_add(1,Relaxed);REQUESTED.fetch_add(l.size(),Relaxed);bump(l.size() as isize);}
    unsafe{System.alloc(l)}
  }
  unsafe fn dealloc(&self,p:*mut u8,l:Layout){if ON.load(Relaxed){FREE.fetch_add(1,Relaxed);bump(-(l.size()as isize));}unsafe{System.dealloc(p,l)}}
  unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{
    if ON.load(Relaxed){REALLOC.fetch_add(1,Relaxed);REQUESTED.fetch_add(n,Relaxed);OVERLAP.fetch_max(LIVE.load(Relaxed)+n as isize,Relaxed);bump(n as isize-l.size() as isize);}
    unsafe{System.realloc(p,l,n)}
  }
}
fn counts(start:usize,f:impl FnOnce())->Count{
    LIVE.store(start as isize,Relaxed);PEAK.store(start as isize,Relaxed);OVERLAP.store(start as isize,Relaxed);
    ON.store(true,Relaxed);f();ON.store(false,Relaxed);
    Count {alloc:ALLOC.swap(0,Relaxed),realloc:REALLOC.swap(0,Relaxed),free:FREE.swap(0,Relaxed),sum_requested:REQUESTED.swap(0,Relaxed),
      live_end:LIVE.load(Relaxed),peak:PEAK.load(Relaxed),possible_overlap:OVERLAP.load(Relaxed)}
}
fn cap(which:u8)->usize {if which==0 {baseline::cap_bytes()}else{candidate::cap_bytes()}}
fn row(case:&str,which:u8,n:usize,phase:&str,iterations:usize,initial:usize,c:&Count,o:&Vec<[u32;6]>){
   let out=o.capacity()*24;let tls=cap(which);assert_eq!(c.live_end,(out+tls)as isize,"ledger mismatch");
   println!("{case},{which},{n},{phase},{iterations},{initial},{},{},{},{},{},{},{},{},{},{}",c.alloc,c.realloc,c.free,c.sum_requested,c.peak,c.possible_overlap,o.len(),out,tls,out+tls)
}
fn make(n:usize,bad:bool)->Vec<TerrainVertex>{
    (0..n).flat_map(|i|{
      let mut v=std::array::from_fn(|c|baseline::packed_vertex(&[0xffffffff,0x10101010,3|(28<<6)|(1<<12)|(32<<18)|0xc9000000,(i&0xffff)as u32,0,0],c));
      if bad {v[0].uv[0]|=1;}
      assert_eq!(baseline::pack_quad(&v,0xffffff).is_none(),bad);v
    }).collect()
}
fn tail_spill(n:usize,precap:usize){
    let name=if precap==0 {"tail_one"}else{"tail_one_prehead"};
    let mut s=make(n,false);
    s[(n-1)*4].uv[0]|=1;
    let t=vec![0xffffff;n];
    let old={let mut o=Vec::new();std::thread::scope(|sc|sc.spawn(||baseline::layout_into(&s,&t,&mut o)).join().unwrap());o};
    assert_eq!(old.len(),n.next_multiple_of(4)+4);
    for which in 0..2{
       std::thread::scope(|sc|sc.spawn(||{
          let f=if which==0 {baseline::layout_into}else{candidate::layout_into};
          let mut o=Vec::with_capacity(precap);
          let initial=o.capacity()*24+cap(which);
          let c=counts(initial,||f(&s,&t,&mut o));assert_eq!(old,o);
          row(name,which,n,"cold",1,initial,&c,&o);
          let initial=o.capacity()*24+cap(which);
          let c=counts(initial,||for _ in 0..8{
             f(std::hint::black_box(&s),std::hint::black_box(&t),&mut o);
             assert_eq!(old,o);std::hint::black_box(&o);
          });row(name,which,n,"warm",8,initial,&c,&o);
       }).join().unwrap());
    }
}
fn growing(first:usize,last:usize,kind:&str){
   let mut v=make(last,kind=="grow_reject");
   let t=vec![0xffffff;last];
   // Make every candidate have a single final spill, not an accumulating spill tail.
   for which in 0..2{
      std::thread::scope(|sc|sc.spawn(||{
        let f=if which==0 {baseline::layout_into}else{candidate::layout_into};
        let mut o=Vec::new();
        let emit=|n:usize,o:&mut Vec<[u32;6]>,v:&mut [TerrainVertex]|{
           if kind=="grow_tail" {v[(n-1)*4].uv[0]|=1;}
           f(std::hint::black_box(&v[..n*4]),std::hint::black_box(&t[..n]),o);
           if kind=="grow_tail" {v[(n-1)*4].uv[0]&=!1;}
           assert_eq!(o.is_empty(),kind=="grow_reject");
           std::hint::black_box(o);
        };
        let initial=o.capacity()*24+cap(which);
        let c=counts(initial,||emit(first,&mut o,&mut v));row(kind,which,first,"initial",1,initial,&c,&o);
        let initial=o.capacity()*24+cap(which);
        let c=counts(initial,||for n in first+1..=last{emit(n,&mut o,&mut v)});
        row(kind,which,last,"grow",last-first,initial,&c,&o);
        let initial=o.capacity()*24+cap(which);
        let c=counts(initial,||for n in first..=last{emit(n,&mut o,&mut v)});
        row(kind,which,last,"replay",last-first+1,initial,&c,&o);
      }).join().unwrap());
   }
}
fn threshold_proof(){
    let mut total=0;
    for n in [4097usize,8192,8193,16384] {
      let t=vec![0xffffff;n+1];
      let head=n.next_multiple_of(4);
      let need=n-(4*n-head-1)/4;
      let mut v=make(n,false);
      for m in [4095.min(n),4096.min(n),4097.min(n),n-1,n,n+1] {
        for success in [need-1,need,need+1] {
          // Long spill prefix makes required proof appear at the end when it exists.
          for i in 0..n {v[i*4].uv[0] = (v[i*4].uv[0]&!1) | u16::from(i < m.min(n).saturating_sub(success));}
          let mut a=vec![[u32::MAX;6];1];
          let mut b=a.clone();
          baseline::layout_into(&v,&t[..m],&mut a);
          candidate::layout_into(&v,&t[..m],&mut b);
          assert_eq!(a,b,"n={n},m={m},success={success}");
          assert_eq!(b.is_empty(),success<need || m.min(n)<need);
          total+=1;
        }
      }
    }
    println!("strict large-mesh proof threshold: {total} exact output cases");
}
fn main(){
   threshold_proof();
   println!("case,variant,n,phase,iterations,start_live,alloc_calls,realloc_calls,free_calls,sum_requested,peak_logical_live,possible_realloc_overlap,output_len,output_capacity_bytes,tls_capacity_bytes,end_live");
   for n in [4096,4097,8192,16384]{tail_spill(n,0);tail_spill(n,n.next_multiple_of(4)-1);}
   for (first,last) in [(2048,2304),(8192,8320)]{
      for kind in ["grow_reject","grow_accept","grow_tail"]{growing(first,last,kind);}
   }
}
