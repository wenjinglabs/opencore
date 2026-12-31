//! Paired host scan vs occupancy bitmask. Synthetic bounded transactions,
//! not a game workload benchmark. CPU ticks from Linux proc, no unsafe.
#![allow(dead_code)]
mod inventory;use inventory::*;
use std::{hint::black_box,time::Instant};
#[derive(Clone,Copy)]struct Case{name:&'static str,kind:u8,ops:usize}
const CASES:[Case;5]=[
 Case{name:"hopper5_chest27",kind:0,ops:1_500_000},
 Case{name:"sparse64",kind:1,ops:2_400_000},
 Case{name:"mixed54",kind:2,ops:2_400_000},
 Case{name:"full27_no_room",kind:3,ops:3_200_000},
 Case{name:"sparse5",kind:4,ops:4_800_000},
];
fn ticks()->u64{let s=std::fs::read_to_string("/proc/thread-self/stat").unwrap();let f:Vec<_>=s.rsplit_once(')').unwrap().1.split_whitespace().collect();
 f[11].parse::<u64>().unwrap()+f[12].parse::<u64>().unwrap()}
fn hash(h:u64,v:u64)->u64{h.rotate_left(7).wrapping_mul(0x9e37_79b1_85eb_ca87)^v}
fn digest<const N:usize,S:Search>(x:&Inventory<N,S>)->u64{
 x.slots().iter().fold(0x1a2b3c4d,|h,s|hash(h,s.map(|v|(u64::from(v.item().raw())<<8)|u64::from(v.count())).unwrap_or(0)))
}
fn sparse<const N:usize,S:Search>(ops:usize)->(u64,usize){
 let mut a=Inventory::<N,S>::new().unwrap();a.replace_slot(N-1,Some(Stack::new(ItemId::Stone,1).unwrap())).unwrap();
 let mut sum=0u64;
 for _ in 0..ops{
  sum=sum.wrapping_add(black_box(&a).first_occupied().unwrap()as u64);
  sum=sum.wrapping_add(u64::from(black_box(&a).room(ItemId::Dirt)));
  black_box(&mut a).insert_exact(ItemId::Test16,1).unwrap();black_box(a.slots());black_box(&mut a).extract_exact(ItemId::Test16,1).unwrap();
 }
 (hash(sum,digest(&a)),size_of::<Inventory<N,S>>())
}
fn run<S:Search>(c:Case)->(u64,usize){
 match c.kind{
  0=>{let(mut src,mut dst)=(Inventory::<5,S>::new().unwrap(),Inventory::<27,S>::new().unwrap());let mut h=0;
   for _ in 0..c.ops{
    black_box(&mut src).replace_slot(0,Some(Stack::new(ItemId::Stone,4).unwrap())).unwrap();
    for _ in 0..4{let i=black_box(&src).first_occupied().unwrap();black_box(&mut src).transfer_exact(black_box(&mut dst),i,ItemId::Stone,1).unwrap();}
    h=hash(h,u64::from(black_box(&dst).total(ItemId::Stone)));black_box(&mut dst).extract_exact(ItemId::Stone,4).unwrap();
   }(hash(hash(h,digest(&src)),digest(&dst)),size_of::<Inventory<5,S>>()+size_of::<Inventory<27,S>>())}
  1=>sparse::<64,S>(c.ops),
  2=>{let mut a=Inventory::<54,S>::new().unwrap();for i in 0..54{let(item,n)=if i%2==0{(ItemId::Stone,63)}else{(ItemId::Dirt,64)};
    a.replace_slot(i,Some(Stack::new(item,n).unwrap())).unwrap();}
   let mut h=0;for _ in 0..c.ops{black_box(&mut a).insert_exact(ItemId::Stone,1).unwrap();h=hash(h,u64::from(black_box(&a).total(ItemId::Stone)));black_box(&mut a).extract_exact(ItemId::Stone,1).unwrap();}
   (hash(h,digest(&a)),size_of::<Inventory<54,S>>())}
  3=>{let mut a=Inventory::<27,S>::new().unwrap();a.insert_exact(ItemId::Dirt,27*64).unwrap();let mut n=0u64;
   for _ in 0..c.ops{if black_box(&mut a).insert_exact(ItemId::Stone,1)==Err(Error::Full){n+=1;}}
   (hash(n,digest(&a)),size_of::<Inventory<27,S>>())}
  _=>sparse::<5,S>(c.ops),
 }
}
fn time<S:Search>(c:Case,expect:u64)->(u128,u64,usize){
 let cpu=ticks();let t=Instant::now();let (h,bytes)=run::<S>(black_box(c));let ns=t.elapsed().as_nanos();let c=ticks()-cpu;
 assert_eq!(h,expect);(ns,c,bytes)
}
fn main(){
 println!("case,ops,round,order,scan_wall_ns,mask_wall_ns,scan_cpu_ticks,mask_cpu_ticks,scan_struct_bytes,mask_struct_bytes,digest");
 for c in CASES{
  let(a,_)=run::<Scan>(c);let(b,_)=run::<Masked>(c);assert_eq!(a,b);
  for i in 0..12{
   let(x,y,tag)=if i%2==0{(time::<Scan>(c,a),time::<Masked>(c,a),"AB")}else{let y=time::<Masked>(c,a);(time::<Scan>(c,a),y,"BA")};
   println!("{},{},{},{},{},{},{},{},{},{},{:016x}",c.name,c.ops,i,tag,x.0,y.0,x.1,y.1,x.2,y.2,a);
  }
 }
}
