//! Host-only matched synthetic homogeneous chest tally probe.
#![allow(dead_code)]
#[path="../inventory-reference/inventory.rs"]mod inventory;
mod comparator;
use inventory::{ItemId,Stack};
use comparator::{Chest,Tally,ScanTotal,CachedTotal};
use std::{hint::black_box,time::Instant};
const OPS:u32=2_000_000;
#[derive(Clone,Copy)]struct Case{label:&'static str,initial:u32,edit_every:u32,read:bool}
fn cpu()->u64{
    let s=std::fs::read_to_string("/proc/thread-self/stat").unwrap();let t=s.rsplit_once(')').unwrap().1.split_whitespace().collect::<Vec<_>>();
    t[11].parse::<u64>().unwrap()+t[12].parse::<u64>().unwrap()
}
fn run<T:Tally>(c:Case)->(u128,u64,u64,u64,usize){
    let mut chest=Chest::<T>::new();chest.set_total(c.initial).unwrap();
    let(mut checksum,mut writes)=(0u64,0u64);let mut rng=0xd51af8536a179u64;
    let c0=cpu();let t0=Instant::now();
    for i in 0..OPS{
        if c.edit_every!=0&&i%c.edit_every==0{
            rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;
            let slot=(rng%27)as usize;let n=((rng>>16)%65)as u32;
            let s=if n==0{None}else{Some(Stack::new(ItemId::Stone,n).unwrap())};
            black_box(&mut chest).replace_slot(slot,s).unwrap();writes+=1;
        }
        if c.read{let s=black_box(&chest).signal();checksum=checksum.wrapping_add(u64::from(black_box(s)));}
    }
    let ns=t0.elapsed().as_nanos();let c1=cpu();black_box(&chest);
    let o=chest.observe();let digest=o.slots.iter().fold(0xCBF29CE484222325u64,|a,s|(a^u64::from(s.map(Stack::count).unwrap_or(0))).wrapping_mul(0x100000001B3));
    (ns,c1-c0,checksum^digest,writes,std::mem::size_of::<Chest<T>>())
}
fn main(){
    let cases=[Case{label:"empty_read",initial:0,edit_every:0,read:true},
        Case{label:"full_read",initial:1728,edit_every:0,read:true},
        Case{label:"sparse_edit_read",initial:124,edit_every:128,read:true},
        Case{label:"frequent_edit_read",initial:124,edit_every:1,read:true},
        Case{label:"edit_only",initial:124,edit_every:1,read:false}];
    println!("case,pair,order,operations,a_wall_ns,b_wall_ns,a_cpu_100hz,b_cpu_100hz,writes,reads,a_capacity_bytes,b_capacity_bytes,digest");
    for c in cases{for p in 0..12{
        let(a,b)=if p%2==0{(run::<ScanTotal>(c),run::<CachedTotal>(c))}else{let b=run::<CachedTotal>(c);(run::<ScanTotal>(c),b)};
        assert_eq!((a.2,a.3),(b.2,b.3));
        println!("{},{},{},{},{},{},{},{},{},{},{},{},{:016x}",c.label,p,if p%2==0{"AB"}else{"BA"},OPS,a.0,b.0,a.1,b.1,a.3,if c.read{OPS}else{0},a.4,b.4,a.2);
    }}
}
