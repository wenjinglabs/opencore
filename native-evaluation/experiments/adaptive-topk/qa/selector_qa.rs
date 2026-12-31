// Standalone independent oracle/allocator test for exact committed components and proposed selector(s).
// env BASE,V1,VARIANT,ADAPTER provide absolute include paths at rustc compile time.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize,Ordering::SeqCst};
static LIVE:AtomicUsize=AtomicUsize::new(0);
static PEAK:AtomicUsize=AtomicUsize::new(0);
static CNT:AtomicUsize=AtomicUsize::new(0);
struct Track;
fn inc(n:usize){let v=LIVE.fetch_add(n,SeqCst)+n;PEAK.fetch_max(v,SeqCst);CNT.fetch_add(1,SeqCst);}
unsafe impl GlobalAlloc for Track{
 unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){inc(l.size());}p}
 unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{System.dealloc(p,l)};LIVE.fetch_sub(l.size(),SeqCst);}
 unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{let q=unsafe{System.realloc(p,l,n)};if !q.is_null(){if n>=l.size(){inc(n-l.size())}else{LIVE.fetch_sub(l.size()-n,SeqCst);}}q}
}
#[global_allocator]static TRACK:Track=Track;
mod a{include!(env!("BASE"));}
mod b{include!(env!("V1"));}
mod old_fixture {include!("committed_phone_fixtures.inc");}
mod cand{include!(env!("VARIANT"));}
include!(env!("ADAPTER"));
type Key=(i64,i32,i32,u32);
static CASES:AtomicUsize=AtomicUsize::new(0);
static OBS:AtomicUsize=AtomicUsize::new(0);
fn key(v:i64)->Key{(v,0,0,0)}
fn verify(input:&[Key],k:usize,recycled:Option<Vec<Key>>)->Vec<Key>{
 let mut expected=input.to_vec();expected.sort();expected.truncate(k);
 let mut upstream=input.to_vec();a::nearest_first(&mut upstream,k);
 assert_eq!(upstream,expected,"upstream k={k} n={}",input.len());
 let mut v1=vec![];let mut cutoff=None;
 for &x in input{b::push_nearest(&mut v1,k,&mut cutoff,x)} b::nearest_first(&mut v1,k);
 assert_eq!(v1,expected,"V1 k={k} n={}",input.len());
 let scratch=recycled.unwrap_or_default();let initial=scratch.capacity();
 let start=LIVE.load(SeqCst);PEAK.store(start,SeqCst);
 let elem=std::mem::size_of::<Key>();
 let mut callback=|got:&[Key],cap:usize|{
 let peak=PEAK.load(SeqCst).saturating_sub(start);
 let bound=capacity_bound(k,input.len(),initial);
 assert!(cap<=elem*bound,"cap {cap}B > {}B n={} k={k} input_head={:?}",elem*bound,input.len(),&input[..input.len().min(16)]);
 // Peak live newly requested library heap bytes (not RSS/allocator metadata).
 assert!(peak<=elem*bound.saturating_sub(initial),"extra heap {peak}B > allowance {} n={} k={k} initial={initial}",elem*bound.saturating_sub(initial),input.len());
 assert_eq!(got,expected,"adaptive n={} k={k}",input.len());
 if k==64 && input.len()==8192 {OBS.fetch_max(peak,SeqCst);}
 };
 let got=collect_into(scratch,input,k,&mut callback);
 CASES.fetch_add(1,SeqCst);got
}
fn run_all(input:&[Key]){let n=input.len();let mut k=vec![0,1,2,3,7,15,16,17,31,32,33,63,64,65,n.saturating_sub(1),n,n.saturating_add(1),usize::MAX/2,usize::MAX/2+1,usize::MAX];k.sort_unstable();k.dedup();for k in k{verify(input,k,None);}}
fn step(s:&mut u64)->u64{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s}
fn main(){
 // Complete inputs length 0..8 with 3 distinct keys: ties, reversals and repeated cutoffs.
 for n in 0..=8{for idx in 0..3usize.pow(n as u32){let mut c=idx;let data:Vec<_>=(0..n).map(|_|{let t=c%3;c/=3;key(t as i64)}).collect();for k in 0..=n+1{verify(&data,k,None);}}}
 let mut s:u64=0x1CF64E7D92;
 // Long prefixes break on either side of first fill/wrap; duplicate boundaries; later strictly better tails.
 for k in [1usize,2,7,16,31,32,33,63,64,65,127,254] {
  for pref in [0,1,k-1,k,k+1,2*k-1,2*k,2*k+1,9*k+5]{
   for ceil in [false,true] {for equal in [false,true]{
    let mut v:Vec<_>=(0..pref).map(|i|key(900-(if equal{i/3}else{i})as i64)).collect();
    v.push(key(if ceil{999_999}else{v.last().unwrap_or(&key(0)).0+1}));
    for j in 0..3*k+7{let mut f=step(&mut s) as i64%1000; if j%4==0{f=0;}v.push(key(f));}
    for j in 0..3*k{v.push(key(-900-j as i64))}verify(&v,k,None);
   }}
  }
 }
 for &n in &[1usize,15,16,31,32,33,63,64,65,127,128,129,513,4096,8192]{
  for mode in 0..12{
   let mut data=Vec::with_capacity(n);
   for i in 0..n{
    let a=step(&mut s);
    let v=match mode{0=>key(i as i64),1=>key(-(i as i64)),2=>key(0),3=>key((a%4)as i64),
     4=>key(if i%2==0{i as i64}else{-(i as i64)}),
     5=>key(if (i/64)%2==0{500-i as i64%64}else{-500+i as i64%64}),
     6=>(0,(a%16) as i32,(a%8)as i32,1<<((a%3)as u32)),
     7=>(a as i64,(a>>9)as i32,(a>>8)as i32,a as u32),
     8=>if i%2==0{(i64::MIN,i32::MIN,i32::MAX,u32::MAX)}else{(i64::MAX,i32::MAX,i32::MIN,0)},
     9=>key(if i<65{i as i64}else{65-i as i64}),
     10=>key(if i+1<n{n as i64-i as i64}else{i64::MAX}),
     _=>key(if i%65==0{i64::MAX}else{-(i as i64)})};data.push(v);
   } run_all(&data);
  }
 }
 for desc in [false,true] { let data=old_fixture::fixture(desc);verify(&data,64,None); }
 // Carry an already-large allocation, vary room across calls and populate with distinct keys.
 let mut scratch=Vec::<Key>::with_capacity(1024);for i in 0..16{let v:Vec<_>=(0..300).map(|_|key((step(&mut s)%4711)as i64)).collect();
 scratch=verify(&v,[usize::MAX,0,64,2][i%4],Some(scratch));}
 for _ in 0..350{let n=(step(&mut s)%765)as usize;let k=(step(&mut s)%(n+50)as u64)as usize;let v:Vec<_>=(0..n).map(|_|{let t=step(&mut s);((t%70)as i64,(t%3)as i32,0,(t%17)as u32)}).collect();verify(&v,k,None);}
 println!("PASS {} exact oracle cases; max observed additional live allocation fresh scratch n8192/k64={} B; returned element={} B",CASES.load(SeqCst),OBS.load(SeqCst),std::mem::size_of::<Key>());
}
