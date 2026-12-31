// SPDX-License-Identifier: Apache-2.0
mod delta;
use delta::{Delta,Grouped,Identity,Key,Limits,CELLS};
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
 println!("per_section,work,pair,order,a_wall_ns,b_wall_ns,a_cpu_ns,b_cpu_ns,flat_backing,grouped_backing,wire_bytes");
 let limits=Limits{entries:16384,peak_backing:2*1024*1024};
 for per in [1usize,8,32,128]{
    let mut d=Delta::new(id(),limits).unwrap();
    for s in 0..SECTIONS{for j in 0..per{let i=(j*127)%CELLS;let k=key(s,i);let old=base(id(),k);d.edit(d.revision(),k,old,(old+1)%8,&base).unwrap();}}
    let raw=d.encode(&base).unwrap();
    let q=Delta::decode(&raw,id(),limits,&base).unwrap();
    let g=match Grouped::from_flat(q){Ok(g)=>g,Err((q,_))=>{assert_eq!(per,1);assert_eq!(q.encode(&base).unwrap(),raw);eprintln!("PASS single entry per section no-gain fallback");continue}};
    assert_eq!(g.encode(&base).unwrap(),raw);
    for s in 0..SECTIONS{assert_eq!(d.materialize(key(s,0).x,0,&base).unwrap(),g.materialize(key(s,0).x,0,&base).unwrap())}
    for work in ["random","materialize","encode"]{
        for pair in 0..12{
            let a=||timed(||match work{
                "random"=>{let mut h=0u64;let mut s=12345u32;for _ in 0..100000{s^=s<<13;s^=s>>17;s^=s<<5;let j=s as usize%(SECTIONS*CELLS);h=h.rotate_left(1)^u64::from(black_box(d.get(key(j/CELLS,j%CELLS),&base).unwrap()));}h},
                "materialize"=>{let mut h=0u64;for _ in 0..4{for s in 0..SECTIONS{let c=black_box(d.materialize(key(s,0).x,0,&base).unwrap());h=h.rotate_left(1)^digest(&c);}}h},
                _=>{let mut h=0u64;for _ in 0..8{let raw=d.encode(&base).unwrap();h=h.rotate_left(1)^digest(&raw);}h}
            });
            let b=||timed(||match work{
                "random"=>{let mut h=0u64;let mut s=12345u32;for _ in 0..100000{s^=s<<13;s^=s>>17;s^=s<<5;let j=s as usize%(SECTIONS*CELLS);h=h.rotate_left(1)^u64::from(black_box(g.get(key(j/CELLS,j%CELLS),&base).unwrap()));}h},
                "materialize"=>{let mut h=0u64;for _ in 0..4{for s in 0..SECTIONS{let c=black_box(g.materialize(key(s,0).x,0,&base).unwrap());h=h.rotate_left(1)^digest(&c);}}h},
                _=>{let mut h=0u64;for _ in 0..8{let raw=g.encode(&base).unwrap();h=h.rotate_left(1)^digest(&raw);}h}
            });
            let(x,y)=if pair%2==0{(a(),b())}else{let y=b();let x=a();(x,y)};assert_eq!(x.2,y.2);
            println!("{per},{work},{pair},{},{},{},{},{},{},{},{}",if pair%2==0{"AB"}else{"BA"},x.0,y.0,x.1,y.1,d.backing(),g.backing(),raw.len());
        }
    }
 }
}
