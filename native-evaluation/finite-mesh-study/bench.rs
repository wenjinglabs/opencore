#![allow(dead_code)]
include!("modules.rs");
use candidate::FaceTable;
use fixtures::*;
use world::Vertex;
use std::{ffi::c_long,time::Instant,hint::black_box};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
fn digest(v:&[Vertex])->u64{let mut h=0xcbf29ce484222325u64;for v in v{for f in v.position.into_iter().chain(v.color){h^=u64::from(f.to_bits());h=h.wrapping_mul(0x100000001b3);}}h}
#[inline(never)]fn run(w:&mut slots::PlayableTypedWorld,t:&FaceTable<9>,out:&mut Vec<Vertex>,n:usize,fast:bool,edit:bool)->(u64,u128){
    let old=w.get(15,16,15).unwrap();let m=mats(w);let other=if old==m[7]{m[8]}else{m[7]};
    let c=cpu();let start=Instant::now();
    for i in 0..n{
        if edit{assert!(w.edit(15,16,15,if i%2==0{other}else{old}).unwrap());}
        if fast{assert!(t.build(w,out).unwrap())}else{typed_runtime::mesh_world_reference(w,out).unwrap()}
        black_box(out.as_slice());
    }
    (cpu()-c,start.elapsed().as_nanos())
}
fn main(){
    println!("case,pair,order,rebuilds,base_cpu_ns,fast_cpu_ns,base_wall_ns,fast_wall_ns,vertices,capacity,digest,table_bytes");
    for(kind,n,edit)in [("terrain",16,false),("finite_placed",16,false),("finite_edit",16,true),("empty",128,false),("solid",16,false),("checker",4,false),("sparse",32,false),("dense",8,false),("mixed",8,false),("boundary",16,false)]{
        let mut w=finite_world(41);fill(&mut w,if edit{"terrain"}else{kind},41);
        let t=FaceTable::<9>::new(&w).unwrap().unwrap();let initial=w.save().unwrap();
        let(mut a,mut b)=(Vec::new(),Vec::new());
        typed_runtime::mesh_world_reference(&w,&mut a).unwrap();assert!(t.build(&w,&mut b).unwrap());
        exact(&a,&b);assert_eq!(a.capacity(),b.capacity());
        let _=run(&mut w,&t,&mut a,n,false,edit);let _=run(&mut w,&t,&mut b,n,true,edit);
        assert_eq!(w.save().unwrap(),initial);exact(&a,&b);assert_eq!(a.capacity(),b.capacity());
        for pair in 0..18{
            let (x,y,order)=if pair%2==0{(run(&mut w,&t,&mut a,n,false,edit),run(&mut w,&t,&mut b,n,true,edit),"AB")}
                else{let y=run(&mut w,&t,&mut b,n,true,edit);(run(&mut w,&t,&mut a,n,false,edit),y,"BA")};
            exact(&a,&b);assert_eq!(a.capacity(),b.capacity());assert_eq!(w.save().unwrap(),initial);
            println!("{kind},{pair},{order},{n},{},{},{},{},{},{},{:016x},{}",x.0,y.0,x.1,y.1,a.len(),a.capacity(),digest(&a),t.backing_bytes());
        }
        if kind=="terrain"{let n=10_000;let start=cpu();for _ in 0..n{black_box(FaceTable::<9>::new(black_box(&w)).unwrap().unwrap());}eprintln!("table setup thread CPU ns/build={} (once activation)",(cpu()-start)/n);}
    }
}
