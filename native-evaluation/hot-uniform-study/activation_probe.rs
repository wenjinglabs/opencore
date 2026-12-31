// SPDX-License-Identifier: Apache-2.0
mod hot;
use hot::{Hot,Dense,Code,Registry,View,DENSE_BYTES};
use hot::codec::{ColdSection,CELLS};
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(clock:i32,ts:*mut Timespec)->i32;}
fn cpu()->u128{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u128*1_000_000_000+t.nsec as u128}
fn rng(s:&mut u32)->u32{*s^=*s<<13;*s^=*s>>17;*s^=*s<<5;*s}
fn sources(reg:&Registry)->Vec<ColdSection>{
    // Actual anonymous shape only: 135 uniform and 81 nonuniform,
    // synthetic unrelated IDs/positions, no private world reconstruction.
    let mut s=0x65a27;let mut result=Vec::new();
    for i in 0..216{
        let mut a=[0u16;CELLS];
        if i>=135{
            let count=if i<194{5+(i%12)}else{17+(i%19)};
            for (j,v)in a.iter_mut().enumerate(){*v=if j<count{j as u16}else{(rng(&mut s)%(count as u32))as u16};}
        }
        result.push(ColdSection::encode(reg,reg.fingerprint(),[(i as i32-100)*16,0,0],&a).unwrap());
    }result
}
fn timed(f:impl FnOnce()->u64)->(u128,u128,u64){let c=cpu();let t=Instant::now();let out=f();(t.elapsed().as_nanos(),cpu()-c,out)}

fn main(){
    let reg=Registry::new(&[]).unwrap();let src=sources(&reg);
    let mut uniform=Vec::new();for _ in 0..135{uniform.push(ColdSection::encode(&reg,reg.fingerprint(),[0,0,0],&[0;CELLS]).unwrap())}
    let code=Code::from(&reg,3).unwrap();
    println!("work,pair,order,a_wall_ns,b_wall_ns,a_cpu_ns,b_cpu_ns,ops");
    for work in 0..3{for pair in 0..12{
        let run_a=||{if work==2{
            let mut v:Vec<_>=uniform.iter().map(|x|Dense::load(&reg,x).unwrap()).collect();
            timed(||{for x in &mut v{assert!(x.edit(1,code).unwrap());black_box(x);}
                v.iter().map(|x|x.get(1).unwrap()as u64).sum()})
        }else{timed(||{let mut sum=0u64;for _ in 0..6{
            let v:Vec<_>=src.iter().map(|x|{
                if work==0{Dense::load(&reg,x).unwrap()}
                else{let c=ColdSection::parse(&reg,x.bytes()).unwrap();Dense::load(&reg,&c).unwrap()}
            }).collect();black_box(&v);sum+=v.iter().map(|x|x.get(2047).unwrap()as u64).sum::<u64>();
        }sum})}};
        let run_b=||{if work==2{
            let mut v:Vec<_>=uniform.iter().map(|x|Hot::load(&reg,x).unwrap()).collect();
            timed(||{for x in &mut v{assert!(x.edit(1,code,DENSE_BYTES).unwrap());black_box(x);}
                v.iter().map(|x|x.get(1).unwrap()as u64).sum()})
        }else{timed(||{let mut sum=0u64;for _ in 0..6{
            let v:Vec<_>=src.iter().map(|x|{
                if work==0{Hot::load(&reg,x).unwrap()}
                else{let c=ColdSection::parse(&reg,x.bytes()).unwrap();Hot::load(&reg,&c).unwrap()}
            }).collect();black_box(&v);sum+=v.iter().map(|x|x.get(2047).unwrap()as u64).sum::<u64>();
        }sum})}};
        let(x,y)=if pair%2==0{(run_a(),run_b())}else{let y=run_b();let x=run_a();(x,y)};
        assert_eq!(x.2,y.2);
        println!("{work},{pair},{},{},{},{},{},{}",if pair%2==0{"AB"}else{"BA"},x.0,y.0,x.1,y.1,if work==2{135}else{1296});
    }}
}
