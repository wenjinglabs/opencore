#![allow(dead_code)]
include!("modules.rs");
include!("authority_routes.rs");
use std::{alloc::{GlobalAlloc,Layout,System},cell::Cell,hint::black_box};
#[derive(Clone,Copy,Debug,Default)]struct Count{allocs:u64,reallocs:u64,frees:u64,requested:u64,net:i64,peak:i64}
thread_local!{static ACTIVE:Cell<bool>=const{Cell::new(false)};static C:Cell<Count>=const{Cell::new(Count{allocs:0,reallocs:0,frees:0,requested:0,net:0,peak:0})};}
fn count(f:impl FnOnce(&mut Count)){if ACTIVE.try_with(Cell::get).unwrap_or(false){C.with(|c|{let mut v=c.get();f(&mut v);v.peak=v.peak.max(v.net);c.set(v)})}}
struct Track;
unsafe impl GlobalAlloc for Track{
 unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){count(|c|{c.allocs+=1;c.requested+=l.size()as u64;c.net+=l.size()as i64})}p}
 unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){count(|c|{c.allocs+=1;c.requested+=l.size()as u64;c.net+=l.size()as i64})}p}
 unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{let p=unsafe{System.realloc(p,l,n)};if !p.is_null(){count(|c|{c.reallocs+=1;c.requested+=n as u64;c.net+=n as i64-l.size()as i64})}p}
 unsafe fn dealloc(&self,p:*mut u8,l:Layout){count(|c|{c.frees+=1;c.net-=l.size()as i64});unsafe{System.dealloc(p,l)}}
}
#[global_allocator]static G:Track=Track;
fn start(){C.with(|c|c.set(Count::default()));ACTIVE.with(|a|a.set(true));}
fn stop()->Count{ACTIVE.with(|a|a.set(false));C.with(Cell::get)}
fn main(){
 let r=registry();let p=pack();println!("route,ops,allocs,reallocs,frees,cumulative_requested,net_requested,peak_requested,digest");
 for route in AUTH_ROUTES{let mut s=prepared(&p,&r,route);let h=s.horizon();let bad=authority_stale(h);let mut d=0u64;start();for i in 0..10000{authority_control(black_box(&mut s),route,i,h,bad,&mut d)}let a=stop();println!("{route},10000,{},{},{},{},{},{},{:016x}",a.allocs,a.reallocs,a.frees,a.requested,a.net,a.peak,mix(state_digest(&s),d));}
}
