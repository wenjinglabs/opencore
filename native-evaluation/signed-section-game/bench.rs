// SPDX-License-Identifier: Apache-2.0
#[path="../section-payload-owner/owner.rs"]mod owner;
#[path="../voxel-opt/native/world.rs"]pub mod world;
mod controller;mod section_play;mod fixtures;
mod baseline{include!(env!("SIGNED_GAME_BASELINE"));pub fn vertical(g:&Game)->f32{g.vertical}}
use owner::{Key,Limits,Format,HOT_BYTES,codec::MAX_BYTES};
use section_play::{Session,Frame,ORIGINAL};
use world::{World,WIDTH,HEIGHT,DEPTH};
use fixtures::{registry,inputs,refs};
use std::{ffi::c_long,time::Instant,hint::black_box};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
#[derive(Clone,Copy)]struct Step{dt:f32,s:f32,f:f32,lx:f32,ly:f32,a:u32}
fn next(r:&mut u32)->u32{*r^=*r<<13;*r^=*r>>17;*r^=*r<<5;*r}
fn signed(r:&mut u32)->f32{(next(r)%4097)as f32/2048.-1.}
fn shape(case:&str,x:i32,y:i32,z:i32)->usize{
    if y==0{return 3}
    match case{
        "contact" if z==15&&(12..=20).contains(&x)&&(1..=6).contains(&y)=>3,
        "mixed" if (x==10||x==22||z==10||z==22)&&(10..=22).contains(&x)&&(10..=22).contains(&z)&&(1..=6).contains(&y)=>3,
        "edits" if x==16&&z==13&&y==2=>3,
        _=>0
    }
}
fn fixed(case:&str)->Vec<u8>{
    let mut w=World::new(41);for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{
        w.set(x,y,z,shape(case,x,y,z)as u8);
    }}}w.save()
}
fn workload(case:&str,n:usize)->Vec<Step>{
    let mut r=0xa9e4_5d23;
    (0..n).map(|i|match case{
        "idle"=>Step{dt:0.0167,s:0.,f:0.,lx:0.,ly:0.,a:0},
        "contact"=>Step{dt:0.0167,s:0.,f:1.,lx:0.,ly:0.,a:0},
        "edits"=>Step{dt:0.,s:0.,f:0.,lx:0.,ly:if i==0{-0.24}else{0.},a:if i%2==0{2}else{1}},
        _=>{let q=next(&mut r);Step{dt:[0.,0.0083,0.0167,0.05,0.1][q as usize%5],s:signed(&mut r),f:signed(&mut r),lx:signed(&mut r)*0.3,ly:signed(&mut r)*0.3,a:q&4}}
    }).collect()
}
fn digest(iter:impl Iterator<Item=u8>,pose:([f32;3],f32,f32,f32))->u64{
    let mut h=0xcbf29ce484222325u64;
    let p=[pose.0[0],pose.0[1],pose.0[2],pose.1,pose.2,pose.3];
    for b in iter.chain(p.into_iter().flat_map(|x|x.to_bits().to_le_bytes())){
        h^=u64::from(b);h=h.wrapping_mul(0x100000001b3);
    }h
}
struct Sample{cpu:u64,wall:u128,digest:u64,edits:u64}
#[inline(never)]fn base_run(fixture:&[u8],steps:&[Step])->Sample{
    let mut a=baseline::Game::new(41);a.replace_world(World::load(fixture).unwrap());
    let t=cpu();let w=Instant::now();for s in steps{a.step(s.dt,s.s,s.f,s.lx,s.ly,s.a);}
    black_box(&a);let wall=w.elapsed().as_nanos();let cpu=cpu()-t;
    let hash=digest(a.world.mesh_blocks()[..32*32*16].iter().copied(),(a.position,a.yaw,a.pitch,baseline::vertical(&a)));
    Sample{cpu,wall,digest:hash,edits:a.world.revision()-1}
}
#[inline(never)]fn finite_run(fixture:&[u8],steps:&[Step])->Sample{
    let mut a=controller::Game::new(41);a.replace_world(World::load(fixture).unwrap());
    let t=cpu();let w=Instant::now();for s in steps{a.step(s.dt,s.s,s.f,s.lx,s.ly,s.a);}
    black_box(&a);let wall=w.elapsed().as_nanos();let cpu=cpu()-t;
    let hash=digest(a.world.mesh_blocks()[..32*32*16].iter().copied(),(a.position,a.yaw,a.pitch,a.vertical_velocity()));
    Sample{cpu,wall,digest:hash,edits:a.world.revision()-1}
}
#[inline(never)]fn section_run(reg:&owner::Registry,frame:Frame,source:&[(Key,Vec<u8>)],steps:&[Step])->Sample{
    let limits=Limits{max_owned_payloads:19,max_owned_payload_bytes:18*HOT_BYTES+MAX_BYTES};
    let mut a=Session::<true>::load(reg,frame,limits,Format::Mcc1,&refs(source),[16.5,1.01,16.5]).unwrap();
    let t=cpu();let w=Instant::now();for s in steps{black_box(a.step(s.dt,s.s,s.f,s.lx,s.ly,s.a).unwrap());}
    black_box(&a);let wall=w.elapsed().as_nanos();let cpu=cpu()-t;
    let raw:[u16;8]=std::array::from_fn(|i|reg.parse_line(ORIGINAL[i]).unwrap().raw());
    let hash=digest((0..32*32*16).map(|i|{
        let c=[(i%32)as i32,(i/1024)as i32,((i/32)%32)as i32];
        let(k,ix)=frame.locate(c).unwrap();let v=a.view(k).unwrap().cells[ix];
        raw.iter().position(|&r|r==v).unwrap() as u8
    }),a.pose());
    let mut edits=0;
    for x in -1..=1{for z in -1..=1{edits+=a.entry(Key{x,z}).unwrap().stamp.revision;}}
    assert!(a.clear_body());
    Sample{cpu,wall,digest:hash,edits}
}
fn main(){
    let n=12000;let pairs=16;let reg=registry();let frame=Frame::new(Key{x:0,z:0},1,0).unwrap();
    println!("case,candidate,pair,order,steps,base_cpu_ns,new_cpu_ns,base_wall_ns,new_wall_ns,digest,edits");
    for case in ["idle","contact","mixed","edits"]{
        let fixture=fixed(case);let source=inputs(&reg,None,frame,1,Format::Mcc1,|x,y,z|shape(case,x,y,z));let steps=workload(case,n);
        for kind in ["finite","section"]{
            let run=||if kind=="finite"{finite_run(&fixture,&steps)}else{section_run(&reg,frame,&source,&steps)};
            let _=base_run(&fixture,&steps);let _=run();
            for p in 0..pairs{
                let (a,b,order)=if p%2==0{(base_run(&fixture,&steps),run(),"AB")}
                    else{let b=run();(base_run(&fixture,&steps),b,"BA")};
                assert_eq!((a.digest,a.edits),(b.digest,b.edits),"paired exact common region and pose {case} {kind}");
                println!("{case},{kind},{p},{order},{n},{},{},{},{},{:016x},{}",a.cpu,b.cpu,a.wall,b.wall,a.digest,a.edits);
            }
        }
    }
    let source=inputs(&reg,None,frame,1,Format::Mcc1,|x,y,z|shape("mixed",x,y,z));
    let session=Session::<true>::load(&reg,frame,Limits{max_owned_payloads:19,max_owned_payload_bytes:18*HOT_BYTES+MAX_BYTES},Format::Mcc1,&refs(&source),[16.5,1.01,16.5]).unwrap();
    let m=session.memory();eprintln!("legacy cells={} B, legacy Game inline={} B, generalized finite Game inline={} B, section Session inline={} B, radius1 resident {} cells/{} B, metadata backing {} B, conservative owner peak {} B, caller source {} B outside owner",32*24*32,size_of::<baseline::Game>(),size_of::<controller::Game>(),size_of::<Session<true>>(),m.resident_count*4096,m.resident_payload_bytes,m.metadata_backing_bytes,m.peak_reserved_payload_bytes,source.iter().map(|p|p.1.len()).sum::<usize>());
}
