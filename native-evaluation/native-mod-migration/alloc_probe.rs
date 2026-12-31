//! Separate requested backing / plan construction and actual dry-run peaks.
mod workload;use native_migration::*;use workload::*;use std::{alloc::{GlobalAlloc,Layout,System},cell::Cell};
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
fn main(){println!("case,path,operation,items,states,retained_requested,peak_requested,allocs,reallocs,after_lookup_or_commit_requested,net_after_drop,lookup_allocs,lookup_reallocs");for c in CASES{let a=pack(c,false);let b=pack(c,true);let qs=queries(&a,&b,"mixed");let inv=inv_cases(&a,&b);let section=section_case(&a,&b);for(idx,label)in[(Index::Sorted,"sorted"),(Index::Direct,"direct")]{
  start();let p=MigrationPlan::new(&a,&b,idx).unwrap();let m=p.memory();let before=read();assert_eq!(before.live,m.backing());let _=lookup(&p,&qs);let after=read();assert_eq!(before.live,after.live);assert_eq!(before.allocs,after.allocs);assert_eq!(before.reallocs,after.reallocs);drop(p);let end=stop();assert_eq!(end.live,0);println!("{},{label},plan,{},{},{},{},{},{},{},{},{},{}",c.name,m.items,m.states,before.live,before.peak,before.allocs,before.reallocs,after.live,end.live,after.allocs-before.allocs,after.reallocs-before.reallocs);
  let p=MigrationPlan::new(&a,&b,idx).unwrap();let x=&inv[0];let mut current=x.initial.clone();start();let prepared=p.prepare_inventory(&current).unwrap();let before=read();assert_eq!(prepared.target(),&x.expected);assert_eq!(current,x.initial);prepared.commit(&mut current).unwrap();let after=read();assert_eq!(current,x.expected);assert_eq!(after.live,0);let end=stop();println!("{},{label},inventory,{},{},{},{},{},{},{},{},0,0",c.name,m.items,m.states,before.live,after.peak,after.allocs,after.reallocs,after.live,end.live);
  start();let out=p.migrate_section(a.fingerprint(),&section.input).unwrap();let before=read();assert_eq!(out.bytes(),section.expected);drop(out);let end=stop();assert_eq!(end.live,0);println!("{},{label},section,{},{},{},{},{},{},{},{},0,0",c.name,m.items,m.states,before.live,before.peak,before.allocs,before.reallocs,before.live,end.live);
 }}}
