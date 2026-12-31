// SPDX-License-Identifier: Apache-2.0
//! Synthetic host control-ABI cost, not JNI or Android performance.
use typed_core::{TypedCore,MeshMode,world::{StateId,StateSection},ffi::*};
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Ts{sec:i64,ns:i64}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1000000000+t.ns as u64}
fn ok(r:Reply)->u64{assert_eq!(r.status,0);r.value}
fn hash(data:&[u8])->u64{data.iter().fold(0,|h,b|h.wrapping_mul(16777619)^(*b as u64))}
fn direct(bytes:&[u8],kind:u32)->Vec<u8>{
    let mut c=TypedCore::new(128,128).unwrap();
    if kind==1{c.import_mcsr(bytes).unwrap();c.export_mcsr([0;3]).unwrap()}
    else{c.restore_snapshot(bytes).unwrap();c.snapshot().unwrap()}
}
fn via_ffi(bytes:&[u8],kind:u32)->Vec<u8>{
    let h=ok(tc_new(128,128));ok(tc_begin_upload(h,kind,bytes.len()as u32));
    for part in bytes.chunks(64){
        let mut c=InputChunk{len:part.len()as u32,reserved:0,data:[0;64]};
        c.data[..part.len()].copy_from_slice(part);ok(tc_upload_chunk(h,c));
    }
    ok(tc_finish_upload(h));
    let n=if kind==1{ok(tc_prepare_mcsr(h,0,0,0))}else{ok(tc_prepare_snapshot(h))}as usize;
    let mut out=Vec::with_capacity(n);
    for i in (0..n).step_by(64){let c=tc_read_transfer(h,i as u32);assert_eq!(c.status,0);out.extend_from_slice(&c.data[..c.len as usize]);}
    ok(tc_clear_transfer(h));ok(tc_free(h));out
}
fn fixtures()->(Vec<u8>,Vec<u8>){
    let data=StateSection::new([0;3],(0..4096).map(|i|StateId::from_byte((i%72)as u8).unwrap()).collect()).unwrap().save();
    let mut c=TypedCore::new(128,128).unwrap();
    for i in 0..128{c.insert_uniform([i*16,0,0],0).unwrap();if i%4==0{c.edit([i*16,1,1],3).unwrap();}}
    (data,c.snapshot().unwrap())
}
fn staged_capacity(bytes:&[u8],kind:u32)->u64{
    let h=ok(tc_new(128,128));ok(tc_begin_upload(h,kind,bytes.len()as u32));let n=ok(tc_staged_bytes(h));ok(tc_free(h));n
}
fn transfer_time(input:&[u8],kind:u32,reps:usize,ffi:bool)->(u64,u128,u64){
    let mut digest=0u64;let t=cpu();let w=Instant::now();
    for _ in 0..reps{
        let data=if ffi{via_ffi(black_box(input),kind)}else{direct(black_box(input),kind)};
        digest=digest.wrapping_add(hash(black_box(&data)));
    }
    let t=cpu()-t;let w=w.elapsed().as_nanos();(t,w,digest)
}
fn fill_mesh_direct()->TypedCore{
    let mut c=TypedCore::new(7,0).unwrap();c.insert_uniform([0;3],3).unwrap();
    for o in [[16,0,0],[-16,0,0],[0,16,0],[0,-16,0],[0,0,16],[0,0,-16]]{c.insert_uniform(o,0).unwrap();}
    assert_eq!(c.build_mesh([0;3],MeshMode::Unit).unwrap().quad_count,1536);c
}
fn fill_mesh_ffi()->u64{
    let h=ok(tc_new(7,0));ok(tc_insert_uniform(h,0,0,0,3));
    for [x,y,z] in [[16,0,0],[-16,0,0],[0,16,0],[0,-16,0],[0,0,16],[0,0,-16]]{ok(tc_insert_uniform(h,x,y,z,0));}
    let m=tc_build_mesh(h,0,0,0,0);assert_eq!((m.status,m.quad_count),(0,1536));h
}
fn mesh_time(c:&TypedCore,h:u64,reps:usize,ffi:bool)->(u64,u128,u64){
    let t=cpu();let w=Instant::now();let mut digest=0u64;
    for _ in 0..reps{
        if ffi{
            for i in (0..1536).step_by(8){let chunk=tc_mesh_chunk(h,i);assert_eq!((chunk.status,chunk.len),(0,64));
                for b in chunk.data{digest=digest.wrapping_mul(16777619)^(b as u64);}}
        }else{
            for q in c.mesh_quads().unwrap(){for b in q.bytes(){digest=digest.wrapping_mul(16777619)^(b as u64);}}
        }
    }
    (cpu()-t,w.elapsed().as_nanos(),digest)
}
fn main(){
    println!("case,round,order,reps,bytes_per_rep,a_cpu_ns,b_cpu_ns,a_wall_ns,b_wall_ns,observed_upload_capacity,ffi_blocks_per_rep,digest");
    let(mcsr,snapshot)=fixtures();
    for(name,input,kind,reps) in [("mcsr",&mcsr,1,128),("snapshot128",&snapshot,2,16)]{
        assert_eq!(direct(input,kind),*input);assert_eq!(via_ffi(input,kind),*input);
        let staged=staged_capacity(input,kind);
        for r in 0..18{
            let(a,b)=if r%2==0{(transfer_time(input,kind,reps,false),transfer_time(input,kind,reps,true))}
                else{let b=transfer_time(input,kind,reps,true);let a=transfer_time(input,kind,reps,false);(a,b)};
            assert_eq!(a.2,b.2);assert_eq!(ok(tc_total_staged_bytes()),0);
            println!("{name},{r},{},{},{},{},{},{},{},{},{},{}",if r%2==0{"AB"}else{"BA"},reps,input.len(),a.0,b.0,a.1,b.1,staged,2*input.len().div_ceil(64),a.2);
        }
    }
    let c=fill_mesh_direct();let h=fill_mesh_ffi();
    for r in 0..18{
        let(a,b)=if r%2==0{(mesh_time(&c,h,128,false),mesh_time(&c,h,128,true))}
            else{let b=mesh_time(&c,h,128,true);let a=mesh_time(&c,h,128,false);(a,b)};
        assert_eq!(a.2,b.2);
        println!("mesh_descriptor_read,{r},{},128,12288,{},{},{},{},0,192,{}",if r%2==0{"AB"}else{"BA"},a.0,b.0,a.1,b.1,a.2);
    }
    ok(tc_free(h));assert_eq!(ok(tc_total_staged_bytes()),0);
}
