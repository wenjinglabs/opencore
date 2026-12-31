//! Allocation accounting separately, including source+wire+restored owner.
#![allow(dead_code)]mod heap;mod workload;
use heap::*;use workload::*;use std::{alloc::{GlobalAlloc,Layout,System},cell::Cell};
#[derive(Clone,Copy,Default)]struct Count{live:usize,peak:usize,local_peak:usize,allocs:u64,reallocs:u64}
thread_local!{static ACTIVE:Cell<bool>=const{Cell::new(false)};static C:Cell<Count>=const{Cell::new(Count{live:0,peak:0,local_peak:0,allocs:0,reallocs:0})};}
fn acc(f:impl FnOnce(&mut Count)){if ACTIVE.try_with(Cell::get).unwrap_or(false){C.with(|c|{let mut x=c.get();f(&mut x);x.peak=x.peak.max(x.live);x.local_peak=x.local_peak.max(x.live);c.set(x)})}}
struct Track;unsafe impl GlobalAlloc for Track{
 unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){acc(|x|{x.live+=l.size();x.allocs+=1})}p}
 unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){acc(|x|{x.live+=l.size();x.allocs+=1})}p}
 unsafe fn realloc(&self,p:*mut u8,l:Layout,s:usize)->*mut u8{let p=unsafe{System.realloc(p,l,s)};if !p.is_null(){acc(|x|{x.live=x.live.checked_sub(l.size()).unwrap()+s;x.reallocs+=1})}p}
 unsafe fn dealloc(&self,p:*mut u8,l:Layout){acc(|x|x.live=x.live.checked_sub(l.size()).unwrap());unsafe{System.dealloc(p,l)}}
}
#[global_allocator]static A:Track=Track;
fn read()->Count{C.with(Cell::get)}fn reset_peak(){C.with(|c|{let mut x=c.get();x.local_peak=x.live;c.set(x)})}
fn main(){println!("case,path,wire,events,source_highwater,old_requested,setup_peak,wire_bytes,wire_backing,encode_peak,restore_peak,restored_requested,with_both_and_wire,encode_allocs,encode_reallocs,restore_allocs,restore_reallocs,net_after_drop");
 for case in CASES{let p=plan(case);let fixed=expected(WireEncoding::Fixed,p.now,p.limit,p.next,&p.final_events);let compact=expected(WireEncoding::Compact,p.now,p.limit,p.next,&p.final_events);
  for i in 0..3{C.with(|c|c.set(Count::default()));ACTIVE.with(|a|a.set(true));let q=make(&p);let old=read();reset_peak();
   let snap=q.snapshot(MODES[i]).unwrap();let enc=read();let w=snap.backing_bytes();assert_eq!(enc.live,old.live+w);assert_eq!(enc.local_peak,enc.live);assert_eq!(enc.allocs-old.allocs,1);assert_eq!(enc.reallocs,old.reallocs);reset_peak();
   let restored=ScopedQueue::restore(WORLD,snap.bytes()).unwrap();let end=read();let new=end.live-enc.live;assert_eq!(end.local_peak,end.live);assert_eq!(restored.len(),q.len());assert_eq!(restored.backing().high_water_slots,q.len());
   assert_eq!(snap.bytes(),if snap.encoding()==WireEncoding::Fixed{&fixed}else{&compact});assert!(restored.events_by_key().eq(q.events_by_key()));let n=q.len();let src_high=q.backing().high_water_slots;let wire=snap.bytes().len();let kind=if snap.encoding()==WireEncoding::Fixed{"fixed"}else{"compact"};
   drop(restored);drop(snap);drop(q);let closed=read();ACTIVE.with(|a|a.set(false));assert_eq!(closed.live,0);
   println!("{},{},{kind},{n},{src_high},{},{},{wire},{w},{},{},{new},{},{},{},{},{},{}",case.name,NAMES[i],old.live,old.peak,enc.local_peak,end.local_peak,end.live,enc.allocs-old.allocs,enc.reallocs-old.reallocs,end.allocs-enc.allocs,end.reallocs-enc.reallocs,closed.live);
  }
 }
}
