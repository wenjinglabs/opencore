//! Host-only paired wall/CPU and logical capacity/visit benchmark.
//! All authoritative ticks run; only proven idle no-op nodes may be skipped.
#![allow(dead_code)]
#[path="../inventory-reference/inventory.rs"]mod inventory;
mod network;
use inventory::ItemId;use network::{Network,Destination,Schedule,FullScan,ActiveSet};
use std::{hint::black_box,time::Instant};
const TICKS:u64=400_000;
fn cpu()->u64{
    let s=std::fs::read_to_string("/proc/thread-self/stat").unwrap();let t=s.rsplit_once(')').unwrap().1.split_whitespace().collect::<Vec<_>>();
    t[11].parse::<u64>().unwrap()+t[12].parse::<u64>().unwrap()
}
#[derive(Clone,Copy)]struct Case{label:&'static str,paths:usize,active:usize,blocked:bool}
#[derive(Debug,PartialEq,Eq)]struct Work{visited:u64,transfers:u64,capacity:usize,total:u32,last:u64}
fn run<S:Schedule>(case:Case)->(u128,u64,Work){
    let d=(0..case.paths*2).map(|i|if i%2==0{Destination::Hopper((i+1)as u8)}else{Destination::Chest((i/2)as u8)}).collect::<Vec<_>>();
    let mut n=Network::<S>::new(1,&d,case.paths).unwrap();
    if case.blocked{for j in 0..case.active{n.insert_hopper(j*2,ItemId::Stone,320).unwrap();n.insert_hopper(j*2+1,ItemId::Stone,320).unwrap();n.insert_chest(j,ItemId::Dirt,1728).unwrap();}}
    let(mut visited,mut tx)=(0u64,0u64);
    let c0=cpu();let start=Instant::now();
    for t in 0..TICKS{
        if !case.blocked&&case.active!=0&&t%40==0{
            for j in 0..case.active{
                if t!=0{black_box(&mut n).extract_chest(j,ItemId::Stone,4).unwrap();}
                black_box(&mut n).insert_hopper(2*j,ItemId::Stone,4).unwrap();
            }
        }
        let s=black_box(&mut n).tick().unwrap();visited+=u64::from(s.visited);tx+=u64::from(s.transferred);
    }
    let elapsed=start.elapsed().as_nanos();let c1=cpu();black_box(&n);
    let total=n.total(ItemId::Stone);let last=n.now();
    (elapsed,c1-c0,Work{visited,transfers:tx,capacity:n.capacity_bytes(),total,last})
}
fn main(){
    let cases=[
        Case{label:"idle64",paths:32,active:0,blocked:false},
        Case{label:"sparse64",paths:32,active:1,blocked:false},
        Case{label:"dense64",paths:32,active:32,blocked:false},
        Case{label:"sparse_blocked64",paths:32,active:1,blocked:true},
        Case{label:"dense_blocked64",paths:32,active:32,blocked:true},
        Case{label:"dense2",paths:1,active:1,blocked:false},
    ];
    println!("case,pair,order,ticks,a_wall_ns,b_wall_ns,a_cpu_100hz,b_cpu_100hz,a_visited,b_visited,transfers,a_capacity_bytes,b_capacity_bytes,final_stone,final_tick");
    for c in cases{
        for p in 0..12{
            let (a,b)=if p%2==0{(run::<FullScan>(c),run::<ActiveSet>(c))}else{let b=run::<ActiveSet>(c);(run::<FullScan>(c),b)};
            let (x,xc,aw)=a;let (y,yc,bw)=b;
            assert_eq!((aw.transfers,aw.total,aw.last),(bw.transfers,bw.total,bw.last));assert!(bw.visited<=aw.visited);
            println!("{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",c.label,p,if p%2==0{"AB"}else{"BA"},TICKS,x,y,xc,yc,aw.visited,bw.visited,aw.transfers,aw.capacity,bw.capacity,aw.total,aw.last);
        }
    }
}
