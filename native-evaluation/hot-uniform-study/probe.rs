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
fn verify(){
    let reg=Registry::new(&[]).unwrap();let other=Registry::new(&[]).unwrap();
    let code=Code::from(&reg,3).unwrap();let air=Code::from(&reg,0).unwrap();
    let src=sources(&reg);let mut a:Vec<_>=src.iter().map(|x|Dense::load(&reg,x).unwrap()).collect();
    let mut b:Vec<_>=src.iter().map(|x|Hot::load(&reg,x).unwrap()).collect();
    assert_eq!(b.iter().map(Hot::backing).sum::<usize>(),81*DENSE_BYTES);
    assert_eq!(b[0].edit(0,code,8191),Err(hot::Error::Budget));assert_eq!(b[0].revision(),1);assert_eq!(b[0].backing(),0);
    assert_eq!(b[0].edit(0,Code::from(&other,3).unwrap(),8192),Err(hot::Error::Foreign));
    assert_eq!(b[0].edit(4096,code,8192),Err(hot::Error::Bounds));
    assert_eq!(b[0].edit(0,air,0),Ok(false));assert_eq!(b[0].backing(),0);
    let mut s=7;let(mut changed,mut noop)=(0,0);
    for _ in 0..60_000{
        let r=rng(&mut s);let sec=(r as usize)%216;let i=((r>>8)as usize)%CELLS;
        let c=Code::from(&reg,((r>>24)%35)as u16).unwrap();
        let x=a[sec].edit(i,c).unwrap();let y=b[sec].edit(i,c,8192).unwrap();
        assert_eq!(x,y);assert_eq!(a[sec].revision(),b[sec].revision());if x{changed+=1}else{noop+=1}
        assert_eq!(a[sec].get(i),b[sec].get(i));
    }
    let(mut av,mut bv)=([0;CELLS],[0;CELLS]);
    for(i,(a,b))in a.iter().zip(&b).enumerate(){a.copy_into(&mut av);b.copy_into(&mut bv);assert_eq!(av,bv,"{i}")}
    let src=ColdSection::encode(&reg,reg.fingerprint(),[0,0,0],&[0;CELLS]).unwrap();
    let mut h=Hot::load(&reg,&src).unwrap();assert!(h.edit(1,code,8192).unwrap());assert!(h.edit(1,air,0).unwrap());
    let rev=h.revision();assert!(h.compact());assert_eq!(h.backing(),0);assert_eq!(h.revision(),rev);
    eprintln!("PASS 60000 edits {changed} changes {noop} noops, 884736 exact final cells, budget/foreign/bounds/no-op/compact");
}
fn timed(f:impl FnOnce()->u64)->(u128,u128,u64){let c=cpu();let t=Instant::now();let out=f();(t.elapsed().as_nanos(),cpu()-c,out)}
fn main(){
 verify();let reg=Registry::new(&[]).unwrap();let src=sources(&reg);
 let a:Vec<_>=src.iter().map(|x|Dense::load(&reg,x).unwrap()).collect();let b:Vec<_>=src.iter().map(|x|Hot::load(&reg,x).unwrap()).collect();
 println!("work,pair,order,a_wall_ns,b_wall_ns,a_cpu_ns,b_cpu_ns,ops,digest,a_payload,b_payload,a_meta,b_meta");
 const OPS:usize=262144;let mut s=54321;let q:Vec<_>=(0..OPS).map(|_|{let r=rng(&mut s);((r%216)as usize,((r>>8)%4096)as usize)}).collect();
 for work in 0..5{for pair in 0..12{
   let run_a=||timed(||{let mut sum=0u64;match work{
    0=>for &(k,i)in &q{sum+=black_box(a[k].get(i).unwrap())as u64},
    1=>for _ in 0..8{for x in &a{for &raw in x.view(){sum+=black_box(raw)as u64}}},
    2=>for _ in 0..8{for x in &a{sum+=x.view().iter().filter(|&&v|v!=0).count()as u64}},
    3=>{let mut tmp=[0u16;CELLS];for _ in 0..32{for x in &a{x.copy_into(&mut tmp);black_box(&tmp);sum+=tmp[2047]as u64}}},
    _=>{for _ in 0..16{for (k,x) in a.iter().enumerate(){let v=x.view();for j in 0..64{sum+=black_box(v[(k*13+j*61)%CELLS])as u64}}}},
   }sum});
   let run_b=||timed(||{let mut sum=0u64;match work{
    0=>for &(k,i)in &q{sum+=black_box(b[k].get(i).unwrap())as u64},
    1=>for _ in 0..8{for x in &b{match x.view(){View::Uniform(v)=>{for _ in 0..CELLS{sum+=black_box(v)as u64}},View::Dense(v)=>for &raw in v{sum+=black_box(raw)as u64}}}},
    2=>for _ in 0..8{for x in &b{sum+=match x.view(){View::Uniform(v)=>if v==0{0}else{CELLS},View::Dense(v)=>v.iter().filter(|&&v|v!=0).count()}as u64}},
    3=>{let mut tmp=[0u16;CELLS];for _ in 0..32{for x in &b{x.copy_into(&mut tmp);black_box(&tmp);sum+=tmp[2047]as u64}}},
    _=>{for _ in 0..16{for (k,x) in b.iter().enumerate(){match x.view(){View::Uniform(v)=>for _j in 0..64{sum+=black_box(v)as u64},View::Dense(v)=>for j in 0..64{sum+=black_box(v[(k*13+j*61)%CELLS])as u64}}}}},
   }sum});
   let(x,y)=if pair%2==0{(run_a(),run_b())}else{let y=run_b();let x=run_a();(x,y)};
   assert_eq!(x.2,y.2);
   let ops=match work{0=>OPS,1|2=>8*216*CELLS,3=>32*216,_=>16*216*64};
   println!("{work},{pair},{},{},{},{},{},{ops},{},{},{},{},{}",if pair%2==0{"AB"}else{"BA"},x.0,y.0,x.1,y.1,x.2,a.iter().map(Dense::backing).sum::<usize>(),b.iter().map(Hot::backing).sum::<usize>(),a.capacity()*std::mem::size_of::<Dense>(),b.capacity()*std::mem::size_of::<Hot>());
 }}
}
