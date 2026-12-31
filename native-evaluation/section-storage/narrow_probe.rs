// SPDX-License-Identifier: Apache-2.0
//! Compared against a separate dense-u8 baseline valid only for IDs ≤71.
#[allow(dead_code)] #[path="storage.rs"] mod storage;
use storage::*;
use std::hint::black_box;
#[repr(C)] struct Ts{sec:i64,ns:i64}
unsafe extern "C"{fn clock_gettime(id:i32,p:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
fn rng(x:&mut u64)->u64{*x^=*x<<13;*x^=*x>>7;*x^=*x<<17;*x}
fn timed<const PACKED:bool>(cells:&[u8;CELLS],positions:&[usize],scan:bool)->(u64,u64,usize){
    let wide=cells.map(u32::from);let adaptive=Section::from_cells(&wide);
    let narrow=Box::new(*cells);let mut out=[0u32;CELLS];let mut digest=0u64;
    let t=cpu();
    if scan{
        for _ in 0..1024{
            let out=black_box(&mut out);
            if PACKED{adaptive.copy_into(out)}
            else{for(i,v)in out.iter_mut().enumerate(){*v=u32::from(narrow[i]);}}
            black_box(out);
        }
    }else{
        for &i in black_box(positions){
            let x=if PACKED{adaptive.get(i).unwrap()}else{u32::from(narrow[i])};
            digest=digest.wrapping_mul(16777619)^x as u64;
        }
    }
    let ns=cpu()-t;
    if scan{assert_eq!(out,wide);for &v in &out{digest=digest.wrapping_mul(16777619)^v as u64}}
    (ns,digest,if PACKED{adaptive.resident_bytes()}else{CELLS})
}
fn main(){
    let mut cells=[0u8;CELLS];for i in 0..8{cells[1024+16*i+2]=1;}cells[1024+2*16+3]=2;
    let mut s=0x91bf32;let positions:Vec<_>=(0..262144).map(|_|rng(&mut s)as usize%CELLS).collect();
    println!("case,round,order,u8_cpu_ns,u32_packed_cpu_ns,u8_capacity_bytes,packed_capacity_bytes,digest");
    for (name,scan) in [("copy_to_u32_output",true),("random_get_u32_value",false)]{
        for r in 0..18{
            let (a,b)=if r%2==0{(timed::<false>(&cells,&positions,scan),timed::<true>(&cells,&positions,scan))}
                else{let b=timed::<true>(&cells,&positions,scan);let a=timed::<false>(&cells,&positions,scan);(a,b)};
            assert_eq!(a.1,b.1);
            println!("{name},{r},{},{},{},{},{},{}",if r%2==0{"AB"}else{"BA"},a.0,b.0,a.2,b.2,a.1);
        }
    }
}
