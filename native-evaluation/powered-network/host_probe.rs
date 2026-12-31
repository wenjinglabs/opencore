//! Synthetic powered paths A/B benchmark. Host-only logical workload.
#![allow(dead_code)]
#[path="../inventory-reference/inventory.rs"]mod inventory;
#[path="../machine-network/network.rs"]mod network;
mod powered_network;
use inventory::ItemId;use network::{Destination,Schedule,FullScan,ActiveSet};use powered_network::PoweredNetwork;
use std::{hint::black_box,time::Instant};
const TICKS:u64=200_000;
#[derive(Clone,Copy)]struct Case{label:&'static str,enabled:usize,toggle:bool}
fn cpu()->u64{
    let s=std::fs::read_to_string("/proc/thread-self/stat").unwrap();let t=s.rsplit_once(')').unwrap().1.split_whitespace().collect::<Vec<_>>();
    t[11].parse::<u64>().unwrap()+t[12].parse::<u64>().unwrap()
}
fn run<S:Schedule>(c:Case)->(u128,u64,u64,u64,u32,usize){
    let d=(0..64).map(|i|if i%2==0{Destination::Hopper((i+1)as u8)}else{Destination::Chest((i/2)as u8)}).collect::<Vec<_>>();
    let mut n=PoweredNetwork::<S>::new(0,&d,32).unwrap();
    for j in 0..32{
        n.set_powered(j*2,j>=c.enabled).unwrap();n.set_powered(j*2+1,j>=c.enabled).unwrap();n.insert_hopper(j*2,ItemId::Stone,4).unwrap();
    }
    let(mut visited,mut moved)=(0u64,0u64);
    let c0=cpu();let start=Instant::now();
    for t in 0..TICKS{
        if t%40==0&&t!=0{
            for j in 0..32{
                if c.toggle{
                    let p=(j+t as usize/40)%32>=c.enabled;
                    black_box(&mut n).set_powered(2*j,p).unwrap();black_box(&mut n).set_powered(2*j+1,p).unwrap();
                }
                if !c.toggle&&j>=c.enabled{continue}
                let c=black_box(&n).chest(j).unwrap().iter().flatten().map(|v|u32::from(v.count())).sum::<u32>();
                if c!=0{black_box(&mut n).extract_chest(j,ItemId::Stone,c).unwrap();}
                let h=black_box(&n).hopper(j*2).unwrap();
                if !h.powered && h.slots.iter().all(Option::is_none){black_box(&mut n).insert_hopper(2*j,ItemId::Stone,4).unwrap();}
            }
        }
        let ts=black_box(&mut n).tick().unwrap();visited+=u64::from(ts.visited);moved+=u64::from(ts.transferred);
    }
    let elapsed=start.elapsed().as_nanos();let c1=cpu();assert_eq!(n.now(),TICKS);black_box(&n);
    (elapsed,c1-c0,visited,moved,n.total(ItemId::Stone),n.capacity_bytes())
}
fn main(){
    let cases=[Case{label:"locked64",enabled:0,toggle:false},Case{label:"mostly_locked64",enabled:1,toggle:false},
        Case{label:"all_enabled64",enabled:32,toggle:false},Case{label:"rotating8_of32",enabled:8,toggle:true}];
    println!("case,pair,order,ticks,a_wall_ns,b_wall_ns,a_cpu_100hz,b_cpu_100hz,a_visited,b_visited,transfers,a_capacity_bytes,b_capacity_bytes,final_stone");
    for c in cases{
        for p in 0..12{
            let(a,b)=if p%2==0{(run::<FullScan>(c),run::<ActiveSet>(c))}else{let b=run::<ActiveSet>(c);(run::<FullScan>(c),b)};
            assert_eq!((a.3,a.4),(b.3,b.4));assert!(b.2<=a.2);
            println!("{},{},{},{},{},{},{},{},{},{},{},{},{},{}",c.label,p,if p%2==0{"AB"}else{"BA"},TICKS,a.0,b.0,a.1,b.1,a.2,b.2,a.3,a.5,b.5,a.4);
        }
    }
}
