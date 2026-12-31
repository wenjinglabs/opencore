// SPDX-License-Identifier: Apache-2.0
#[path="../native/world.rs"]mod world;
#[path="../native/mesh.rs"]mod mesh;
mod ordered;
use std::{hint::black_box,time::Instant};
use world::{World,Vertex,WIDTH,HEIGHT,DEPTH};
use mesh::PackedVertex;
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(clock:i32,ts:*mut Timespec)->i32;}
fn cpu()->u128{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u128*1_000_000_000+t.nsec as u128}
fn random(s:&mut u32)->u32{*s^=*s<<13;*s^=*s>>17;*s^=*s<<5;*s}
fn scene(kind:usize,seed:u32)->World{
 let mut w=World::new(seed);let mut s=seed|1;
 if kind!=0{for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{
 let r=random(&mut s);let id=match kind{1=>0,2=>1+((x+y+z)%6)as u8,3=>if(x+y+z)%2==0{1+(r%6)as u8}else{0},
 4=>if r%16==0{1+((r>>8)%6)as u8}else{0},5=>if r%8!=0{1+((r>>8)%6)as u8}else{0},_=>unreachable!()};
 w.set(x,y,z,id);}}}}
 w
}
fn equal(a:&[Vertex],b:&[PackedVertex]){
 let colors=mesh::palette();assert_eq!(a.len(),b.len());
 for (a,b) in a.iter().zip(b){let [x,y,z,f]=b.data;
 assert!((6..42).contains(&f));
 assert_eq!(a.position.map(f32::to_bits),[f32::from(x),f32::from(y),f32::from(z)].map(f32::to_bits));
 assert_eq!(a.color.map(f32::to_bits),colors[f as usize].map(f32::to_bits));}
}
fn verify(){
 let(mut a,mut b)=(Vec::new(),Vec::new());let mut n=0u64;
 for kind in 0..6{for seed in [0,1,91,0x45a9_77c1,u32::MAX]{
 let mut w=scene(kind,seed);let mut s=seed|1;
 for i in 0..30 {if i>0{let r=random(&mut s);w.set((r%32)as i32,((r>>8)%24)as i32,((r>>16)%32)as i32,((r>>24)%7)as u8);}
 w.mesh(&mut a);ordered::build(&w,&mut b);equal(&a,&b);n+=a.len()as u64;
 assert_eq!(a.capacity(),b.capacity(),"capacity vertices except empty");}
 }}
 eprintln!("PASS 900 exact ordered geometry/color meshes {n} vertex bit tuples and capacity counts");
}
fn a(w:&World,n:usize,v:&mut Vec<Vertex>)->(u128,u128){
 let c=cpu();let t=Instant::now();for _ in 0..n{w.mesh(v);black_box(v.as_slice());}(t.elapsed().as_nanos(),cpu()-c)
}
fn b(w:&World,n:usize,v:&mut Vec<PackedVertex>)->(u128,u128){
 let c=cpu();let t=Instant::now();for _ in 0..n{ordered::build(w,v);black_box(v.as_slice());}(t.elapsed().as_nanos(),cpu()-c)
}
fn main(){
 verify();
 println!("scene,pair,order,a_wall_ns,b_wall_ns,a_cpu_ns,b_cpu_ns,reps,vertices,a_capacity_bytes,b_capacity_bytes");
 for k in 0..6 {let w=scene(k,0x45a977c1);let (mut va,mut vb)=(Vec::new(),Vec::new());
 w.mesh(&mut va);ordered::build(&w,&mut vb);equal(&va,&vb);
 let reps=if k==3||k==5{40}else{180};
 for p in 0..12{let(ta,tb)=if p%2==0{let x=a(&w,reps,&mut va);let y=b(&w,reps,&mut vb);(x,y)}
 else{let y=b(&w,reps,&mut vb);let x=a(&w,reps,&mut va);(x,y)};
 equal(&va,&vb);println!("{k},{p},{},{},{},{},{},{reps},{},{},{}",if p%2==0{"AB"}else{"BA"},ta.0,tb.0,ta.1,tb.1,va.len(),va.capacity()*24,vb.capacity()*4);}
 }
}
