//! Requested compile peak and retained registry accounting, separately.
mod workload;use tag_recipes::*;use workload::*;use std::{alloc::{GlobalAlloc,Layout,System},cell::Cell};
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
fn main(){
 println!("case,path,logical_count,expanded_count,registry_bytes,name_bytes,rule_bytes,tag_record_bytes,tag_member_bytes,index_or_mapping_bytes,retained_requested,peak_requested,build_allocs,build_reallocs,lookup_allocs,lookup_reallocs,net_after_drop");
 for c in CASES{let s=setup(c);let qs=queries(&s,QUERIES,"mixed");let want=expected(&qs);let x=s.with_docs(|p,e,d|compile_collision_aware(p,e,d).unwrap());let(logical,expanded)=(x.0.len(),x.0.expanded_count());drop(x);
 s.with_docs(|p,e,d|{for q in 0..3{start();let(mem,before,after)=match q{
   0=>{let z=compile_compact_alternatives(p,e,d,IndexPolicy::Indexed).unwrap();let m=z.memory();let b=read();assert_eq!(execute(&z,&qs,MatchPath::Indexed),want);for x in &qs{let a=z.match_input(x.input(),MatchPath::Indexed);let b=z.match_input_single_bound(x.input());assert_eq!(a,b)}let a=read();drop(z);(m,b,a)},
   1=>{let(z,_)=compile_collision_aware(p,e,d).unwrap();let m=z.memory();let b=read();assert_eq!(execute(&z,&qs,MatchPath::Indexed),want);for x in &qs{let a=z.match_input(x.input(),MatchPath::Indexed);let b=z.match_input_single_bound(x.input());assert_eq!(a,b)}let a=read();drop(z);(m,b,a)},
   2=>{let z=compile_expanded_alternatives(p,e,d,IndexPolicy::Indexed).unwrap();let m=z.memory();let b=read();assert_eq!(execute(&z,&qs,MatchPath::Indexed),want);let a=read();drop(z);(m,b,a)},_=>unreachable!()
 };
 let end=read();ACTIVE.with(|a|a.set(false));assert_eq!(end.live,0);assert_eq!(before.live,mem.retained_backing());assert_eq!(after.live,before.live);assert_eq!(after.allocs,before.allocs);assert_eq!(after.reallocs,before.reallocs);
 println!("{},{},{logical},{expanded},{},{},{},{},{},{},{},{},{},{},{},{},{}",c.name,["min","collision","expanded"][q],mem.registry_bytes,mem.name_bytes,mem.rule_bytes,mem.tag_record_bytes,mem.tag_member_bytes,mem.index_or_mapping_bytes,before.live,before.peak,before.allocs,before.reallocs,after.allocs-before.allocs,after.reallocs-before.reallocs,end.live);
 }});
 }
}
