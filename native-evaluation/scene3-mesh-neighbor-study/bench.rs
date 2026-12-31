// SPDX-License-Identifier: Apache-2.0
//! CPU mesh-only on actual validated 3D owner + frozen authored generator.
#![allow(dead_code)]
extern crate self as streaming_world_delta_store;
mod owner;mod adapter;mod controller;mod original;mod delta;mod generator;mod digest;mod world;mod materials{include!("materials.rs");}mod mesh3;mod fixtures;mod reference;mod terrain{include!("terrain-pinned.rs");}
use owner::{Frame,Shape,PayloadOwner};use mesh3::{Palette,Signature,Path,Stats,MAX_SECTION_VERTICES};use world::Vertex;
use std::{hint::black_box,time::Instant,ffi::c_long};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
fn build(o:&PayloadOwner<'_>,p:&Palette,s:&Signature,v:&mut Vec<Vertex>,limit:usize,arm:usize)->Result<Stats,mesh3::Error>{match arm{0=>mesh3::build_original(o,p,s,v,limit,Path::Indexed),1=>mesh3::build_direct(o,p,s,v,limit,Path::Indexed),2=>mesh3::build(o,p,s,v,limit,Path::Indexed),_=>unreachable!()}}
#[inline(never)]fn sample(o:&PayloadOwner<'_>,p:&Palette,s:&[Signature],v:&mut Vec<Vertex>,limit:usize,arm:usize,n:usize)->(u64,u128){
 let t=cpu();let w=Instant::now();for _ in 0..n{for sig in s{let r=build(o,p,black_box(sig),v,limit,black_box(arm)).unwrap();black_box(r);black_box(v.as_slice());}}(cpu()-t,w.elapsed().as_nanos())
}
fn digest(mut h:u64,vs:&[Vertex])->u64{for v in vs{for x in v.position.into_iter().chain(v.color){h^=u64::from(x.to_bits());h=h.wrapping_mul(0x100000001b3)}}h}
fn main(){let verify_only=std::env::args().nth(1).as_deref()==Some("verify");let r=fixtures::registry(false);let p=Palette::new(&r).unwrap();let foreign=fixtures::registry(true);let fp=Palette::new(&foreign).unwrap();let mut nverify=0usize;let mut vertex_verify=0usize;let mut reject=0;
 let orders=[[0,1,2],[2,1,0],[1,0,2],[2,0,1],[0,2,1],[1,2,0]];
 println!("case,triplet,order,arm,builds,cpu_ns,wall_ns,vertices_per_pass,capacity_bytes,known_faces,deferred_faces,unsupported,digest");
 for(case,x,y,z,n,limit)in [("terrain",-1,-2,-1,16,16384),("far",1874999,62,-1874999,16,16384),("terrain-edit",-1,-2,-1,16,16384),("homogeneous",0,-1,0,16,MAX_SECTION_VERTICES),("diverse-opaque",0,-1,0,12,MAX_SECTION_VERTICES),("dense",0,-1,0,6,MAX_SECTION_VERTICES),("checker",0,-1,0,3,MAX_SECTION_VERTICES),("sparse",0,-1,0,16,MAX_SECTION_VERTICES),("empty",0,-1,0,24,MAX_SECTION_VERTICES),("unknown",0,-1,0,16,MAX_SECTION_VERTICES),("vertical",-1874999,-64,1874999,12,MAX_SECTION_VERTICES)]{
  let f=Frame::new(Shape::new(1,2).unwrap(),x,z,y).unwrap();let mut o=fixtures::load(&r,f,|x,y,z|match case{"terrain"|"far"|"terrain-edit"=>terrain::terrain_material(41,x,y,z)as usize,"homogeneous"=>3,"diverse-opaque"=>fixtures::shape("solid",41,x,y,z),"unknown"=>fixtures::shape("unsupported",41,x,y,z),_=>fixtures::shape(case,41,x,y,z)});
  if case=="terrain-edit"{
   let k=f.keys().next().unwrap();let old=mesh3::signature(&o,&p,k).unwrap();let raw=r.parse_line(materials::ORIGINAL[0]).unwrap().raw();let idx={let v=o.view(k).unwrap();(0..4096).find(|&i|i/256==15&&v.cells[i]==raw).expect("known seam air")};let s=o.entry(k).unwrap();let b=o.bound_line(materials::ORIGINAL[7]).unwrap();o.edit(s,idx,raw,b).unwrap();
   for arm in 0..3{let mut tmp=Vec::new();assert_eq!(build(&o,&p,&old,&mut tmp,limit,arm),Err(mesh3::Error::Stale));assert!(tmp.is_empty());reject+=1}
  }
  let sigs:Vec<_>=f.keys().map(|k|mesh3::signature(&o,&p,k).unwrap()).collect();let mut v=[Vec::new(),Vec::new(),Vec::new()];let mut total=Stats::default();let mut vertices=0;let mut h=0xcbf29ce484222325u64;
  for sig in &sigs{
   let a=build(&o,&p,sig,&mut v[0],limit,0).unwrap();total.add(a).unwrap();vertices+=v[0].len();h=digest(h,&v[0]);
   let mut oracle=Vec::new();let scalar=mesh3::build(&o,&p,sig,&mut oracle,limit,Path::Scalar).unwrap();assert_eq!(a,scalar);reference::exact(&v[0],&oracle);
   for arm in 1..3{let b=build(&o,&p,sig,&mut v[arm],limit,arm).unwrap();assert_eq!(a,b);reference::exact(&v[0],&v[arm]);assert_eq!(v[0].capacity(),v[arm].capacity());nverify+=1;vertex_verify+=v[arm].len()}
   // Every preflight refusal and just-one-quad-below bound, exact empty on failure.
   if a.known_faces>0{for arm in 0..3{let mut tmp=Vec::new();assert_eq!(build(&o,&p,sig,&mut tmp,(a.known_faces as usize*6)-1,arm),Err(mesh3::Error::Limit));assert!(tmp.is_empty());reject+=1}}
   for arm in 0..3{let mut tmp=Vec::new();assert_eq!(build(&o,&fp,sig,&mut tmp,limit,arm),Err(mesh3::Error::Policy));assert!(tmp.is_empty());reject+=1}
  }
  if case=="terrain"{assert_eq!((total.known_faces,total.deferred_faces),(6106,5030));}
  if verify_only{continue}
  for arm in 0..3{let _=sample(&o,&p,&sigs,&mut v[arm],limit,arm,n);}
  for i in 0..12{let order=orders[i%6];let mut t=[(0u64,0u128);3];for a in order{t[a]=sample(&o,&p,&sigs,&mut v[a],limit,a,n);}reference::exact(&v[0],&v[1]);reference::exact(&v[0],&v[2]);assert_eq!(v[0].capacity(),v[1].capacity());assert_eq!(v[0].capacity(),v[2].capacity());let label=order.map(|a|["A","B","C"][a]).join("");for (a,(c,w))in t.into_iter().enumerate(){println!("{case},{i},{label},{},{},{c},{w},{vertices},{},{},{},{},{h:016x}",["A","B","C"][a],n*sigs.len(),v[a].capacity()*24,total.known_faces,total.deferred_faces,total.unsupported_cells);}}
 }
 eprintln!("PASS {nverify} exact candidate/reference ordered builds / {vertex_verify} exact vertices, {reject} stale/policy/limit refusal paths, actual authored terrain known/deferred counts, all capacities equal");
}
