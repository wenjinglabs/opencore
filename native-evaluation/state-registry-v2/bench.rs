// SPDX-License-Identifier: Apache-2.0
#[allow(dead_code)]#[path="registry.rs"]mod registry;
use registry::*;
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Ts{sec:i64,ns:i64}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1000000000+t.ns as u64}
fn rng(s:&mut u64)->u64{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s}
#[derive(Clone,Copy)]enum Kind{Copy,Get,Decode,Encode}
fn fixture(r:&Registry,n:usize)->Section{
    let ids:Vec<_>=(0..n).map(|i|if i<115{r.from_raw(i as u16).unwrap()}else{r.from_raw(256+(i-115)as u16).unwrap()}).collect();
    let mut lines=Vec::with_capacity(CELLS);
    for i in 0..CELLS{
        let id=if n==3{match i{100..=107=>r.from_raw(3).unwrap(),200=>r.from_raw(4).unwrap(),_=>ids[0]}}
        else{ids[i%n]};
        lines.push(r.canonical(id).unwrap());
    }
    Section::from_lines([-16,0,0],r,&lines).unwrap()
}
struct M{cpu:u64,wall:u128,digest:u64}
#[inline(never)]fn time<const P:bool>(kind:Kind,s:&Section,p:&LocalPalette,r:&Registry,positions:&[usize],reps:usize)->M{
    let mut h=0u64;let mut out=[r.from_raw(0).unwrap();CELLS];let t=cpu();let w=Instant::now();
    match kind{
        Kind::Copy=>{for _ in 0..reps{
            if P{p.copy_to(black_box(&mut out))}else{black_box(&mut out).copy_from_slice(s.cells())}
            black_box(&out);
        }}
        Kind::Get=>{for &i in black_box(positions){let raw=if P{p.get(i).unwrap().raw()}else{s.cells()[i].raw()};h=h.wrapping_mul(16777619)^raw as u64;}}
        Kind::Decode=>{for _ in 0..reps{
            let d=if P{p.decode(r).unwrap()}else{s.clone()};
            black_box(d.cells());black_box(d.fingerprint());
        }}
        Kind::Encode=>{for _ in 0..reps{
            if P{let q=LocalPalette::from_section(s).unwrap();black_box(q.backing_bytes());black_box(q.get(42));}
            else{let q=s.clone();black_box(q.backing_bytes());black_box(q.cells()[42]);}
        }}
    }
    let ns=cpu()-t;let wall=w.elapsed().as_nanos();
    if matches!(kind,Kind::Copy){assert_eq!(&out[..],s.cells());for x in out{h=h.wrapping_mul(16777619)^x.raw()as u64}}
    M{cpu:ns,wall,digest:h}
}
fn main(){
    let declarations:Vec<_>=(0..257).map(|i|format!("synthetic:state\tvariant={i}")).collect();
    let refs:Vec<_>=declarations.iter().map(String::as_str).collect();
    let r=Registry::new(&refs).unwrap();
    let mut seed=0x12feedu64;let positions:Vec<_>=(0..262144).map(|_|rng(&mut seed)as usize%CELLS).collect();
    println!("case,distinct,round,order,reps,a_cpu_ns,b_cpu_ns,a_wall_ns,b_wall_ns,a_direct_bytes,b_local_bytes,coexisting_payload_bound,digest");
    for(case,n,kind,reps)in [
        ("sparse3_copy",3,Kind::Copy,1024),("sparse3_get",3,Kind::Get,1),
        ("dense13_copy",13,Kind::Copy,1024),("all115_get",115,Kind::Get,1),
        ("all256_copy",256,Kind::Copy,1024),("sparse3_cold_decode",3,Kind::Decode,512),
        ("all256_cold_decode",256,Kind::Decode,512),("sparse3_cold_encode",3,Kind::Encode,128),("all256_cold_encode",256,Kind::Encode,128),
    ]{
        let s=fixture(&r,n);let p=LocalPalette::from_section(&s).unwrap();assert_eq!(p.decode(&r).unwrap(),s);
        let mut out=[r.from_raw(0).unwrap();CELLS];p.copy_to(&mut out);assert_eq!(&out[..],s.cells());
        for i in 0..CELLS{assert_eq!(p.get(i),Some(s.cells()[i]));}
        for i in 0..18{
            let(a,b)=if i%2==0{(time::<false>(kind,&s,&p,&r,&positions,reps),time::<true>(kind,&s,&p,&r,&positions,reps))}
                else{let b=time::<true>(kind,&s,&p,&r,&positions,reps);let a=time::<false>(kind,&s,&p,&r,&positions,reps);(a,b)};
            assert_eq!(a.digest,b.digest);
            println!("{case},{n},{i},{},{},{},{},{},{},{},{},{},{}",
                if i%2==0{"AB"}else{"BA"},reps,a.cpu,b.cpu,a.wall,b.wall,s.backing_bytes(),p.backing_bytes(),s.backing_bytes()+p.backing_bytes(),a.digest);
        }
    }
}
