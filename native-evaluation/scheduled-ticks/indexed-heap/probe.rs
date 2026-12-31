//! Uninstrumented paired host timing with thread CPU nanoseconds.
#![allow(dead_code)]
mod heap;mod workload;
use heap::{Indexed,queue::*};
use workload::{CASES,Case,Work,run};
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(kind:i32,t:*mut Timespec)->i32;}
fn cpu()->u64{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);(t.sec as u64)*1_000_000_000+t.nsec as u64}
struct Measure{wall:u128,cpu:u64,metrics:Metrics}
fn exact<Q:TickQueue<u32>>(mut q:Q,c:Case)->(Work,Vec<Event<u32>>,Metrics){
    let mut tokens=Vec::with_capacity(c.n as usize);let mut events=Vec::new();
    let d=run(&mut q,c,&mut tokens,Some(&mut events),|_,_|{});(d,events,q.metrics())
}
fn measure<Q:TickQueue<u32>>(make:impl Fn()->Q,c:Case,expected:Work)->Measure{
    // Reuse equal caller-owned token backing on all paths; queue itself
    // fresh each repetition. Drop occurs within timed batch.
    let mut tokens=Vec::with_capacity(c.n as usize);
    let c0=cpu();let t=Instant::now();let mut m=Metrics::default();
    for _ in 0..c.reps{
        let mut q=make();let d=run(black_box(&mut q),black_box(c),&mut tokens,None,|_,_|{});
        assert_eq!(d,expected);m=q.metrics();drop(q);
    }
    Measure{wall:t.elapsed().as_nanos(),cpu:cpu()-c0,metrics:m}
}
fn main(){
    let names=["sorted","wheel","indexed"];
    println!("case,group,order,path,n,limit,horizon,reps,operations,scheduled,cancel_attempts,pop_attempts,advances,duplicates,emitted,trace_digest,wall_ns,cpu_ns,peak_live,peak_overflow,peak_bucket,promotions");
    for c in CASES{
        let a=exact(Sorted::new(0,c.limit).unwrap(),c);
        let b=exact(Wheel::new(0,c.limit).unwrap(),c);
        let h=exact(Indexed::new(0,c.limit).unwrap(),c);
        assert_eq!(a.0,b.0);assert_eq!(a.0,h.0);assert_eq!(a.1,b.1);assert_eq!(a.1,h.1);assert_eq!(a.2.peak_live,h.2.peak_live);
        let expected=a.0;
        // 12 groups: balanced rotations and reverse rotations repeated.
        for group in 0..12{
            let r=group%3;let rev=(group/3)%2!=0;
            let order:Vec<_>=(0..3).map(|i|if rev{(r+3-i)%3}else{(r+i)%3}).collect();
            let label:String=order.iter().map(|p|char::from(b'A'+*p as u8)).collect();
            for p in order{
                let x=match p{
                    0=>measure(||Sorted::new(0,c.limit).unwrap(),c,expected),
                    1=>measure(||Wheel::new(0,c.limit).unwrap(),c,expected),
                    2=>measure(||Indexed::new(0,c.limit).unwrap(),c,expected),
                    _=>unreachable!(),
                };
                assert_eq!(x.metrics.peak_live,a.2.peak_live);
                println!("{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:016x},{},{},{},{},{},{}",c.name,group,label,names[p],c.n,c.limit,c.horizon,c.reps,
                    expected.operations(),expected.schedules,expected.cancels,expected.pops,expected.advances,expected.duplicates,expected.emitted,expected.hash,
                    x.wall,x.cpu,x.metrics.peak_live,x.metrics.peak_overflow,x.metrics.peak_bucket,x.metrics.promotions);
            }
        }eprintln!("completed {}",c.name);
    }
}
