//! Synthetic fixed-step layout comparison only. Per-20-tick updates timed;
//! reset and exact result validation outside wall/CPU windows.
#![allow(dead_code)]
#[path="layout.rs"]mod layout;
use layout::*;
use std::{hint::black_box,time::Instant};
fn ticks()->u64{
    let s=std::fs::read_to_string("/proc/thread-self/stat").unwrap();
    let f:Vec<_>=s.rsplit_once(')').unwrap().1.split_whitespace().collect();
    f[11].parse::<u64>().unwrap()+f[12].parse::<u64>().unwrap()
}
#[derive(Default)]struct Sample{ns:u128,cpu:u64,bytes:usize,header:usize}
fn a(base:&AoS,work:&mut AoS,expected:&[Entity],reps:usize)->Sample{
    let mut s=Sample{bytes:work.capacity_bytes(),header:size_of::<AoS>(),..Sample::default()};
    for _ in 0..reps{
        work.reset(base).unwrap();
        let c=ticks();let t=Instant::now();
        for _ in 0..TICKS{black_box(&mut *work).step();}
        s.ns+=t.elapsed().as_nanos();s.cpu+=ticks()-c;
        assert_eq!(work.entities(),expected);
    }
    s
}
fn b(base:&SoA,work:&mut SoA,expected:&[Entity],reps:usize,split:bool)->Sample{
    let mut s=Sample{bytes:work.capacity_bytes(),header:size_of::<SoA>(),..Sample::default()};
    for _ in 0..reps{
        work.reset(base).unwrap();
        let c=ticks();let t=Instant::now();
        if split{for _ in 0..TICKS{black_box(&mut *work).step_split();}}
        else{for _ in 0..TICKS{black_box(&mut *work).step_fused();}}
        s.ns+=t.elapsed().as_nanos();s.cpu+=ticks()-c;
        for (i,&e) in expected.iter().enumerate(){assert_eq!(work.entity(i),Some(e));}
    }
    s
}
fn run(name:&str,n:usize,k:u8,reps:usize){
    let f=fixture(n,k,0x5ad3_829f);let abase=AoS::from_entities(&f).unwrap();let bbase=SoA::from_entities(&f).unwrap();
    let mut aw=AoS::from_entities(&f).unwrap();let mut bw=SoA::from_entities(&f).unwrap();let mut cw=SoA::from_entities(&f).unwrap();
    // Exact comparison at ALL 20 steps, all positions, velocities, age,
    // flags and cold metadata. Not merely a checksum or final position.
    for _ in 0..TICKS{
        aw.step();bw.step_fused();cw.step_split();
        for (i,&e) in aw.entities().iter().enumerate(){assert_eq!(Some(e),bw.entity(i));assert_eq!(Some(e),cw.entity(i));}
    }
    let expected=aw.entities().to_vec();drop(f);
    a(&abase,&mut aw,&expected,1);b(&bbase,&mut bw,&expected,1,false);b(&bbase,&mut cw,&expected,1,true);
    let orders=[[0,1,2],[1,2,0],[2,0,1],[2,1,0],[1,0,2],[0,2,1]];
    for r in 0..12{
        let order=orders[r%6];let tag:String=order.iter().map(|&i|char::from(b'A'+i as u8)).collect();
        let mut out:[Sample;3]=std::array::from_fn(|_|Sample::default());
        for i in order{out[i]=match i{0=>a(&abase,&mut aw,&expected,reps),1=>b(&bbase,&mut bw,&expected,reps,false),_=>b(&bbase,&mut cw,&expected,reps,true)};}
        for (i,s) in out.iter().enumerate(){println!("{name},{n},{reps},{r},{tag},{},{},{},{},{}",["aos","soa_fused","soa_split"][i],s.ns,s.cpu,s.bytes,s.header);}
    }
}
fn main(){
    eprintln!("entity_bytes={} cold_bytes={} aos_header={} soa_header={} fixed_ticks={}",size_of::<Entity>(),size_of::<Cold>(),size_of::<AoS>(),size_of::<SoA>(),TICKS);
    println!("case,entities,reps,round,order,layout,wall_ns,cpu_ticks,payload_capacity_bytes,header_bytes");
    run("mixed4096",4096,1,64);run("mixed32768",32768,1,24);
    run("air32768",32768,0,24);run("ground32768",32768,2,24);
    run("mixed131072",131072,1,8);
}
