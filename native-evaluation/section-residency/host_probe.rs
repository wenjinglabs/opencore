//! Synthetic metadata planner only; no section payload or real streaming IO.
#![allow(dead_code)]
mod residency;
use residency::{Window,Key,LoadAck,Plan};
use std::{hint::black_box,time::Instant};
#[derive(Clone,Copy)]struct Case{label:&'static str,radius:u8,moves:u32,mode:u8}
#[derive(Debug,PartialEq,Eq)]struct Work{examined:usize,entered:usize,left:usize,peak_plan:usize,peak_acks:usize,capacity:usize,digest:u64}
fn cpu()->u64{
    let s=std::fs::read_to_string("/proc/thread-self/stat").unwrap();let t=s.rsplit_once(')').unwrap().1.split_whitespace().collect::<Vec<_>>();
    t[11].parse::<u64>().unwrap()+t[12].parse::<u64>().unwrap()
}
fn acks(p:&Plan)->Vec<LoadAck>{p.enter().iter().map(|&key|LoadAck{window:p.window(),request:p.request(),key}).collect()}
fn run<const S:bool>(c:Case)->(u128,u64,Work){
    let mut w=Window::<S>::new(c.radius,0).unwrap();let mut center=Key{x:-12,z:15};
    let p=w.prepare(center).unwrap();let a=acks(&p);w.commit(p,&a).unwrap();
    let(mut examined,mut entered,mut left,mut peak_plan,mut peak_acks)=(0,0,0,0,0);
    let c0=cpu();let t0=Instant::now();
    for i in 0..c.moves{
        let next=match c.mode{
            0=>center,
            1=>Key{x:center.x+1,z:center.z},
            2=>Key{x:center.x+1,z:center.z+if i%2==0{1}else{-1}},
            3=>Key{x:if i%2==0{1000}else{-1000},z:if i%2==0{1000}else{-1000}},
            4=>{let s=black_box(&w).entry(center).unwrap().stamp;let s=black_box(&mut w).mark_dirty(s).unwrap();black_box(&mut w).acknowledge_saved(s).unwrap();Key{x:center.x+if i%2==0{1}else{-1},z:center.z}}
            _=>unreachable!(),
        };
        let p=black_box(&mut w).prepare(black_box(next)).unwrap();examined+=p.examined();entered+=p.enter().len();left+=p.leave().len();peak_plan=peak_plan.max(p.capacity_bytes());
        let ack=acks(&p);peak_acks=peak_acks.max(ack.capacity()*std::mem::size_of::<LoadAck>());
        black_box(&mut w).commit(p,&ack).unwrap();center=next;
    }
    let ns=t0.elapsed().as_nanos();let c1=cpu();assert_eq!(w.center(),Some(center));black_box(&w);
    let mut digest=0xCBF29CE484222325u64;let r=i32::from(c.radius);
    for x in center.x-r..=center.x+r{for z in center.z-r..=center.z+r{
        let e=w.entry(Key{x,z}).unwrap();
        for n in [x as u64,z as u64,e.stamp.generation,e.stamp.revision,u64::from(e.dirty),u64::from(e.pinned)]{
            digest=(digest^n).wrapping_mul(0x100000001B3);}
    }}
    (ns,c1-c0,Work{examined,entered,left,peak_plan,peak_acks,capacity:w.capacity_bytes(),digest})
}
fn main(){
    let cases=[
        Case{label:"stationary_r31",radius:31,moves:50_000,mode:0},
        Case{label:"step_r2",radius:2,moves:5000,mode:1},
        Case{label:"step_r31",radius:31,moves:5000,mode:1},
        Case{label:"diagonal_r31",radius:31,moves:5000,mode:2},
        Case{label:"teleport_r31",radius:31,moves:400,mode:3},
        Case{label:"dirty_save_zigzag_r31",radius:31,moves:5000,mode:4},
    ];
    println!("case,pair,order,moves,a_wall_ns,b_wall_ns,a_cpu_100hz,b_cpu_100hz,a_examined,b_examined,entered,left,a_plan_peak_bytes,b_plan_peak_bytes,a_ack_peak_bytes,b_ack_peak_bytes,a_resident_meta_bytes,b_resident_meta_bytes,digest");
    for c in cases{for p in 0..12{
        let(a,b)=if p%2==0{(run::<false>(c),run::<true>(c))}else{let b=run::<true>(c);(run::<false>(c),b)};
        assert_eq!((a.2.entered,a.2.left,a.2.digest,a.2.capacity,a.2.peak_plan,a.2.peak_acks),(b.2.entered,b.2.left,b.2.digest,b.2.capacity,b.2.peak_plan,b.2.peak_acks));
        assert!(b.2.examined<=a.2.examined);
        println!("{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:016x}",c.label,p,if p%2==0{"AB"}else{"BA"},c.moves,a.0,b.0,a.1,b.1,a.2.examined,b.2.examined,a.2.entered,a.2.left,a.2.peak_plan,b.2.peak_plan,a.2.peak_acks,b.2.peak_acks,a.2.capacity,b.2.capacity,a.2.digest);
    }}
}
