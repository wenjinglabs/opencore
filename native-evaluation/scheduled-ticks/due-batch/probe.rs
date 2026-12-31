//! Synthetic exact no-callback due extraction/consumer host timing.
#![allow(dead_code)]mod heap;mod workload;
use heap::queue::Event;use workload::*;use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{s:i64,n:i64}unsafe extern "C"{fn clock_gettime(c:i32,t:*mut Timespec)->i32;}
fn cpu()->u64{let mut t=Timespec{s:0,n:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.s as u64*1_000_000_000+t.n as u64}
fn main(){println!("case,group,order,path,inserted,live,due,out_cap,buffer_bytes,calls,bulk,inspected,heap_scanned,digest,cpu_ns,wall_ns,old_vector_bytes,retained_vector_bytes,retained_key_logical");
 for c in CASES{let p=plan(c);for(g,order)in orders().into_iter().enumerate(){let label:String=order.iter().map(|&i|char::from(b'A'+i as u8)).collect();for i in order{
    let mut q=make(&p);let old=q.backing();let mut state=consumer_state();let mut out=if i==0{vec![]}else{vec![SENTINEL;c.cap]};let bytes=out.capacity()*size_of::<Event<u64>>();let start=cpu();let t=Instant::now();let z=match i{0=>run::<0>(&p,black_box(&mut q),&mut out,&mut state),1=>run::<1>(&p,black_box(&mut q),&mut out,&mut state),2=>run::<2>(&p,black_box(&mut q),&mut out,&mut state),3=>run::<3>(&p,black_box(&mut q),&mut out,&mut state),_=>unreachable!()};let wall=t.elapsed().as_nanos();let ns=cpu()-start;let b=q.backing();assert_eq!(b.vector_backing_bytes,old.vector_backing_bytes);assert_eq!(b.live,c.live-c.due);check(&p,&mut q,&state,z);
    println!("{},{g},{label},{},{},{},{},{},{bytes},{},{},{},{},{:016x},{ns},{wall},{},{},{}",c.name,PATHS[i],c.inserted,c.live,c.due,if i==0{0}else{c.cap},z.calls,z.bulk,z.inspected,z.scanned,z.digest,old.vector_backing_bytes,b.vector_backing_bytes,b.key_index_logical_bytes);
 }}}
}
