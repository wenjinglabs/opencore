//! Matched full reset vs sparse touched reset host probe, no game.
#![allow(dead_code)]
mod grid;
use grid::Grid;
use std::{hint::black_box,time::Instant};
const EDITS:u32=10_000;
#[derive(Clone,Copy)]struct Case{label:&'static str,dim:u16,mode:u8}
#[derive(Debug,PartialEq,Eq)]struct Work{clear:usize,wet:usize,reached:usize,peak:usize,capacity:usize,digest:u64}
fn cpu()->u64{
    let s=std::fs::read_to_string("/proc/thread-self/stat").unwrap();let t=s.rsplit_once(')').unwrap().1.split_whitespace().collect::<Vec<_>>();
    t[11].parse::<u64>().unwrap()+t[12].parse::<u64>().unwrap()
}
fn run<const S:bool>(c:Case)->(u128,u64,Work){
    let d=usize::from(c.dim);let mid=c.dim/2;
    let walls=(0..d*d).map(|i|c.mode==3&&i/d!=usize::from(mid)).collect::<Vec<_>>();
    let mut g=Grid::<S>::new(c.dim,c.dim,&walls).unwrap();
    if c.mode!=0{g.set_source(Some((mid,mid))).unwrap();}
    let(mut clear,mut wet,mut reached,mut peak)=(0usize,0usize,0usize,0usize);
    let c0=cpu();let t0=Instant::now();
    for i in 0..EDITS{
        let b=i&1==0;
        let work=match c.mode{
            0=>black_box(&mut g).set_source(if b{Some((mid,mid))}else{None}),
            1=>black_box(&mut g).set_wall(mid+1,mid,b),
            2|3=>black_box(&mut g).set_source(Some((if b{mid+2}else{mid},mid))),
            _=>unreachable!(),
        }.unwrap();
        clear+=work.clear_checked;wet+=work.clear_wet;reached+=work.reached;peak=peak.max(work.queue_peak);
        black_box(g.cells());
    }
    let ns=t0.elapsed().as_nanos();let c1=cpu();
    let digest=black_box(g.cells()).iter().fold(0xCBF29CE484222325u64,|a,&x|(a^u64::from(x)).wrapping_mul(0x100000001B3));
    (ns,c1-c0,Work{clear,wet,reached,peak,capacity:g.capacity_bytes(),digest})
}
fn main(){
    let cases=[Case{label:"small16_toggle",dim:16,mode:0},Case{label:"mid64_wall",dim:64,mode:1},
        Case{label:"large256_relocate",dim:256,mode:2},Case{label:"large256_corridor",dim:256,mode:3}];
    println!("case,pair,order,edits,a_wall_ns,b_wall_ns,a_cpu_100hz,b_cpu_100hz,a_clear_checked,b_clear_checked,wet_cleared,reached,queue_peak,a_capacity_bytes,b_capacity_bytes,output_digest");
    for c in cases{for p in 0..12{
        let(a,b)=if p%2==0{(run::<false>(c),run::<true>(c))}else{let b=run::<true>(c);(run::<false>(c),b)};
        assert_eq!((a.2.wet,a.2.reached,a.2.peak,a.2.digest),(b.2.wet,b.2.reached,b.2.peak,b.2.digest));assert!(b.2.clear<=a.2.clear);
        println!("{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:016x}",c.label,p,if p%2==0{"AB"}else{"BA"},EDITS,a.0,b.0,a.1,b.1,a.2.clear,b.2.clear,a.2.wet,a.2.reached,a.2.peak,a.2.capacity,b.2.capacity,a.2.digest);
    }}
}
