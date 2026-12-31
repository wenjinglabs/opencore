// SPDX-License-Identifier: Apache-2.0
#[path="../voxel-opt/native/world.rs"]pub mod world;
mod baseline{include!(env!("SLOT_GAME_BASELINE"));pub fn vertical(g:&Game)->f32{g.vertical}}
mod candidate{include!(env!("SLOT_GENERIC_GAME"));pub fn vertical(g:&Game)->f32{g.vertical}}
use world::{World,WIDTH,HEIGHT,DEPTH};
use std::{ffi::c_long,time::Instant,hint::black_box};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
#[derive(Clone,Copy)]struct Step{dt:f32,s:f32,f:f32,lx:f32,ly:f32,a:u32}
fn next(r:&mut u32)->u32{*r^=*r<<13;*r^=*r>>17;*r^=*r<<5;*r}
fn signed(r:&mut u32)->f32{(next(r)%4097)as f32/2048.-1.}
fn fixture(case:&str)->Vec<u8>{
    let mut w=World::new(41);if case=="mixed"{return w.save()}
    for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{w.set(x,y,z,if y==0{1}else{0});}}}
    if case=="contact"{for y in 1..5{for x in 12..=20{w.set(x,y,15,3);}}}
    if case=="edits"{w.set(16,2,13,3);}
    w.save()
}
fn workload(case:&str,n:usize)->Vec<Step>{
    let mut r=0xa9e4_5d23;
    (0..n).map(|i|match case{
        "idle"=>Step{dt:0.0167,s:0.,f:0.,lx:0.,ly:0.,a:0},
        "contact"=>Step{dt:0.0167,s:0.,f:1.,lx:0.,ly:0.,a:0},
        "edits"=>Step{dt:0.,s:0.,f:0.,lx:0.,ly:if i==0{-0.24}else{0.},a:if i%2==0{2}else{1}},
        _=>{let q=next(&mut r);Step{dt:[0.,0.0083,0.0167,0.05,0.1][q as usize%5],s:signed(&mut r),f:signed(&mut r),lx:signed(&mut r)*0.3,ly:signed(&mut r)*0.3,a:q>>13&7}}
    }).collect()
}
fn digest(iter:impl Iterator<Item=u8>,pose:[f32;6])->u64{
    let mut h=0xcbf29ce484222325u64;
    for b in iter.chain(pose.into_iter().flat_map(|x|x.to_bits().to_le_bytes())){
        h^=u64::from(b);h=h.wrapping_mul(0x100000001b3);
    }h
}
struct ResultSample{cpu:u64,wall:u128,digest:u64,revision:u64}
#[inline(never)]fn baseline_run(fixture:&[u8],steps:&[Step])->ResultSample{
    let mut a=baseline::Game::new(41);a.replace_world(World::load(fixture).unwrap());
    let t=cpu();let w=Instant::now();for s in steps{a.step(s.dt,s.s,s.f,s.lx,s.ly,s.a);}
    black_box(&a);let wall=w.elapsed().as_nanos();let cpu=cpu()-t;
    let d=digest(a.world.mesh_blocks().iter().copied(),[a.position[0],a.position[1],a.position[2],a.yaw,a.pitch,baseline::vertical(&a)]);
    ResultSample{cpu,wall,digest:d,revision:a.world.revision()}
}
#[inline(never)]fn generic_run(fixture:&[u8],steps:&[Step])->ResultSample{
    let mut a=candidate::Game::new(41);a.replace_world(World::load(fixture).unwrap());
    let t=cpu();let w=Instant::now();for s in steps{a.step(s.dt,s.s,s.f,s.lx,s.ly,s.a);}
    black_box(&a);let wall=w.elapsed().as_nanos();let cpu=cpu()-t;
    let d=digest(a.world.mesh_blocks().iter().copied(),[a.position[0],a.position[1],a.position[2],a.yaw,a.pitch,candidate::vertical(&a)]);
    ResultSample{cpu,wall,digest:d,revision:a.world.revision()}
}
fn main(){
    let n=12000;let pairs=16;
    println!("case,candidate,pair,order,steps,base_cpu_ns,candidate_cpu_ns,base_wall_ns,candidate_wall_ns,digest,revision");
    for case in ["idle","contact","mixed","edits"]{
        let fixture=fixture(case);let steps=workload(case,n);
        for _ in [0]{
            let _=baseline_run(&fixture,&steps);let _=generic_run(&fixture,&steps);
            for p in 0..pairs{
                let (a,b,order)=if p%2==0{(baseline_run(&fixture,&steps),generic_run(&fixture,&steps),"AB")}
                    else{let b=generic_run(&fixture,&steps);(baseline_run(&fixture,&steps),b,"BA")};
                assert_eq!((a.digest,a.revision),(b.digest,b.revision),"benchmark oracle {case}");
                println!("{case},{},{p},{order},{n},{},{},{},{},{:016x},{}","generic_legacy",a.cpu,b.cpu,a.wall,b.wall,a.digest,a.revision);
            }
        }
    }
}
