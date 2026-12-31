//! Requested compile peak and retained registry accounting, separately.
mod workload;use flex_recipes::*;use workload::*;use std::{alloc::{GlobalAlloc,Layout,System},cell::Cell};
#[derive(Clone,Copy,Default)]struct Count{live:usize,peak:usize,allocs:u64,reallocs:u64}
thread_local!{static ACTIVE:Cell<bool>=const{Cell::new(false)};static C:Cell<Count>=const{Cell::new(Count{live:0,peak:0,allocs:0,reallocs:0})};}
fn acc(f:impl FnOnce(&mut Count)){if ACTIVE.try_with(Cell::get).unwrap_or(false){C.with(|c|{let mut x=c.get();f(&mut x);x.peak=x.peak.max(x.live);c.set(x)})}}
struct Track;unsafe impl GlobalAlloc for Track{
 unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){acc(|x|{x.live+=l.size();x.allocs+=1})}p}
 unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){acc(|x|{x.live+=l.size();x.allocs+=1})}p}
 unsafe fn realloc(&self,p:*mut u8,l:Layout,s:usize)->*mut u8{let p=unsafe{System.realloc(p,l,s)};if !p.is_null(){acc(|x|{x.live=x.live.checked_sub(l.size()).unwrap()+s;x.reallocs+=1})}p}
 unsafe fn dealloc(&self,p:*mut u8,l:Layout){acc(|x|x.live=x.live.checked_sub(l.size()).unwrap());unsafe{System.dealloc(p,l)}}
}
#[global_allocator]static A:Track=Track;fn read()->Count{C.with(Cell::get)}
fn start(){C.with(|c|c.set(Count::default()));ACTIVE.with(|a|a.set(true));}
fn lookup(r:&impl Lookup,q:&[Q],m:FlexMemory)->(Count,Count){let before=read();assert_eq!(before.live,m.retained_backing());let expected=expected(q);assert_eq!(execute(r,q,MatchPath::Scan),expected);assert_eq!(execute(r,q,MatchPath::Indexed),expected);let after=read();assert_eq!(before.live,after.live);assert_eq!(before.allocs,after.allocs);assert_eq!(before.reallocs,after.reallocs);(before,after)}
fn report(c:Case,path:&str,n:usize,m:FlexMemory,before:Count,after:Count){let closed=read();ACTIVE.with(|a|a.set(false));assert_eq!(closed.live,0);println!("{},{path},{},{n},{},{},{},{},{},{},{},{},{},{},{}",c.name,c.count,m.exact_registry_bytes,m.logical_names_bytes,m.logical_records_bytes,m.mapping_or_normal_index_bytes,before.live,before.peak,before.allocs,before.reallocs,after.allocs-before.allocs,after.reallocs-before.reallocs,closed.live);}
fn main(){println!("case,path,logical_flex,expanded_recipes,exact_registry_bytes,logical_names_bytes,logical_records_bytes,mapping_or_normal_index_bytes,retained_requested,compile_peak_requested,compile_allocs,compile_reallocs,lookup_allocs,lookup_reallocs,net_after_drop");for c in CASES{let s=setup(c);let q=queries(&s,512,"mixed");s.with_docs(|p,e,d|{start();let r=compile_expanded(p,e,d,IndexPolicy::Indexed).unwrap();let m=r.memory();let n=r.len();let (b,a)=lookup(&r,&q,m);drop(r);report(c,"expanded",n,m,b,a)});s.with_docs(|p,e,d|{start();let r=compile_compact(p,e,d,IndexPolicy::Indexed).unwrap();let m=r.memory();let n=r.expanded_count();let (b,a)=lookup(&r,&q,m);drop(r);report(c,"compact",n,m,b,a)});}}
