//! Uninstrumented paired explicit compaction cost + downstream queue work.
#![allow(dead_code)]
mod heap;mod workload;
use heap::{CompactReport,Backing,queue::*};
use workload::{Case,Work,CASES,PEAK,setup,compact,phase,finish};
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(kind:i32,t:*mut Timespec)->i32;}
fn cpu()->u64{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);(t.sec as u64)*1_000_000_000+t.nsec as u64}
#[derive(Debug)]struct Run{compact_cpu:u64,compact_wall:u128,phase_cpu:u64,phase_wall:u128,
    before:Backing,after:Backing,end:Backing,report:Option<CompactReport>,phase:Work,tail:Work}
fn run(c:Case,do_compact:bool)->Run{
    let mut tokens=Vec::with_capacity(PEAK);
    let mut q=setup(c,&mut tokens);let before=q.backing();
    let (report,compact_cpu,compact_wall)=if do_compact{
        let c0=cpu();let t=Instant::now();let r=compact(black_box(&mut q));let wall=t.elapsed().as_nanos();let cp=cpu()-c0;(Some(r),cp,wall)
    }else{(None,0,0)};
    let after=q.backing();
    let c0=cpu();let t=Instant::now();let work=phase(black_box(&mut q),c,&mut tokens,None);let wall=t.elapsed().as_nanos();let cp=cpu()-c0;
    let end=q.backing();let tail=finish(&mut q,None);
    Run{compact_cpu,compact_wall,phase_cpu:cp,phase_wall:wall,before,after,end,report,phase:work,tail}
}
fn exact(c:Case,do_compact:bool)->(Work,Work,Vec<Event<u32>>){
    let mut tokens=Vec::with_capacity(PEAK);let mut trace=Vec::new();let mut q=setup(c,&mut tokens);
    if do_compact{compact(&mut q);}
    let work=phase(&mut q,c,&mut tokens,Some(&mut trace));let tail=finish(&mut q,Some(&mut trace));(work,tail,trace)
}
fn main(){
    println!("case,pair,order,path,peak,initial_live,phase_ops,phase_emitted,phase_digest,phase_clock,phase_live,tail_ops,tail_emitted,tail_digest,compact_cpu_ns,compact_wall_ns,phase_cpu_ns,phase_wall_ns,before_vector_bytes,after_vector_bytes,phase_end_vector_bytes,before_slots,after_slots,phase_end_slots,compact_peak_vector_bytes");
    for c in CASES{
        let a=exact(c,false);let b=exact(c,true);assert_eq!(a,b);
        for pair in 0..12{
            let (x,y)=if pair%2==0{(run(c,false),run(c,true))}else{let b=run(c,true);(run(c,false),b)};
            assert_eq!((x.phase,x.tail),(y.phase,y.tail));assert_eq!((x.phase,x.tail),(a.0,a.1));
            for (label,r)in [("retain",x),("compact",y)]{
                println!("{},{},{},{},{},{},{},{},{:016x},{},{},{},{},{:016x},{},{},{},{},{},{},{},{},{},{},{}",
                    c.label,pair,if pair%2==0{"AB"}else{"BA"},label,PEAK,c.live,r.phase.ops,r.phase.emitted,r.phase.digest,r.phase.clock,r.phase.live,
                    r.tail.ops,r.tail.emitted,r.tail.digest,r.compact_cpu,r.compact_wall,r.phase_cpu,r.phase_wall,r.before.vector_backing_bytes,r.after.vector_backing_bytes,r.end.vector_backing_bytes,
                    r.before.high_water_slots,r.after.high_water_slots,r.end.high_water_slots,r.report.map_or(r.before.vector_backing_bytes,|r|r.peak_vector_bytes));
            }
        }eprintln!("completed {}",c.label);
    }
}
