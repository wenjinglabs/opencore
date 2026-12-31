//! Uninstrumented explicit boundary lifecycle timing, no actual disk.
#![allow(dead_code)]
mod delta;mod workload;
use delta::{Delta,MutableGrouped,AdaptiveDelta,Representation};
use workload::{CASES,Case,Store,Scenario,Counts,scenario,ops,fold,check_end};
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(kind:i32,t:*mut Timespec)->i32;}
fn cpu()->u64{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);(t.sec as u64)*1_000_000_000+t.nsec as u64}
#[derive(Debug,PartialEq,Eq)]struct Exact{digest:u64,edits:usize,reads:usize,boundaries:usize,final_entries:usize,final_revision:u64}
struct Run{edit_cpu:u64,edit_wall:u128,encode_cpu:u64,encode_wall:u128,select_cpu:u64,select_wall:u128,
    exact:Exact,counts:Counts,final_backing:usize,final_rep:Representation,peak_boundary:usize,wire_bytes:usize}
fn run<S:Store>(c:Case,s:&Scenario,trace:bool)->Run{
    let mut d=S::new();let(mut ec,mut ew,mut wc,mut ww,mut sc,mut sw)=(0,0,0,0,0,0);
    let mut digest=0xCBF29CE484222325;let mut counts=Counts::default();let mut peak_boundary=0;let mut wire_bytes=0;
    for (index,stage)in s.stages.iter().enumerate(){
        let c0=cpu();let t=Instant::now();let h=ops(black_box(&mut d),stage);ew+=t.elapsed().as_nanos();ec+=cpu()-c0;digest=fold(digest,h);
        let c0=cpu();let t=Instant::now();let wire=black_box(d.encode());ww+=t.elapsed().as_nanos();wc+=cpu()-c0;
        assert_eq!(wire,stage.wire);assert_eq!(d.rev(),stage.rev);assert_eq!(d.len(),stage.entries);
        let reserved=wire.capacity();wire_bytes+=wire.len();
        let crc=u32::from_le_bytes(wire[wire.len()-4..].try_into().unwrap());digest=fold(digest,u64::from(crc));
        let before=d.rep();let old=d.backing();
        let (next,r)=if S::is_adaptive(){
            let c0=cpu();let t=Instant::now();let x=black_box(d).select(reserved);sw+=t.elapsed().as_nanos();sc+=cpu()-c0;x
        }else{d.select(reserved)};
        d=next;counts.observe(r);
        let current=d.backing();let actual=r.and_then(|x|x.actual_conversion_peak).unwrap_or(old+reserved);
        peak_boundary=peak_boundary.max(actual);
        assert_eq!(d.rev(),stage.rev);assert_eq!(d.len(),stage.entries);assert_eq!(wire,stage.wire);
        if trace{
            // Machine-readable exact boundary decisions outside timing.
            eprintln!("TRACE,{},{},{},{:?},{:?},{},{},{},{},{},{},{:?},{},{},{}",c.label,index,stage.label,before,d.rep(),stage.entries,stage.sections,old,current,reserved,actual,r.map(|r|r.reason),r.and_then(|r|r.target_estimate).unwrap_or(0),r.and_then(|r|r.required_peak_estimate).unwrap_or(0),stage.rev);
            drop(wire);assert_eq!(d.encode(),stage.wire); // exact post-selection wire before next stage
        }
    }
    if S::is_adaptive(){assert_eq!(counts.switches,c.expected_switches);assert_eq!(counts.refused,0)}
    check_end(&d,s);
    Run{edit_cpu:ec,edit_wall:ew,encode_cpu:wc,encode_wall:ww,select_cpu:sc,select_wall:sw,
        exact:Exact{digest,edits:s.edits,reads:s.reads,boundaries:s.stages.len(),final_entries:d.len(),final_revision:d.rev()},
        counts,final_backing:d.backing(),final_rep:d.rep(),peak_boundary,wire_bytes}
}
fn go(c:Case,s:&Scenario,p:usize,trace:bool)->Run{match p{0=>run::<Delta>(c,s,trace),1=>run::<MutableGrouped>(c,s,trace),2=>run::<AdaptiveDelta>(c,s,trace),_=>unreachable!()}}
fn main(){
    let trace=std::env::args().nth(1).as_deref()==Some("--trace");let names=["flat","grouped","adaptive"];
    if !trace{println!("case,group,order,path,edits,reads,boundaries,final_entries,final_revision,digest,wire_bytes,edit_cpu_ns,edit_wall_ns,encode_cpu_ns,encode_wall_ns,select_cpu_ns,select_wall_ns,switches,density_gates,no_gain,refusals,final_rep,final_backing,peak_boundary_logical");}
    for c in CASES{
        let s=scenario(c);let expected=go(c,&s,0,false).exact;
        assert_eq!(go(c,&s,1,false).exact,expected);assert_eq!(go(c,&s,2,trace).exact,expected);
        if trace{continue}
        for group in 0..12{
            let r=group%3;let rev=(group/3)%2!=0;let order:Vec<_>=(0..3).map(|i|if rev{(r+3-i)%3}else{(r+i)%3}).collect();
            let label:String=order.iter().map(|p|char::from(b'A'+*p as u8)).collect();
            for p in order{
                let x=go(c,&s,p,false);assert_eq!(x.exact,expected);
                println!("{},{},{},{},{},{},{},{},{},{:016x},{},{},{},{},{},{},{},{},{},{},{},{:?},{},{}",
                    c.label,group,label,names[p],x.exact.edits,x.exact.reads,x.exact.boundaries,x.exact.final_entries,x.exact.final_revision,x.exact.digest,x.wire_bytes,
                    x.edit_cpu,x.edit_wall,x.encode_cpu,x.encode_wall,x.select_cpu,x.select_wall,x.counts.switches,x.counts.density,x.counts.no_gain,x.counts.refused,x.final_rep,x.final_backing,x.peak_boundary);
            }
        }eprintln!("completed {}",c.label);
    }
}
