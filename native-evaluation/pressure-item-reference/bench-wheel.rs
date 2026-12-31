// SPDX-License-Identifier: Apache-2.0
#![allow(dead_code)]
#[path="indexed-heap/heap.rs"]mod heap;use heap::queue;mod plate;use plate::*;
use std::time::Instant;
#[repr(C)]struct Ts{sec:i64,ns:i64}
unsafe extern "C"{fn clock_gettime(id:i32,t:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
type Work=Vec<Vec<(usize,bool)>>;
fn edits(n:usize,mode:u8)->Work{
    let mut seed=1u64;let mut rows=Vec::new();
    for t in 0..1024{let mut v=Vec::new();let count=match mode{0=>0,1=>4,_=>if t%4==0{n/2}else{0}};
        for _ in 0..count{seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;v.push((seed as usize%n,seed&256!=0));}
        rows.push(v);
    }rows
}
fn digest(s:&[Plate])->u64{let mut h=0xcbf29ce484222325u64;for p in s{h^=(p.kind==Kind::Oak)as u64|((p.item as u64)<<1)|((p.powered as u64)<<2);h=h.wrapping_mul(0x100000001b3);h^=p.due.unwrap_or(0);h=h.wrapping_mul(0x100000001b3)}h}
fn run(n:usize,m:u8){
    let work=edits(n,m);let kinds:Vec<_>=(0..n).map(|i|if i%3==0{Kind::Stone}else{Kind::Oak}).collect();
    let mut a=Scan::new(&kinds).unwrap();let mut b=Scheduled::indexed(&kinds).unwrap();
    for row in &work{for &(i,v) in row{a.set_item(i,v).unwrap();b.set_item(i,v).unwrap();}a.step().unwrap();b.step().unwrap();assert_eq!(a.view(),b.view());}
    let expected=a.view().to_vec();let hash=digest(&expected);let operations=work.iter().map(Vec::len).sum::<usize>();
    let orders=[[0,1,2],[1,2,0],[2,0,1],[2,1,0],[1,0,2],[0,2,1]];
    for g in 0..12{
        let order=orders[g%6];let tag:String=order.iter().map(|&i|char::from(b'A'+i as u8)).collect();
        for path in order{
            let c;let w;let mem;let v;let map;
            if path==0{
                let mut x=Scan::new(&kinds).unwrap();let s=cpu();let t=Instant::now();for row in &work{for &(i,v) in row{x.set_item(i,v).unwrap()}x.step().unwrap()}w=t.elapsed().as_nanos();c=cpu()-s;assert_eq!(x.view(),expected);mem=x.named_bytes();v=0;map=0;
            }else if path==1{
                let mut x=Scheduled::indexed(&kinds).unwrap();let s=cpu();let t=Instant::now();for row in &work{for &(i,v) in row{x.set_item(i,v).unwrap()}x.step().unwrap()}w=t.elapsed().as_nanos();c=cpu()-s;assert_eq!(x.view(),expected);(mem,v,map)=x.named_bytes();
            }else{
                let mut x=PlateWheel::new(&kinds).unwrap();let s=cpu();let t=Instant::now();for row in &work{for &(i,v) in row{x.set_item(i,v).unwrap()}x.step().unwrap()}w=t.elapsed().as_nanos();c=cpu()-s;assert_eq!(x.view(),expected);(mem,v)=x.named_bytes();map=0;
            }
            println!("{n},{m},{operations},{g},{tag},{path},{c},{w},{mem},{v},{map},{hash}");
        }
    }
}
fn main(){println!("plates,mode,edits,group,order,path,cpu_ns,wall_ns,plate_bytes,queue_vectors,peak_map_logical_bytes,digest");for (n,m) in [(256,0),(256,1),(256,2),(4096,0),(4096,1),(4096,2)]{run(n,m)}}
