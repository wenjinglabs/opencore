//! Separate requested backing / plan construction and actual dry-run peaks.
#![allow(dead_code)]
mod base_workload;mod workload;use native_migration::*;use workload::*;use std::{alloc::{GlobalAlloc,Layout,System},cell::Cell};
#[derive(Clone,Copy,Default)]struct Count{live:usize,peak:usize,allocs:u64,reallocs:u64}
thread_local!{static ACTIVE:Cell<bool>=const{Cell::new(false)};static C:Cell<Count>=const{Cell::new(Count{live:0,peak:0,allocs:0,reallocs:0})};}
fn acc(f:impl FnOnce(&mut Count)){if ACTIVE.try_with(Cell::get).unwrap_or(false){C.with(|c|{let mut x=c.get();f(&mut x);x.peak=x.peak.max(x.live);c.set(x)})}}
struct Track;unsafe impl GlobalAlloc for Track{
 unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){acc(|x|{x.live+=l.size();x.allocs+=1})}p}
 unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){acc(|x|{x.live+=l.size();x.allocs+=1})}p}
 unsafe fn realloc(&self,p:*mut u8,l:Layout,s:usize)->*mut u8{let p=unsafe{System.realloc(p,l,s)};if !p.is_null(){acc(|x|{x.live=x.live.checked_sub(l.size()).unwrap()+s;x.reallocs+=1})}p}
 unsafe fn dealloc(&self,p:*mut u8,l:Layout){acc(|x|x.live=x.live.checked_sub(l.size()).unwrap());unsafe{System.dealloc(p,l)}}
}
#[global_allocator]static A:Track=Track;fn read()->Count{C.with(Cell::get)}fn start(){C.with(|c|c.set(Count::default()));ACTIVE.with(|a|a.set(true))}fn stop()->Count{ACTIVE.with(|a|a.set(false));read()}
fn main(){
 println!("case,index,mode,path,state_rows,success,retained_requested,peak_requested,allocs,reallocs,net_after_drop");
 for c in CASES{let a=pack(c,false);let b=pack(c,true);let cs:Vec<_>=MODES.iter().map(|&mode|samples(&a,&b,mode)).collect();
 for (idx,ix) in[(Index::Sorted,"sorted"),(Index::Direct,"direct")]{let p=MigrationPlan::new(&a,&b,idx).unwrap();
 for (&mode,xs)in MODES.iter().zip(&cs){let x=&xs[0];for (q,name)in[(0,"parse"),(1,"raw_codec")]{
    start();let z=run(&p,a.fingerprint(),q,x);let before=read();let(_,ok,_,bytes)=check(&p,x,z,0);let after=stop();
    assert_eq!(before.live,bytes);assert_eq!(after.live,0);
    assert_eq!(after.allocs,before.allocs);assert_eq!(after.reallocs,before.reallocs);
    println!("{},{ix},{mode},{name},{},{ok},{},{},{},{},{}",c.name,p.memory().states,before.live,before.peak,before.allocs,before.reallocs,after.live);
 }}
 }}
}
