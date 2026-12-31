// SPDX-License-Identifier: Apache-2.0
#[path="../section-payload-owner/owner.rs"]mod owner;
#[path="../voxel-opt/native/world.rs"]pub mod world;
mod controller;mod section_play;mod fixtures;
use owner::{Key,Limits,Format,HOT_BYTES,codec::MAX_BYTES};
use section_play::{Session,Frame,LookupCache,NoCache,CellCache16,MoveMode,Access};
use fixtures::{registry,inputs,refs};
use std::{ffi::c_long,time::Instant,hint::black_box};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
const LIMITS:Limits=Limits{max_owned_payloads:19,max_owned_payload_bytes:18*HOT_BYTES+MAX_BYTES};
#[derive(Clone,Copy)]struct Step{dt:f32,s:f32,f:f32,lx:f32,ly:f32,a:u32}
fn next(r:&mut u32)->u32{*r^=*r<<13;*r^=*r>>17;*r^=*r<<5;*r}
fn signed(r:&mut u32)->f32{(next(r)%4097)as f32/2048.-1.}
fn shape(case:&str,x:i32,y:i32,z:i32)->usize{
    if y==0{return 3}
    match case{
        "contact" if z==15&&(12..=20).contains(&x)&&(1..=6).contains(&y)=>3,
        "mixed" if (x==10||x==22||z==10||z==22)&&(10..=22).contains(&x)&&(10..=22).contains(&z)&&(1..=6).contains(&y)=>3,
        "edits" if x==16&&z==13&&y==2=>3,
        "random_reads"|"cold_sweep" if ((x.wrapping_mul(31)^z.wrapping_mul(7)^y)&15)==0=>8, // known unsupported
        "random_reads"|"cold_sweep" if ((x.wrapping_mul(7)^z.wrapping_mul(11)^y)&7)==0=>7,
        _=>0
    }
}
fn workload(case:&str,n:usize)->Vec<Step>{
    let mut r=0xa9e4_5d23;
    (0..n).map(|i|match case{
        "idle"=>Step{dt:0.0167,s:0.,f:0.,lx:0.,ly:0.,a:0},
        "contact"=>Step{dt:0.0167,s:0.,f:1.,lx:0.,ly:0.,a:0},
        "seam"=>Step{dt:0.0167,s:0.,f:if (i/40)%2==0{1.}else{-1.},lx:0.,ly:0.,a:0},
        "edits"=>Step{dt:0.,s:0.,f:0.,lx:0.,ly:if i==0{-0.24}else{0.},a:if i%2==0{2}else{1}},
        _=>{let q=next(&mut r);Step{dt:[0.,0.0083,0.0167,0.05,0.1][q as usize%5],s:signed(&mut r),f:signed(&mut r),lx:signed(&mut r)*0.3,ly:signed(&mut r)*0.3,a:q&4}}
    }).collect()
}
fn digest<C:LookupCache>(session:&Session<'_,true,C>)->(u64,u64){
    let mut h=0xcbf29ce484222325u64;let mut edits=0u64;
    let mut update=|b:u8|{h^=u64::from(b);h=h.wrapping_mul(0x100000001b3);};
    for key in fixtures::incoming_keys(None,session.frame(),1){
        for b in key.x.to_le_bytes().into_iter().chain(key.z.to_le_bytes()){update(b);}
        for id in session.view(key).unwrap().cells{for b in id.to_le_bytes(){update(b);}}
        edits+=session.entry(key).unwrap().stamp.revision;
    }
    let (p,yaw,pitch,vertical)=session.pose();
    for f in [p[0],p[1],p[2],yaw,pitch,vertical]{for b in f.to_bits().to_le_bytes(){update(b);}}
    (h,edits)
}
struct Sample{cpu:u64,wall:u128,digest:u64,edits:u64}
#[inline(never)]fn step_run<C:LookupCache>(reg:&owner::Registry,frame:Frame,source:&[(Key,Vec<u8>)],case:&str,steps:&[Step])->Sample{
    let p=if case=="seam"{[15.5,1.01,8.5]}else{[16.5,1.01,16.5]};
    let mut a=Session::<true,C>::load(reg,frame,LIMITS,Format::Mcc1,&refs(source),p).unwrap();
    if case=="seam"{a.step(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,0).unwrap();}
    let t=cpu();let w=Instant::now();for s in steps{black_box(a.step(s.dt,s.s,s.f,s.lx,s.ly,s.a).unwrap());}
    black_box(&a);let wall=w.elapsed().as_nanos();let cpu=cpu()-t;
    assert!(a.clear_body());let (digest,edits)=digest(&a);Sample{cpu,wall,digest,edits}
}
fn queries(case:&str)->Vec<[i32;3]>{
    let mut v=Vec::new();let mut r=0x91e1_771b;
    if case=="cold_sweep"{
        for y in 0..16{for z in -16..32{for x in -16..32{v.push([x,y,z]);}}}
    }else{
        for _ in 0..50000{v.push([(next(&mut r)%60)as i32-22,(next(&mut r)%20)as i32-2,(next(&mut r)%60)as i32-22]);}
    }v
}
#[inline(never)]fn read_run<C:LookupCache>(reg:&owner::Registry,frame:Frame,source:&[(Key,Vec<u8>)],queries:&[[i32;3]])->Sample{
    let a=Session::<true,C>::load(reg,frame,LIMITS,Format::Mcc1,&refs(source),[16.5,1.01,16.5]).unwrap();
    let mut digest=0xcbf29ce484222325u64;
    let t=cpu();let w=Instant::now();
    for &c in queries{
        let v=match a.access(black_box(c)){Access::Air=>0,Access::Solid=>1,Access::Missing=>2,Access::Unsupported=>3,Access::Outside=>4};
        digest^=v;digest=digest.wrapping_mul(0x100000001b3);
    }black_box(digest);let wall=w.elapsed().as_nanos();let cpu=cpu()-t;Sample{cpu,wall,digest,edits:0}
}
#[inline(never)]fn teleport_run<C:LookupCache>(reg:&owner::Registry,fa:Frame,fb:Frame,sa:&[(Key,Vec<u8>)],sb:&[(Key,Vec<u8>)],n:usize)->Sample{
    let ra=refs(sa);let rb=refs(sb);
    let mut a=Session::<true,C>::load(reg,fa,LIMITS,Format::Mcc1,&ra,[8.5,1.01,8.5]).unwrap();
    let t=cpu();let w=Instant::now();
    for i in 0..n{
        let(f,r)=if i%2==0{(fb,&rb)}else{(fa,&ra)};
        a.move_window(f.center(),MoveMode::Teleport([8.5,1.01,8.5]),Format::Mcc1,r).unwrap();
        black_box(a.step(0.0167,0.,0.,0.,0.,0).unwrap());
    }black_box(&a);let wall=w.elapsed().as_nanos();let cpu=cpu()-t;
    assert!(a.clear_body());let(digest,edits)=digest(&a);Sample{cpu,wall,digest,edits}
}
fn compare<F:Fn()->Sample,G:Fn()->Sample>(case:&str,n:usize,a:F,b:G){
    let _=a();let _=b();
    for p in 0..16{
        let(x,y,order)=if p%2==0{(a(),b(),"AB")}else{let y=b();(a(),y,"BA")};
        assert_eq!((x.digest,x.edits),(y.digest,y.edits),"cache exact paired {case}");
        println!("{case},{p},{order},{n},{},{},{},{},{:016x},{}",x.cpu,y.cpu,x.wall,y.wall,x.digest,x.edits);
    }
}
fn main(){
    let reg=registry();let frame=Frame::new(Key{x:0,z:0},1,0).unwrap();
    println!("case,pair,order,ops,direct_cpu_ns,cache_cpu_ns,direct_wall_ns,cache_wall_ns,digest,edits");
    for case in ["idle","contact","mixed","seam","edits"]{
        let source=inputs(&reg,None,frame,1,Format::Mcc1,|x,y,z|shape(case,x,y,z));
        let steps=workload(case,12000);
        compare(case,steps.len(),||step_run::<NoCache>(&reg,frame,&source,case,&steps),||step_run::<CellCache16>(&reg,frame,&source,case,&steps));
    }
    for case in ["random_reads","cold_sweep"]{
        let source=inputs(&reg,None,frame,1,Format::Mcc1,|x,y,z|if (15..=17).contains(&x)&&(15..=17).contains(&z)&&y>=1{0}else{shape(case,x,y,z)});
        let q=queries(case);
        compare(case,q.len(),||read_run::<NoCache>(&reg,frame,&source,&q),||read_run::<CellCache16>(&reg,frame,&source,&q));
    }
    let b=Frame::new(Key{x:5,z:-5},1,0).unwrap();
    let sa=inputs(&reg,None,frame,1,Format::Mcc1,|x,y,z|shape("idle",x,y,z));
    let sb=inputs(&reg,None,b,1,Format::Mcc1,|x,y,z|if y==0{4}else{shape("idle",x,y,z)});
    compare("teleport",12,||teleport_run::<NoCache>(&reg,frame,b,&sa,&sb,12),||teleport_run::<CellCache16>(&reg,frame,b,&sa,&sb,12));
    eprintln!("direct Session {}B, cached Session {}B, CellCache16 {}B; no retained payload copy",size_of::<Session<true,NoCache>>(),size_of::<Session<true,CellCache16>>(),size_of::<CellCache16>());
}
