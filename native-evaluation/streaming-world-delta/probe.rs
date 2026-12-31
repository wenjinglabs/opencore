// SPDX-License-Identifier: Apache-2.0
mod delta;
use delta::{Delta,Identity,Key,Limits,CELLS};
use std::{hint::black_box,time::Instant};
const SECTIONS:usize=128;
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(clock:i32,t:*mut Timespec)->i32;}
fn cpu()->u128{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u128*1_000_000_000+t.nsec as u128}
fn id()->Identity{Identity{seed:2027,generator:[0x31;32],registry:[0x8c;32],world:[0x21;16]}}
fn base(id:Identity,k:Key)->u8{(id.seed.wrapping_add(k.x.wrapping_mul(31)).wrapping_add(k.z.wrapping_mul(7)).wrapping_add(i32::from(k.cell))&7)as u8}
fn key(section:usize,cell:usize)->Key{Key{x:section as i32-64,z:0,cell:cell as u16}}
fn digest(v:&[u8])->u64{v.iter().fold(0xcbf29ce484222325u64,|h,x|(h^u64::from(*x)).wrapping_mul(1099511628211))}
fn timed(f:impl FnOnce()->u64)->(u128,u128,u64){let c=cpu();let s=Instant::now();let result=f();(s.elapsed().as_nanos(),cpu()-c,result)}
fn main(){
 println!("per_section,work,pair,order,a_wall_ns,b_wall_ns,a_cpu_ns,b_cpu_ns,dense_backing,delta_backing,delta_wire");
 for per in [1usize,8,32,128]{
    let mut d=Delta::new(id(),Limits{entries:16384,peak_backing:2*1024*1024}).unwrap();
    let mut dense:Vec<[u8;CELLS]>=(0..SECTIONS).map(|s|std::array::from_fn(|i|base(id(),key(s,i)))).collect();
    for s in 0..SECTIONS{for j in 0..per{let i=(j*127)%CELLS;let k=key(s,i);let old=dense[s][i];let v=(old+1)%8;d.edit(d.revision(),k,old,v,&base).unwrap();dense[s][i]=v;}}
    for s in 0..SECTIONS{assert_eq!(d.materialize(key(s,0).x,0,&base).unwrap(),dense[s])}
    let raw=d.encode(&base).unwrap();let q=Delta::decode(&raw,id(),Limits{entries:16384,peak_backing:2*1024*1024},&base).unwrap();assert_eq!(d.entries(),q.entries());
    let mem=dense.capacity()*CELLS;let delta=d.backing();let wire=raw.len();
    for work in ["random","materialize","save"]{
        for pair in 0..12{
            let a=||timed(||match work{
                "random"=>{let mut h=0u64;let mut s=12345u32;for _ in 0..100000{s^=s<<13;s^=s>>17;s^=s<<5;let j=s as usize%(SECTIONS*CELLS);h=h.rotate_left(1)^u64::from(black_box(dense[j/CELLS][j%CELLS]));}h},
                "materialize"=>{let mut h=0u64;for _ in 0..4{for a in &dense{let c=black_box(*a);h=h.rotate_left(1)^digest(&c);}}h},
                _=>{let mut h=0u64;for _ in 0..8{let raw:Vec<_>=dense.iter().flat_map(|s|s.iter().copied()).collect();h=h.rotate_left(1)^digest(&raw);}h}
            });
            let b=||timed(||match work{
                "random"=>{let mut h=0u64;let mut s=12345u32;for _ in 0..100000{s^=s<<13;s^=s>>17;s^=s<<5;let j=s as usize%(SECTIONS*CELLS);h=h.rotate_left(1)^u64::from(black_box(d.get(key(j/CELLS,j%CELLS),&base).unwrap()));}h},
                "materialize"=>{let mut h=0u64;for _ in 0..4{for s in 0..SECTIONS{let c=black_box(d.materialize(key(s,0).x,0,&base).unwrap());h=h.rotate_left(1)^digest(&c);}}h},
                _=>{let mut h=0u64;for _ in 0..8{let raw=d.encode(&base).unwrap();h=h.rotate_left(1)^digest(&raw);}h}
            });
            let(x,y)=if pair%2==0{(a(),b())}else{let y=b();let x=a();(x,y)};
            // Wire formats intentionally differ. Logical section state
            // verified before timing, exact random/read materialize hashes.
            if work!="save"{assert_eq!(x.2,y.2)}else{assert_ne!(black_box(x.2),u64::MAX);assert_ne!(black_box(y.2),u64::MAX)}
            println!("{per},{work},{pair},{},{},{},{},{},{mem},{delta},{wire}",if pair%2==0{"AB"}else{"BA"},x.0,y.0,x.1,y.1);
        }
    }
 }
}
