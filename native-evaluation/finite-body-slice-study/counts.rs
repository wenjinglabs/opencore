#![allow(dead_code)]
include!("modules.rs");
mod counts{
 use std::cell::Cell;
 #[derive(Clone,Copy,Default,Debug)]pub struct Stats{pub lookups:u64,pub misses:u64,pub reads:u64}
 thread_local!{static ACTIVE:Cell<bool>=const{Cell::new(false)};static S:Cell<Stats>=const{Cell::new(Stats{lookups:0,misses:0,reads:0})};}
 fn change(f:impl FnOnce(&mut Stats)){if ACTIVE.with(Cell::get){S.with(|c|{let mut s=c.get();f(&mut s);c.set(s)})}}
 pub fn lookup(found:bool){change(|s|{s.lookups+=1;if !found{s.misses+=1}})}
 pub fn raw(){change(|s|s.reads+=1)}
 pub fn start(){S.with(|s|s.set(Stats::default()));ACTIVE.with(|x|x.set(true));}
 pub fn stop()->Stats{ACTIVE.with(|x|x.set(false));S.with(Cell::get)}
}
fn main(){
 let r=registry();let p=pack();println!("route,ops,committed_section_lookups,misses,actual_raw_cell_reads,digest");
 for route in ROUTES{let mut s=prepared(&p,&r,route);counts::start();for i in 0..10000{control(&mut s,route,i)}let a=counts::stop();println!("{route},10000,{},{},{},{:016x}",a.lookups,a.misses,a.reads,state_digest(&s));}
}
