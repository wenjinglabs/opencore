//! Authored host allocation/requested bytes probe; no real devices, no IO.
#[allow(dead_code)]#[path="owner.rs"]mod owner;
use owner::*;
use std::{alloc::{GlobalAlloc,Layout,System},sync::atomic::{AtomicUsize,Ordering::Relaxed}};
struct Track;
static LIVE:AtomicUsize=AtomicUsize::new(0);
static PEAK:AtomicUsize=AtomicUsize::new(0);
fn add(n:usize){let v=LIVE.fetch_add(n,Relaxed)+n;PEAK.fetch_max(v,Relaxed);}
unsafe impl GlobalAlloc for Track{
    unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){add(l.size())}p}
    unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){add(l.size())}p}
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){LIVE.fetch_sub(l.size(),Relaxed);unsafe{System.dealloc(p,l)}}
    unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{
        let q=unsafe{System.realloc(p,l,n)};
        if !q.is_null(){if n>=l.size(){add(n-l.size())}else{LIVE.fetch_sub(l.size()-n,Relaxed);}}
        q
    }
}
#[global_allocator]static ALLOC:Track=Track;
fn source(k:Key,c:&mut[u16;HOT_CELLS]){
    let s=(k.x^k.y^k.z).rem_euclid(300)as usize;
    for(i,v)in c.iter_mut().enumerate(){*v=256+((i+s)%300)as u16;}
}
fn raw(k:Key)->[u16;HOT_CELLS]{let mut c=[0;HOT_CELLS];source(k,&mut c);c}
fn main(){
    let names:Vec<_>=(0..300).map(|i|format!("native_demo:state_{i:03}")).collect();
    let refs:Vec<_>=names.iter().map(String::as_str).collect();let reg=Registry::new(&refs).unwrap();drop(refs);drop(names);
    let shape=Shape::new(3,8).unwrap();let n=shape.count();
    let a=Frame::new(shape,-20,-20,-64).unwrap();let b=Frame::new(shape,20,20,55).unwrap();let c=Frame::new(shape,-40,-40,0).unwrap();
    let lim=BudgetLimits{bytes:2*n*HOT_BYTES+2*WIRE_BYTES,slots:2*n+2,jobs:2};
    let baseline=LIVE.load(Relaxed);PEAK.store(baseline,Relaxed);
    let mut o=BudgetedOwner::new_original(&reg,a,lim,source).unwrap();
    let boot_peak=PEAK.load(Relaxed)-baseline;let boot_live=LIVE.load(Relaxed)-baseline;
    let t=o.begin(b).unwrap();let k=o.incoming(t).unwrap()[0];
    let mut stale=o.reserve_job(t,k).unwrap();stale.encode(&reg,&raw(k)).unwrap();
    assert_eq!(stale.actual_bytes(),WIRE_BYTES);o.cancel(t).unwrap();
    let stale_live=LIVE.load(Relaxed)-baseline;let stale_budget=o.budget().current_bytes;
    let q=o.begin(c).unwrap();let k=o.incoming(q).unwrap()[0];let mut fresh=o.reserve_job(q,k).unwrap();fresh.encode(&reg,&raw(k)).unwrap();
    assert_eq!(o.stage(&fresh),Err(BudgetError::Budget));drop(stale);o.stage(&fresh).unwrap();drop(fresh);
    for i in 1..n{
        let k=o.incoming(q).unwrap()[i];let mut j=o.reserve_job(q,k).unwrap();j.encode(&reg,&raw(k)).unwrap();
        assert_eq!(j.actual_bytes(),WIRE_BYTES);o.stage(&j).unwrap();
    }
    let transition_peak=PEAK.load(Relaxed)-baseline;
    let budget_peak=o.budget().peak_bytes;let metadata_peak=o.owner_memory().peak_metadata_bytes;
    o.commit(q).unwrap();assert_eq!(o.frame(),c);
    for k in c.keys(){assert_eq!(o.view(k).unwrap().cells,&raw(k));}
    let post=LIVE.load(Relaxed)-baseline;let observer=o.observer();drop(o);
    let released=observer.stats();assert_eq!((released.current_bytes,released.current_slots,released.current_jobs),(0,0,0));
    drop(observer);let after=LIVE.load(Relaxed);assert_eq!(after,baseline);
    println!("{{\"scope\":\"synthetic_requested_heap_not_rss\",\"slots\":{},\"wire_bytes\":{},\"boot_peak_requested\":{},\"boot_live_requested\":{},\"canceled_live_requested\":{},\"canceled_live_reserved\":{},\"transition_peak_requested\":{},\"payload_reserved_peak\":{},\"owner_metadata_peak\":{},\"post_commit_live_requested\":{},\"after_drop_delta_requested\":{}}}",
        n,WIRE_BYTES,boot_peak,boot_live,stale_live,stale_budget,transition_peak,budget_peak,metadata_peak,post,after-baseline);
}
