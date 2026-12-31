//! Requested backing only, including exact held output wire and selection
//! staging; independent fixture/expected wire outside tracking.
#![allow(dead_code)]
mod delta;mod workload;
use delta::{Delta,MutableGrouped,AdaptiveDelta,BoundaryReason};
use workload::{Case,CASES,Store,Counts,scenario,ops,fold};
use std::{alloc::{GlobalAlloc,Layout,System},cell::Cell};
#[derive(Clone,Copy,Debug,Default)]struct Count{live:usize,peak:usize,local_peak:usize,allocs:u64,reallocs:u64}
thread_local!{static ACTIVE:Cell<bool>=const{Cell::new(false)};static C:Cell<Count>=const{Cell::new(Count{live:0,peak:0,local_peak:0,allocs:0,reallocs:0})};}
fn account(f:impl FnOnce(&mut Count)){if ACTIVE.try_with(Cell::get).unwrap_or(false){C.with(|c|{let mut x=c.get();f(&mut x);x.peak=x.peak.max(x.live);x.local_peak=x.local_peak.max(x.live);c.set(x)})}}
struct Track;
unsafe impl GlobalAlloc for Track{
    unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){account(|x|{x.live+=l.size();x.allocs+=1;})}p}
    unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){account(|x|{x.live+=l.size();x.allocs+=1;})}p}
    unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{let y=unsafe{System.realloc(p,l,n)};if !y.is_null(){account(|x|{x.live=x.live.checked_sub(l.size()).unwrap()+n;x.reallocs+=1;})}y}
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){account(|x|x.live=x.live.checked_sub(l.size()).unwrap());unsafe{System.dealloc(p,l)}}
}
#[global_allocator]static TRACK:Track=Track;
fn read()->Count{C.with(Cell::get)}
fn run<S:Store>(c:Case,p:&str){
    let s=scenario(c);C.with(|x|x.set(Count::default()));ACTIVE.with(|x|x.set(true));
    let mut d=S::new();let mut counts=Counts::default();let mut digest=0xCBF29CE484222325;let mut peak_boundary=0;let mut switch_allocs=0;let mut switch_reallocs=0;
    for stage in &s.stages{
        let h=ops(&mut d,stage);digest=fold(digest,h);assert_eq!(read().live,d.backing());
        let wire=d.encode();assert_eq!(wire,stage.wire);let reserved=wire.capacity();let crc=u32::from_le_bytes(wire[wire.len()-4..].try_into().unwrap());digest=fold(digest,u64::from(crc));
        let before=read();let old=d.backing();assert_eq!(before.live,old+reserved);
        C.with(|c|{let mut x=c.get();x.local_peak=x.live;c.set(x)});
        let(next,r)=d.select(reserved);d=next;counts.observe(r);let after=read();
        assert_eq!(after.live,d.backing()+reserved);
        if let Some(r)=r{if r.reason==BoundaryReason::Switched{
            assert_eq!(after.local_peak,r.actual_conversion_peak.unwrap());assert_eq!(after.local_peak,old+d.backing()+reserved);
            switch_allocs+=after.allocs-before.allocs;switch_reallocs+=after.reallocs-before.reallocs;
        }else{assert_eq!(after.live,before.live);assert_eq!(after.allocs,before.allocs);}}
        peak_boundary=peak_boundary.max(after.local_peak);drop(wire);assert_eq!(read().live,d.backing());
    }
    let end=read();let final_back=d.backing();let rep=d.rep();drop(d);let closed=read();ACTIVE.with(|x|x.set(false));assert_eq!(closed.live,0);
    println!("{},{},{},{:016x},{},{},{},{},{:?},{},{},{},{},{},{}",
        c.label,p,s.stages.len(),digest,counts.switches,counts.density,counts.no_gain,counts.refused,rep,final_back,end.peak,peak_boundary,switch_allocs,switch_reallocs,closed.live);
}
fn main(){
    println!("case,path,boundaries,digest,switches,density_gates,no_gain,refusals,final_rep,final_backing,peak_requested,peak_boundary_requested,switch_allocs,switch_reallocs,net_after_drop");
    for c in CASES{run::<Delta>(c,"flat");run::<MutableGrouped>(c,"grouped");run::<AdaptiveDelta>(c,"adaptive")}
}
