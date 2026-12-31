// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
use candidate::FaceTable;
use fixtures::{Temp,fill,materials};
use world::Vertex;
use std::{path::Path,ffi::c_long,time::Instant,hint::black_box};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
fn digest(v:&[Vertex])->u64{
    let mut h=0xcbf29ce484222325u64;
    for vert in v{for f in vert.position.into_iter().chain(vert.color){
        h^=u64::from(f.to_bits());h=h.wrapping_mul(0x100000001b3);
    }}h
}
struct Sample{cpu:u64,wall:u128,hash:u64,len:usize,cap:usize}
#[inline(never)]fn run(a:&mut typed_runtime::Active,table:&FaceTable,out:&mut Vec<Vertex>,n:usize,fast:bool,editing:bool)->Sample{
    let old=a.game.world.get(15,9,15).unwrap();let m=materials(a);
    let other=if old==m[7]{m[0]}else{m[7]};
    if editing{assert_eq!(n%2,0);}
    let t=cpu();let w=Instant::now();
    for i in 0..n{
        if editing{assert!(a.game.world.edit(15,9,15,if i%2==0{other}else{old}).unwrap());}
        if fast{assert!(table.build(&a.game.world,out).unwrap());}else{a.mesh_reference(out).unwrap();}
        black_box(&out[..]);
    }
    let wall=w.elapsed().as_nanos();let cpu=cpu()-t;
    Sample{cpu,wall,hash:digest(out),len:out.len(),cap:out.capacity()}
}
fn main(){
    let root=std::env::args().nth(1).unwrap();let root=Path::new(&root);
    println!("case,pair,order,rebuilds,base_cpu_ns,fast_cpu_ns,base_wall_ns,fast_wall_ns,vertices,capacity,digest,table_bytes");
    for (case,n,editing) in [("terrain",16,false),("empty",128,false),("solid",16,false),("checker",4,false),("sparse",32,false),("dense",8,false),("mixed",8,false),("boundary",16,false),("edit_terrain",16,true)]{
        let temp=Temp::new(root);let mut a=temp.active(41);fill(&mut a,if editing{"terrain"}else{case},41);
        let t=FaceTable::new(&a.game.world).unwrap().unwrap();
        let mut base=Vec::new();let mut fast=Vec::new();a.mesh_reference(&mut base).unwrap();assert!(t.build(&a.game.world,&mut fast).unwrap());
        assert_eq!(digest(&base),digest(&fast));assert_eq!(base.capacity(),fast.capacity());
        let initial=a.game.world.save().unwrap();
        // Warm both exact paths and capacities. Both edit routes restore
        // the initial cell after every even batch; no save/IO in timed loops.
        let _=run(&mut a,&t,&mut base,n,false,editing);let _=run(&mut a,&t,&mut fast,n,true,editing);
        assert_eq!(a.game.world.save().unwrap(),initial);
        for pair in 0..16{
            let (x,y,order)=if pair%2==0{
                (run(&mut a,&t,&mut base,n,false,editing),run(&mut a,&t,&mut fast,n,true,editing),"AB")
            }else{
                let y=run(&mut a,&t,&mut fast,n,true,editing);(run(&mut a,&t,&mut base,n,false,editing),y,"BA")
            };
            assert_eq!((x.hash,x.len,x.cap),(y.hash,y.len,y.cap),"mesh oracle {case}");
            assert_eq!(a.game.world.save().unwrap(),initial);
            println!("{case},{pair},{order},{n},{},{},{},{},{},{},{:016x},{}",x.cpu,y.cpu,x.wall,y.wall,x.len,x.cap,x.hash,t.backing_bytes());
        }
        if case=="terrain"{
            let n=10_000;let start=cpu();
            for _ in 0..n{black_box(FaceTable::new(black_box(&a.game.world)).unwrap().unwrap());}
            eprintln!("table_setup thread CPU ns/build={} (separate, once per activation)",(cpu()-start)/n);
        }
    }
}
