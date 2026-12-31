fn words(q:&TerrainVertex)->[u32;6]{
    [q.pos[0].to_bits(),q.pos[1].to_bits(),q.pos[2].to_bits(),u32::from(q.uv[0])|u32::from(q.uv[1])<<16,u32::from(q.layer)|u32::from(q.light)<<16,q.color]
}
use std::alloc::{GlobalAlloc,Layout,System};
use std::sync::atomic::{AtomicBool,AtomicUsize,Ordering::Relaxed};
static ON:AtomicBool=AtomicBool::new(false);
static ALLOC:AtomicUsize=AtomicUsize::new(0);
static REALLOC:AtomicUsize=AtomicUsize::new(0);
static REQUESTED:AtomicUsize=AtomicUsize::new(0);
struct A;
#[global_allocator] static G:A=A;
unsafe impl GlobalAlloc for A {
  unsafe fn alloc(&self,l:Layout)->*mut u8 {
    if ON.load(Relaxed){ALLOC.fetch_add(1,Relaxed);REQUESTED.fetch_add(l.size(),Relaxed);}
    unsafe{System.alloc(l)}
  }
  unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{System.dealloc(p,l)}}
  unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{
    if ON.load(Relaxed){REALLOC.fetch_add(1,Relaxed);REQUESTED.fetch_add(n,Relaxed);}
    unsafe{System.realloc(p,l,n)}
  }
}
fn counts(f:impl FnOnce())->[usize;3]{
    ON.store(true,Relaxed);f();ON.store(false,Relaxed);
    [ALLOC.swap(0,Relaxed),REALLOC.swap(0,Relaxed),REQUESTED.swap(0,Relaxed)]
}
fn make(n:usize,bad:bool)->Vec<TerrainVertex>{
    (0..n).flat_map(|i|{
      let mut v=std::array::from_fn(|c|baseline::packed_vertex(&[0xffffffff,0x10101010,3|(28<<6)|(1<<12)|(32<<18)|0xc9000000,(i&0xffff)as u32,0,0],c));
      if bad {v[0].uv[0]|=1;}
      assert_eq!(baseline::pack_quad(&v,0xffffff).is_none(),bad);v
    }).collect()
}
fn run(which:u8,bad:bool,s:&[TerrainVertex],t:&[u32]){
    let fnc=if which==0 {baseline::layout_into}else{candidate::layout_into};
    let (pre,post,cap_before,cap_after,out_cap)=std::thread::scope(|sc|sc.spawn(||{
       let mut o=Vec::new();
       let pre=counts(||fnc(&s[..2048*4], &t[..2048],&mut o));
       let capacity=|| if which==0 {baseline::cap_bytes()}else{candidate::cap_bytes()};
       let before=capacity();
       let post=counts(|| for n in 2049..=2304 {
           fnc(std::hint::black_box(&s[..n*4]),std::hint::black_box(&t[..n]),&mut o);
           assert_eq!(o.is_empty(),bad);
           std::hint::black_box(&o);
       });
       (pre,post,before,capacity(),o.capacity()*24)
    }).join().unwrap());
    println!("variant={which},reject={bad},initial={pre:?},growth={post:?},tls_before={cap_before},tls_after={cap_after},out_capacity={out_cap}");
}

fn tail_spill(n:usize){
    // Tiny spill tail after profitability becomes certain: committing header
    // early may then double the retained output with a geometric reserve.
    let mut s=make(n,false);
    s[(n-1)*4].uv[0]|=1;
    let t=vec![0xffffff;n];
    let mut outputs=Vec::new();
    for variant in 0..2 {
         let (o,c,tls)=std::thread::scope(|sc|sc.spawn(||{
             let mut o=Vec::new();
             let f=if variant==0 {baseline::layout_into}else{candidate::layout_into};
             let c=counts(||f(&s,&t,&mut o));
             let tls=if variant==0 {baseline::cap_bytes()}else{candidate::cap_bytes()};
             (o,c,tls)
         }).join().unwrap());
         println!("tail-spill variant={variant},n={n},calls={c:?},output_len={},output_capacity={},tls={tls},retained={}",o.len(),o.capacity(),o.capacity()*24+tls);
         assert_eq!(o.len(),n+4);
         outputs.push(o);
    }
    assert_eq!(outputs[0],outputs[1]);
}
fn main(){
   // Slowly growing meshes are normal in modified scenes. A constant warm-size
   // benchmark hides this allocator behavior. Do not confuse requested-byte sum
   // (the third counter, incl full new sizes on realloc) with RSS or peak.
   for n in [8192,16384]{tail_spill(n);}
   let t=vec![0xffffff;4096];
   for bad in [true,false]{
      let s=make(4096,bad);
      for which in 0..2{run(which,bad,&s,&t);}
   }
}
