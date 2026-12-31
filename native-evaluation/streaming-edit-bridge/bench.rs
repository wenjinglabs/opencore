// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
#[path="baseline_section.rs"]mod original_section;
use owner::{Key,Registry,Format,Limits as OwnerLimits,HOT_BYTES,codec::MAX_BYTES};
use section_play::{Session,Frame,ORIGINAL};
use std::{ffi::c_long,time::Instant,hint::black_box};
const CENTER:Key=Key{x:-1,z:-1};const START:[f32;3]=[15.5,1.01,13.5];const SEED:i32=2027;const ID:[u8;16]=[0x53;16];
const LIMIT:OwnerLimits=OwnerLimits{max_owned_payloads:19,max_owned_payload_bytes:18*HOT_BYTES+MAX_BYTES};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,t:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
fn hash_pose(p:([f32;3],f32,f32,f32),digest:&mut u64){for f in [p.0[0],p.0[1],p.0[2],p.1,p.2,p.3]{*digest^=u64::from(f.to_bits());*digest=digest.wrapping_mul(0x100000001b3)}}
fn hash_cell(raw:u16,digest:&mut u64){*digest^=u64::from(raw);*digest=digest.wrapping_mul(0x100000001b3)}
fn hash_entry(rev:u64,dirty:bool,digest:&mut u64){*digest^=rev;*digest=digest.wrapping_mul(0x100000001b3);*digest^=dirty as u64;*digest=digest.wrapping_mul(0x100000001b3)}
struct Sample{cpu:u64,wall:u128,digest:u64,edits:usize,backing:usize}
fn controls(i:usize)->(f32,f32,f32,f32,f32,bool){
    let dt=if i%7==0{0.016}else{0.008};
    let s=if i%180<90{0.19}else{-0.19};let f=if i%250<125{0.65}else{-0.65};
    let yaw=if i%200<100{0.004}else{-0.004};let pitch=if i%100<50{0.001}else{-0.001};(dt,s,f,yaw,pitch,i%113==0)
}
fn original<'r>(r:&'r Registry)->original_section::Session<'r,true>{
    let d=delta::Delta::new(generator::identity(r,SEED,ID).unwrap(),generator::saveable_limits(64).unwrap()).unwrap();
    let f=Frame::new(CENTER,1,0).unwrap();let source=generator::prepare(r,&d,None,f,1).unwrap();
    original_section::Session::load(r,original_section::Frame::new(CENTER,1,0).unwrap(),LIMIT,Format::Mcc1,&source.refs(),START).unwrap()
}
fn candidate<'r>(r:&'r Registry)->Session<'r,true>{Session::create(r,Frame::new(CENTER,1,0).unwrap(),LIMIT,generator::saveable_limits(64).unwrap(),SEED,ID,START).unwrap()}
#[inline(never)]fn a_sample(r:&Registry,case:&str,n:usize)->Sample{
    let mut s=original(r);s.step(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,0).unwrap();s.select(7).unwrap();
    // Same warmed two edit pulses (owner revisions included in both digests).
    if case!="movement"{assert!(s.step(0.,0.,0.,0.,0.,2).unwrap());assert!(s.step(0.,0.,0.,0.,0.,1).unwrap());}
    let start=cpu();let w=Instant::now();let mut edits=0;
    for i in 0..n{
        if case!="movement"{let action=if i%2==0{2}else{1};let got=if case=="edit_ray_only"{s.ray_only_for_bench(action)}else{s.step(0.,0.,0.,0.,0.,action)};edits+=usize::from(black_box(got.unwrap()));}
        else{let(dt,sx,f,x,y,j)=controls(i);assert!(!black_box(s.step(dt,sx,f,x,y,if j{4}else{0}).unwrap()));}
    }
    let cpu=cpu()-start;let wall=w.elapsed().as_nanos();let mut digest=0xcbf29ce484222325u64;hash_pose(s.pose(),&mut digest);
    for x in -2..=0{for z in -2..=0{let k=Key{x,z};for &raw in s.view(k).unwrap().cells{hash_cell(raw,&mut digest)}let e=s.entry(k).unwrap();hash_entry(e.stamp.revision,e.dirty,&mut digest);}}
    Sample{cpu,wall,digest,edits,backing:0}
}
#[inline(never)]fn b_sample(r:&Registry,case:&str,n:usize)->Sample{
    let mut s=candidate(r);s.movement(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,false).unwrap();s.select(7).unwrap();
    if case!="movement"{assert!(s.edit_ray(1,2).unwrap().is_some());assert!(s.edit_ray(2,1).unwrap().is_some());}
    let start=cpu();let w=Instant::now();let mut edits=0;
    for i in 0..n{
        if case!="movement"{edits+=usize::from(black_box(s.edit_ray(s.delta_revision(),if i%2==0{2}else{1}).unwrap()).is_some());}
        else{let(dt,sx,f,x,y,j)=controls(i);black_box(s.movement(dt,sx,f,x,y,j).unwrap());}
    }
    let cpu=cpu()-start;let wall=w.elapsed().as_nanos();let mut digest=0xcbf29ce484222325u64;hash_pose(s.pose(),&mut digest);
    for x in -2..=0{for z in -2..=0{let k=Key{x,z};for &raw in s.view(k).unwrap().cells{hash_cell(raw,&mut digest)}let e=s.entry(k).unwrap();hash_entry(e.stamp.revision,e.dirty,&mut digest);}}
    s.verify_resident().unwrap();assert!(s.delta_entries().is_empty());assert_eq!(s.delta_revision(),if case!="movement"{3+n as u64}else{1});
    Sample{cpu,wall,digest,edits,backing:s.delta_backing()}
}
fn prove_exact_replay(r:&Registry){
    let(mut a,mut b)=(original(r),candidate(r));
    a.step(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,0).unwrap();b.movement(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,false).unwrap();a.select(7).unwrap();b.select(7).unwrap();
    let same_pose=|a:&original_section::Session<'_,true>,b:&Session<'_,true>|{
        let(p,y,q,v)=a.pose();let(x,t,z,w)=b.pose();assert_eq!([p[0],p[1],p[2],y,q,v].map(f32::to_bits),[x[0],x[1],x[2],t,z,w].map(f32::to_bits));
    };
    // Exact every pulse, and every section on a deterministic 64-pulse stride.
    for i in 0..100_000{
        if i<20_000{let action=if i%2==0{2}else{1};assert!(a.step(0.,0.,0.,0.,0.,action).unwrap());assert!(b.edit_ray(b.delta_revision(),action).unwrap().is_some());}
        else{let(dt,s,f,x,y,j)=controls(i);assert!(!a.step(dt,s,f,x,y,if j{4}else{0}).unwrap());b.movement(dt,s,f,x,y,j).unwrap();}
        same_pose(&a,&b);
        if i%64==0{for x in -2..=0{for z in -2..=0{let k=Key{x,z};assert_eq!(a.view(k).unwrap().cells,b.view(k).unwrap().cells);let aa=a.entry(k).unwrap();let bb=b.entry(k).unwrap();assert_eq!((aa.dirty,aa.stamp.revision),(bb.dirty,bb.stamp.revision));}}b.verify_resident().unwrap();}
    }
    eprintln!("PASS exact 100000 actual Game controller steps including 20000 ray edits, exact pose every pulse and all resident cells/revisions every64");
}
fn main(){
    let r=Registry::new(&ORIGINAL).unwrap();prove_exact_replay(&r);
    println!("case,pair,order,steps,a_cpu_ns,b_cpu_ns,a_wall_ns,b_wall_ns,edits,delta_backing,digest");
    for(case,n)in [("movement",50_000),("edit_legacy_step",20_000),("edit_ray_only",20_000)]{
        let a=a_sample(&r,case,n);let b=b_sample(&r,case,n);assert_eq!(a.digest,b.digest);assert_eq!(a.edits,b.edits);
        for i in 0..16{
            let(a,b,order)=if i%2==0{(a_sample(&r,case,n),b_sample(&r,case,n),"AB")}else{let b=b_sample(&r,case,n);(a_sample(&r,case,n),b,"BA")};
            assert_eq!(a.digest,b.digest);assert_eq!(a.edits,b.edits);assert_eq!(b.edits,if case!="movement"{n}else{0});
            println!("{case},{i},{order},{n},{},{},{},{},{},{},{:016x}",a.cpu,b.cpu,a.wall,b.wall,b.edits,b.backing,b.digest);
        }
    }
}
