// SPDX-License-Identifier: Apache-2.0
//! Exact original-vs-production float mesh benchmark, pinned original source.
mod old {include!(env!("FLOAT_MESH_WORLD_SOURCE"));}
#[path="../native/world.rs"] mod new;
use std::{hint::black_box,time::Instant};
use old::{WIDTH,HEIGHT,DEPTH};
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(clock:i32,ts:*mut Timespec)->i32;}
fn thread_ns()->u128{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u128*1_000_000_000+t.nsec as u128}
fn random(s:&mut u32)->u32{*s^=*s<<13;*s^=*s>>17;*s^=*s<<5;*s}
fn scene(kind:usize,seed:u32)->old::World{
    let mut w=old::World::new(seed);let mut state=seed|1;
    if kind!=0{for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{
        let r=random(&mut state);let b=match kind{
            1=>0,2=>1+((x+y+z)%6)as u8,3=>if (x+y+z)%2==0{1+(r%6)as u8}else{0},
            4=>if r%16==0{1+((r>>8)%6)as u8}else{0},
            5=>if r%8!=0{1+((r>>8)%6)as u8}else{0},_=>unreachable!()
        };w.set(x,y,z,b);
    }}}}
    w
}
fn equivalent(a:&[old::Vertex],b:&[new::Vertex])->bool{
    a.len()==b.len()&&a.iter().zip(b).all(|(a,b)|a.position.iter().chain(&a.color).zip(b.position.iter().chain(&b.color)).all(|(a,b)|a.to_bits()==b.to_bits()))
}
fn next(s:&mut u32)->(i32,i32,i32,u8){let n=random(s);((n%WIDTH as u32)as i32,((n>>8)%HEIGHT as u32)as i32,((n>>16)%DEPTH as u32)as i32,((n>>24)%7)as u8)}
fn verify(){
    let mut count=0u64;
    for cap in [0,1,2,3,4,5,6,7,8,9,11,13,31,63,127,255]{
        let mut a=Vec::with_capacity(cap);let mut b=Vec::with_capacity(cap);
        for kind in [1,0,3,1,5,4,2]{
            let mut w=scene(kind,63);let mut v=new::World::load(&w.save()).unwrap();let mut s=37;
            for i in 0..8 {
                if i>0{let (x,y,z,id)=next(&mut s);assert_eq!(w.set(x,y,z,id),v.set(x,y,z,id));}
                w.mesh(&mut a);v.mesh(&mut b);
                assert!(equivalent(&a,&b),"cap {cap} kind {kind} i {i}");
                assert_eq!(a.capacity(),b.capacity(),"cap {cap} kind {kind} i {i}");
                assert_eq!(w.save(),v.save());count+=a.len()as u64;
            }
        }
    }
    eprintln!("PASS 896 production mesh grow/shrink/edit transitions, {count} exact f32 vertices + identical capacity/save");
}
fn timed_old(mut w:old::World,n:usize,edit:bool,mut out:Vec<old::Vertex>)->((u128,u128),Vec<old::Vertex>,Vec<u8>){
    let mut s=0x456a9821;let cpu=thread_ns();let start=Instant::now();
    for _ in 0..n{if edit{let (x,y,z,id)=next(&mut s);w.set(x,y,z,id);}w.mesh(&mut out);black_box(out.as_slice());}
    let times=(start.elapsed().as_nanos(),thread_ns()-cpu);(times,out,w.save())
}
fn timed_new(mut w:new::World,n:usize,edit:bool,mut out:Vec<new::Vertex>)->((u128,u128),Vec<new::Vertex>,Vec<u8>){
    let mut s=0x456a9821;let cpu=thread_ns();let start=Instant::now();
    for _ in 0..n{if edit{let (x,y,z,id)=next(&mut s);w.set(x,y,z,id);}w.mesh(&mut out);black_box(out.as_slice());}
    let times=(start.elapsed().as_nanos(),thread_ns()-cpu);(times,out,w.save())
}
fn main(){
    verify();
    println!("scene,pair,order,a_wall_ns,b_wall_ns,a_cpu_ns,b_cpu_ns,reps,vertices,capacity");
    for kind in 0..8{
        let edit=kind>=6;let base=if edit{if kind==6{0}else{3}}else{kind};
        let input=scene(base,0x45a977c1).save();
        let reps=if base==3||base==5{40}else{180};
        for pair in 0..12{
            let a=old::World::load(&input).unwrap();let b=new::World::load(&input).unwrap();
            let(mut aa,mut bb)=(Vec::new(),Vec::new());a.mesh(&mut aa);b.mesh(&mut bb);
            assert!(equivalent(&aa,&bb));assert_eq!(aa.capacity(),bb.capacity());
            let ((ta,oa,sa),(tb,ob,sb))=if pair%2==0{
                let x=timed_old(a,reps,edit,aa);let y=timed_new(b,reps,edit,bb);(x,y)
            }else{let y=timed_new(b,reps,edit,bb);let x=timed_old(a,reps,edit,aa);(x,y)};
            assert!(equivalent(&oa,&ob));assert_eq!(oa.capacity(),ob.capacity());assert_eq!(sa,sb);
            println!("{kind},{pair},{},{},{},{},{},{reps},{},{}",if pair%2==0{"AB"}else{"BA"},ta.0,tb.0,ta.1,tb.1,oa.len(),oa.capacity());
        }
    }
}
