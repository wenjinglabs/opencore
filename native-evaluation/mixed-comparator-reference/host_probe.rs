//! Synthetic exact rational occupancy scan vs cached tally host probe.
#![allow(dead_code)]
mod mixed;
use mixed::{Chest,Tally,ScanUnits,CachedUnits,Item,Stack,SLOTS};
use std::{hint::black_box,time::Instant};
const OPS:u32=2_000_000;
const IDS:[Item;3]=[Item::Stone,Item::Egg,Item::WoodenShovel];
#[derive(Clone,Copy)]struct Case{label:&'static str,initial:u8,edit_every:u32,read:bool}
fn cpu()->u64{
    let s=std::fs::read_to_string("/proc/thread-self/stat").unwrap();let t=s.rsplit_once(')').unwrap().1.split_whitespace().collect::<Vec<_>>();
    t[11].parse::<u64>().unwrap()+t[12].parse::<u64>().unwrap()
}
fn run<T:Tally>(c:Case)->(u128,u64,u64,u64,usize){
    let mut chest=Chest::<T>::new();
    let mut slots=[None;SLOTS];
    for i in 0..c.initial as usize{let id=IDS[i%3];slots[i]=Some(Stack::new(id,u32::from(id.limit())).unwrap());}
    chest.set_slots(slots);
    let(mut checksum,mut writes)=(0u64,0u64);let mut rng=0x718fc22909bd3u64;
    let c0=cpu();let t0=Instant::now();
    for i in 0..OPS{
        if c.edit_every!=0&&i%c.edit_every==0{
            rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;let ix=(rng%SLOTS as u64)as usize;
            let id=IDS[((rng>>11)%3)as usize];let n=((rng>>23)%u64::from(id.limit()+1))as u32;
            let s=if n==0{None}else{Some(Stack::new(id,n).unwrap())};
            black_box(&mut chest).replace_slot(ix,s).unwrap();writes+=1;
        }
        if c.read{let s=black_box(&chest).signal();checksum=checksum.wrapping_add(u64::from(black_box(s)));}
    }
    let ns=t0.elapsed().as_nanos();let c1=cpu();black_box(&chest);
    let o=chest.observe();
    let digest=o.slots.iter().fold(0xCBF29CE484222325u64,|a,s|{
        let val=s.map(|x|(u64::from(x.item() as u8)<<8)|u64::from(x.count())).unwrap_or(0);
        (a^val).wrapping_mul(0x100000001B3)
    });
    (ns,c1-c0,checksum^digest,writes,std::mem::size_of::<Chest<T>>())
}
fn main(){
    let cases=[Case{label:"empty_read",initial:0,edit_every:0,read:true},
        Case{label:"mixed_full_read",initial:27,edit_every:0,read:true},
        Case{label:"sparse_edit_read",initial:3,edit_every:128,read:true},
        Case{label:"frequent_edit_read",initial:3,edit_every:1,read:true},
        Case{label:"edit_only",initial:3,edit_every:1,read:false}];
    println!("case,pair,order,operations,a_wall_ns,b_wall_ns,a_cpu_100hz,b_cpu_100hz,writes,reads,a_capacity_bytes,b_capacity_bytes,digest");
    for c in cases{for p in 0..12{
        let(a,b)=if p%2==0{(run::<ScanUnits>(c),run::<CachedUnits>(c))}else{let b=run::<CachedUnits>(c);(run::<ScanUnits>(c),b)};
        assert_eq!((a.2,a.3),(b.2,b.3));
        println!("{},{},{},{},{},{},{},{},{},{},{},{},{:016x}",c.label,p,if p%2==0{"AB"}else{"BA"},OPS,a.0,b.0,a.1,b.1,a.3,if c.read{OPS}else{0},a.4,b.4,a.2);
    }}
}
