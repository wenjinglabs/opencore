// SPDX-License-Identifier: Apache-2.0
//! Host-only requested allocator layout measurement, not malloc usable/PSS.
//! Single-threaded plain executable; excludes instrumentation buffers.
#![allow(dead_code)]
extern crate self as streaming_world_delta_store;
mod owner;mod adapter;mod controller;mod world;mod flat_render;
mod materials{include!("materials.rs");}
mod mesh3;mod diagnostic;mod fixtures;mod reference;mod packed_gl;
mod original;mod presenter;mod delta;mod generator;mod durable;mod filesdir;mod store;mod digest;
mod bridge;mod readonly_bridge;mod service;
use std::{alloc::{GlobalAlloc,Layout,System},sync::atomic::{AtomicUsize,Ordering::Relaxed},hint::black_box};
static LIVE:AtomicUsize=AtomicUsize::new(0);
static PEAK:AtomicUsize=AtomicUsize::new(0);
static CALLS:AtomicUsize=AtomicUsize::new(0);
static DROPS:AtomicUsize=AtomicUsize::new(0);
static REALLOCS:AtomicUsize=AtomicUsize::new(0);
static FAIL:AtomicUsize=AtomicUsize::new(0);
static FAILS:AtomicUsize=AtomicUsize::new(0);
struct Count;
fn added(n:usize){let a=LIVE.fetch_add(n,Relaxed)+n;PEAK.fetch_max(a,Relaxed);}
fn removed(n:usize){LIVE.fetch_sub(n,Relaxed);}
unsafe impl GlobalAlloc for Count{
 unsafe fn alloc(&self,l:Layout)->*mut u8{
  // exact one-shot failure only armed after actual owner+delta construction.
  if FAIL.load(Relaxed)==l.size()&&FAIL.compare_exchange(l.size(),0,Relaxed,Relaxed).is_ok(){FAILS.fetch_add(1,Relaxed);return std::ptr::null_mut()}
  let p=unsafe{System.alloc(l)};if !p.is_null(){CALLS.fetch_add(1,Relaxed);added(l.size())}p
 }
 unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{System.dealloc(p,l)};removed(l.size());DROPS.fetch_add(1,Relaxed);}
 unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{
  let q=unsafe{System.realloc(p,l,n)};if !q.is_null(){REALLOCS.fetch_add(1,Relaxed);removed(l.size());added(n)}q
 }
 unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{
  let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){CALLS.fetch_add(1,Relaxed);added(l.size())}p
 }
}
#[global_allocator]static A:Count=Count;
#[derive(Clone,Copy,Debug)]pub(crate)struct Mark{live:usize,calls:usize,reallocs:usize,drops:usize}
pub(crate)fn mark()->Mark{Mark{live:LIVE.load(Relaxed),calls:CALLS.load(Relaxed),reallocs:REALLOCS.load(Relaxed),drops:DROPS.load(Relaxed)}}
fn start()->Mark{let z=mark();PEAK.store(z.live,Relaxed);z}
fn capture(a:Mark,b:Mark)->[usize;5]{[b.live-a.live,b.calls-a.calls,b.reallocs-a.reallocs,b.drops-a.drops,PEAK.load(Relaxed)-a.live]}
fn make_reg()->owner::Registry{let mut l=adapter::ORIGINAL.to_vec();l.push(materials::UNSUPPORTED);owner::Registry::new(&l).unwrap()}
fn main(){
 // Prepare stdout before measuring so first output allocation is not counted.
 println!("HOST requested allocator sizes (single-threaded synthetic owner probe)");
 let r=make_reg();let c=original::Center{x:-1,layer:-2,z:-1};let feet=[8.2,16.001,12.2];
 let lim=owner::BudgetLimits{bytes:36*owner::HOT_BYTES+3*owner::WIRE_BYTES,slots:39,jobs:2};
 let id=generator::identity(&r,41,[0x45;16]).unwrap();let dlim=generator::limits(512).unwrap();
 let a=start();let s=original::OriginalSession::new(&r,41,c,feet,lim).unwrap();
 black_box(&s);let b=mark();let ro=capture(a,b);drop(s);let z=mark();assert_eq!(z.live,a.live);
 let d=delta::Delta::new(id,dlim).unwrap();let a=start();
 let e=original::OriginalSession::new_editable(&r,c,feet,lim,d).unwrap();black_box(&e);let b=mark();let ed=capture(a,b);drop(e);let z=mark();assert_eq!(z.live,a.live);
 let mut d=delta::Delta::new(id,dlim).unwrap();for i in 0..512{let k=delta::Key{x:100,y:-2,z:100,cell:i};let base=generator::base(id,k);assert!(d.edit(d.revision(),k,base,(base+1)%8,&generator::base).unwrap())}
 let backing=d.backing();let a=start();let e=original::OriginalSession::new_editable(&r,c,feet,lim,d).unwrap();black_box(&e);let b=mark();let ed_nonempty=capture(a,b);drop(e);let z=mark();assert_eq!(z.live+backing,a.live);
 println!("layout session={} window={} durable={} edit_state={} optional_editor={} ro_static={} ed_static={}",size_of::<original::OriginalSession<'static>>(),size_of::<adapter::WindowSession<'static>>(),size_of::<durable::Durable<'static>>(),adapter::layout_edit_state(),adapter::layout_optional_editor(),readonly_bridge::layout_static(),bridge::layout_static());
 println!("readonly retained_req={} allocated_calls={} realloc_calls={} frees={} requested_peak={} postdrop=0",ro[0],ro[1],ro[2],ro[3],ro[4]);
 println!("editable_empty retained_req={} allocated_calls={} realloc_calls={} frees={} requested_peak={} postdrop=0",ed[0],ed[1],ed[2],ed[3],ed[4]);
 println!("editable_loaded extra_retained_req={} inherited_delta_backing={} allocated_calls={} realloc_calls={} frees={} requested_peak_extra={} postdrop=0",ed_nonempty[0],backing,ed_nonempty[1],ed_nonempty[2],ed_nonempty[3],ed_nonempty[4]);
 adapter::layout_holder_gate(&r,lim);
}
