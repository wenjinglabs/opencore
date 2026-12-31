//! Host snapshot+restore timing, logical exact trace outside timed phases.
#![allow(dead_code)]mod heap;mod workload;
use heap::*;use workload::*;use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{s:i64,n:i64}unsafe extern "C"{fn clock_gettime(c:i32,t:*mut Timespec)->i32;}
fn cpu()->u64{let mut t=Timespec{s:0,n:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.s as u64*1_000_000_000+t.n as u64}
fn main(){
 println!("case,group,order,path,wire,events,source_highwater,source_vector_bytes,wire_bytes,wire_backing,new_vector_bytes,new_index_logical_bytes,digest,trace_digest,encode_cpu_ns,encode_wall_ns,restore_cpu_ns,restore_wall_ns");
 for case in CASES{let p=plan(case);let q=make(&p);let f=expected(WireEncoding::Fixed,p.now,p.limit,p.next,&p.final_events);let c=expected(WireEncoding::Compact,p.now,p.limit,p.next,&p.final_events);let state=state_digest(&p);let mut previous=None;
  for g in 0..12{let rot=g%3;let rev=(g/3)%2!=0;let order:Vec<_>=(0..3).map(|i|if rev{(rot+3-i)%3}else{(rot+i)%3}).collect();let label:String=order.iter().map(|&p|char::from(b'A'+p as u8)).collect();
   for i in order{
    let start=cpu();let t=Instant::now();let snap=black_box(q.snapshot(MODES[i]).unwrap());let ew=t.elapsed().as_nanos();let ec=cpu()-start;
    let(wire,expected)=if i==0||(i==2&&f.len()<=c.len()){("fixed",&f)}else{("compact",&c)};assert_eq!(snap.bytes(),expected);assert_eq!(u8::from(snap.encoding()==WireEncoding::Compact),u8::from(wire=="compact"));
    let start=cpu();let t=Instant::now();let out=black_box(ScopedQueue::restore(WORLD,black_box(snap.bytes())).unwrap());let rw=t.elapsed().as_nanos();let rc=cpu()-start;let b=out.backing();let old=q.backing();
    let trace=verify(&p,&q,out,&f,&c);assert_eq!(*previous.get_or_insert(trace),trace);
    println!("{},{g},{label},{},{wire},{},{},{},{},{},{},{},{state:016x},{trace:016x},{ec},{ew},{rc},{rw}",case.name,NAMES[i],q.len(),old.high_water_slots,old.vector_backing_bytes,snap.bytes().len(),snap.backing_bytes(),b.vector_backing_bytes,b.key_index_logical_bytes);
   }
  }
 }
}
