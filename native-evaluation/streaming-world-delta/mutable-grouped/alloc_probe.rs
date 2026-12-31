//! Separate mutable delta requested-allocator backing; no time claims.
#![allow(dead_code)]
mod delta;mod workload;
use workload::{Store,CASES,Case,Scenario,scenario,setup,work};
use delta::{Delta,MutableGrouped};
use std::{alloc::{GlobalAlloc,Layout,System},cell::Cell};
#[derive(Clone,Copy,Debug,Default)]struct Count{live:usize,peak:usize,allocs:u64,reallocs:u64,deallocs:u64}
thread_local!{static ACTIVE:Cell<bool>=const{Cell::new(false)};static C:Cell<Count>=const{Cell::new(Count{live:0,peak:0,allocs:0,reallocs:0,deallocs:0})};}
fn account(f:impl FnOnce(&mut Count)){if ACTIVE.try_with(Cell::get).unwrap_or(false){C.with(|c|{let mut x=c.get();f(&mut x);x.peak=x.peak.max(x.live);c.set(x)})}}
struct Tracking;
unsafe impl GlobalAlloc for Tracking{
    unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){account(|x|{x.live+=l.size();x.allocs+=1;})}p}
    unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){account(|x|{x.live+=l.size();x.allocs+=1;})}p}
    unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{let y=unsafe{System.realloc(p,l,n)};if !y.is_null(){account(|x|{x.live=x.live.checked_sub(l.size()).unwrap()+n;x.reallocs+=1;})}y}
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){account(|x|{x.live=x.live.checked_sub(l.size()).unwrap();x.deallocs+=1;});unsafe{System.dealloc(p,l)}}
}
#[global_allocator]static TRACK:Tracking=Tracking;
fn read()->Count{C.with(Cell::get)}
fn run<S:Store>(c:Case,s:&Scenario,p:&str){
    // All caller-owned operation traces, independent map and fixture
    // are prepared outside. Only retained delta and its temporary edit
    // staging are allocated here. Encode/copy cases deliberately excluded.
    C.with(|x|x.set(Count::default()));ACTIVE.with(|x|x.set(true));
    let mut d:S=setup(s);let before=read();assert_eq!(before.live,d.bytes());
    C.with(|c|{let mut x=c.get();x.peak=x.live;c.set(x)});
    let w=work(&mut d,c,s);let m=d.memory();let end=read();assert_eq!(end.live,m.bytes);
    drop(d);let closed=read();ACTIVE.with(|x|x.set(false));assert_eq!(closed.live,0);
    println!("{},{},{},{:016x},{},{},{},{},{},{},{},{},{}",c.label,p,w.operations,w.digest,before.peak,before.live,end.peak,end.live,m.metadata,m.local,end.allocs-before.allocs,end.reallocs-before.reallocs,closed.live);
}
fn prepared_proof(){
    let keys=workload::records(128);
    C.with(|x|x.set(Count::default()));ACTIVE.with(|x|x.set(true));
    let mut d=MutableGrouped::new(workload::id(),workload::LIMITS).unwrap();
    let(mut commits,mut aborts,mut stage_allocs,mut commit_allocs,mut commit_reallocs)=(0usize,0usize,0u64,0u64,0u64);
    for (i,&key) in keys.iter().enumerate(){
        let b=workload::base(workload::id(),key);let v=(b+1)%8;
        if i%257==0{
            let before=read();let rev=d.revision();let plan=d.prepare_edit(rev,key,b,v,&workload::base).unwrap();
            let staged=read();assert_eq!(staged.live-before.live,plan.staged_backing());drop(plan);
            let after=read();assert_eq!(after.live,before.live);assert_eq!(d.revision(),rev);aborts+=1;
        }
        let before=read();let plan=d.prepare_edit(d.revision(),key,b,v,&workload::base).unwrap();
        let staged=read();assert_eq!(staged.live-before.live,plan.staged_backing());stage_allocs+=staged.allocs-before.allocs;
        assert!(plan.commit());let after=read();
        commit_allocs+=after.allocs-staged.allocs;commit_reallocs+=after.reallocs-staged.reallocs;
        assert_eq!(after.allocs,staged.allocs);assert_eq!(after.reallocs,staged.reallocs);assert_eq!(after.live,d.backing());commits+=1;
    }
    let final_count=read();let live=d.len();let backing=d.backing();drop(d);let closed=read();ACTIVE.with(|x|x.set(false));assert_eq!(closed.live,0);
    println!("commits,aborts,stage_allocs,commit_allocs,commit_reallocs,final_entries,final_backing,peak_requested,net_after_drop");
    println!("{},{},{},{},{},{},{},{},{}",commits,aborts,stage_allocs,commit_allocs,commit_reallocs,live,backing,final_count.peak,closed.live);
}
fn main(){
    if std::env::args().nth(1).as_deref()==Some("--prepared"){prepared_proof();return}
    println!("case,path,operations,work_digest,setup_peak_requested,initial_requested,work_peak_requested,final_requested,final_metadata,final_local,work_allocs,work_reallocs,net_after_drop");
    for c in CASES.into_iter().filter(|c|c.mode<5){let s=scenario(c);run::<Delta>(c,&s,"flat");run::<MutableGrouped>(c,&s,"grouped")}
}
