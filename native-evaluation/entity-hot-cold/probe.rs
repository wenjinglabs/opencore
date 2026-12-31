// SPDX-License-Identifier: Apache-2.0
#![allow(dead_code)]
mod entity;use entity::*;use std::{hint::black_box,time::Instant};
#[repr(C)]struct Ts{sec:i64,ns:i64}
unsafe extern "C"{fn clock_gettime(id:i32,t:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);(t.sec as u64)*1_000_000_000+t.ns as u64}
fn digest(c:Cold)->u64{u64::from(c.id)^((c.owner as u64)<<32)^c.tag^((c.flags as u64)<<5)^u64::from(c.kind)^(u64::from(c.variant)<<8)}
fn a(w:&mut AoS,n:usize,mode:u8)->u64{let mut h=0;for k in 0..TICKS{black_box(&mut *w).step();let stride=match mode{0=>continue,1=>16,_=>1};for i in (k%stride..n).step_by(stride){h^=black_box(digest(w.entities()[i].cold)).rotate_left((i%64)as u32)}}h}
fn b(w:&mut HotCold,n:usize,mode:u8)->u64{let mut h=0;for k in 0..TICKS{black_box(&mut *w).step();let stride=match mode{0=>continue,1=>16,_=>1};for i in (k%stride..n).step_by(stride){h^=black_box(digest(w.cold(i).unwrap())).rotate_left((i%64)as u32)}}h}
fn c(w:&mut SoA,n:usize,mode:u8)->u64{let mut h=0;for k in 0..TICKS{black_box(&mut *w).step_fused();let stride=match mode{0=>continue,1=>16,_=>1};for i in (k%stride..n).step_by(stride){h^=black_box(digest(w.entity(i).unwrap().cold)).rotate_left((i%64)as u32)}}h}
fn run(n:usize,kind:u8,mode:u8,reps:usize){
    let f=fixture(n,kind,0x8b731);let ab=AoS::from_entities(&f).unwrap();let bb=HotCold::from_entities(&f).unwrap();let cb=SoA::from_entities(&f).unwrap();
    let mut aw=AoS::from_entities(&f).unwrap();let mut bw=HotCold::from_entities(&f).unwrap();let mut cw=SoA::from_entities(&f).unwrap();
    for _ in 0..TICKS{aw.step();bw.step();cw.step_fused();for (i,&e) in aw.entities().iter().enumerate(){assert_eq!(bw.entity(i),Some(e));assert_eq!(cw.entity(i),Some(e));assert_eq!(e.cold,f[i].cold);}}
    let expect=aw.entities().to_vec();
    aw.reset(&ab).unwrap();bw.reset(&bb).unwrap();cw.reset(&cb).unwrap();let want=a(&mut aw,n,mode);assert_eq!(b(&mut bw,n,mode),want);assert_eq!(c(&mut cw,n,mode),want);
    let (hot,cold)=bw.payloads();let bytes=[aw.capacity_bytes(),hot+cold,cw.capacity_bytes()];let hdr=[size_of::<AoS>(),size_of::<HotCold>(),size_of::<SoA>()];
    let orders=[[0,1,2],[1,2,0],[2,0,1],[2,1,0],[1,0,2],[0,2,1]];
    for group in 0..12{
        let order=orders[group%6];let tag:String=order.iter().map(|&i|char::from(b'A'+i as u8)).collect();
        for path in order{let(mut t,mut w)=(0u64,0u128);
            for _ in 0..reps{
                match path{0=>aw.reset(&ab).unwrap(),1=>bw.reset(&bb).unwrap(),_=>cw.reset(&cb).unwrap()}
                let s=cpu();let now=Instant::now();let res=match path{0=>a(&mut aw,n,mode),1=>b(&mut bw,n,mode),_=>c(&mut cw,n,mode)};w+=now.elapsed().as_nanos();t+=cpu()-s;
                assert_eq!(res,want);
                match path{0=>assert_eq!(aw.entities(),expect),1=>for(i,&e)in expect.iter().enumerate(){assert_eq!(bw.entity(i),Some(e))},_=>for(i,&e)in expect.iter().enumerate(){assert_eq!(cw.entity(i),Some(e))}}
            }
            println!("{n},{kind},{mode},{reps},{group},{tag},{path},{t},{w},{},{},{hot},{cold},{want}",bytes[path],hdr[path]);
        }
    }
}
fn main(){
    println!("entities,kind,cold_mode,reps,group,order,path,cpu_ns,wall_ns,payload_bytes,header_bytes,hot_bytes,cold_bytes,digest");
    for (n,k,m,reps) in [(4096,1,0,8),(32768,1,0,2),(32768,0,0,2),(32768,2,0,2),(131072,1,0,1),(32768,1,1,2),(32768,1,2,2),(131072,1,1,1)]{run(n,k,m,reps)}
}
