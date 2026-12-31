// SPDX-License-Identifier: Apache-2.0
//! Fixed before held-out timing. Real checked owner and frozen authored terrain.
#![allow(dead_code)]
extern crate self as streaming_world_delta_store;
mod owner;mod adapter;mod controller;mod original;mod delta;mod generator;mod digest;mod world;mod materials{include!("materials.rs");}mod mesh3;mod fixtures;mod reference;mod terrain{include!("terrain-pinned.rs");}
use owner::{Frame,Shape,PayloadOwner};use mesh3::{Palette,Signature,Path,Stats,MAX_SECTION_VERTICES};use world::Vertex;use std::{hint::black_box,time::Instant,ffi::c_long};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
fn build(o:&PayloadOwner<'_>,p:&Palette,s:&Signature,v:&mut Vec<Vertex>,limit:usize,arm:usize)->Result<Stats,mesh3::Error>{match arm{0=>mesh3::build_original(o,p,s,v,limit,Path::Indexed),1=>mesh3::build(o,p,s,v,limit,Path::Indexed),2=>mesh3::build_adaptive(o,p,s,v,limit,Path::Indexed),_=>unreachable!()}}
#[inline(never)]fn sample(o:&PayloadOwner<'_>,p:&Palette,s:&[Signature],v:&mut Vec<Vertex>,limit:usize,arm:usize,n:usize)->(u64,u128){let t=cpu();let w=Instant::now();for _ in 0..n{for sig in s{black_box(build(o,p,black_box(sig),v,limit,black_box(arm)).unwrap());black_box(v.as_slice());}}(cpu()-t,w.elapsed().as_nanos())}
fn digest(mut h:u64,vs:&[Vertex])->u64{for v in vs{for x in v.position.into_iter().chain(v.color){h^=u64::from(x.to_bits());h=h.wrapping_mul(0x100000001b3)}}h}
// Independent explicit coordinate list, classify via canonical bound IDs.
// Count examined centers and conservative max reads for those opaque centers;
// actual equality chain may short-circuit before all six loads.
fn oracle(c:&[u16;4096],ids:&[u16;10])->(bool,usize,usize,usize,usize,bool){let(mut centers,mut opaque,mut same)=(0,0,0);for y in [2usize,6,10,14]{for z in [2usize,6,10,14]{for x in [2usize,6,10,14]{if ((x+y+z-6)/4)%2!=0{continue}let index=|x,y,z|y*256+z*16+x;let v=c[index(x,y,z)];centers+=1;if v==ids[0]{continue}if !ids[1..8].contains(&v){return(false,centers,opaque,same,centers+6*opaque,true)}opaque+=1;if [(x+1,y,z),(x-1,y,z),(x,y+1,z),(x,y-1,z),(x,y,z+1),(x,y,z-1)].iter().all(|&(x,y,z)|c[index(x,y,z)]==v){same+=1;}}}}
 (opaque>=24&&same>=16,centers,opaque,same,centers+6*opaque,false)}
fn cross_cell(x:i32,y:i32,z:i32)->bool{let(x,y,z)=(x.rem_euclid(16),y.rem_euclid(16),z.rem_euclid(16));for yy in [2,6,10,14]{for zz in [2,6,10,14]{for xx in [2,6,10,14]{if ((xx+yy+zz-6)/4)%2==0&&(x-xx).abs()+(y-yy).abs()+(z-zz).abs()<=1{return true}}}}false}
fn main(){let verify_only=std::env::args().nth(1).as_deref()==Some("verify");let r=fixtures::registry(false);let p=Palette::new(&r).unwrap();let ids=fixtures::ids(&r);let foreign=fixtures::registry(true);let fp=Palette::new(&foreign).unwrap();let mut nverify=0usize;let mut vertex_verify=0usize;let mut rejects=0usize;let mut choices=0usize;
 let orders=[[0,1,2],[2,1,0],[1,0,2],[2,0,1],[0,2,1],[1,2,0]];
 println!("case,triplet,order,arm,builds,cpu_ns,wall_ns,vertices_per_pass,capacity_bytes,known_faces,deferred_faces,unsupported,digest,h_selected_sections,h_centers_examined,h_opaque,h_same,h_raw_read_ceiling,h_vetoed_sections");
 for(case,seed,x,y,z,n,limit)in [("terrain-near",173,-3,-2,-3,32,16384),("terrain-far",239,1874997,62,-1874997,32,16384),("terrain-shift",0xA57,-1874998,-63,1874996,32,16384),("terrain-edit",271,-5,-2,-3,32,16384),
 ("homogeneous",17,0,-1,0,16,MAX_SECTION_VERTICES),("diverse-opaque",19,0,-1,0,16,MAX_SECTION_VERTICES),("dense",23,0,-1,0,12,MAX_SECTION_VERTICES),("checker",29,0,-1,0,8,MAX_SECTION_VERTICES),("sparse",31,0,-1,0,128,MAX_SECTION_VERTICES),("empty",37,0,-1,0,256,MAX_SECTION_VERTICES),("unknown",43,0,-1,0,192,MAX_SECTION_VERTICES),("vertical",47,-1874999,-64,1874999,64,MAX_SECTION_VERTICES),
 ("probe-air",53,0,-1,0,64,MAX_SECTION_VERTICES),("probe-unknown",59,0,-1,0,64,MAX_SECTION_VERTICES),("probe-checker",61,0,-1,0,8,MAX_SECTION_VERTICES),("probe-veto",67,0,-1,0,16,MAX_SECTION_VERTICES)]{
  let f=Frame::new(Shape::new(1,2).unwrap(),x,z,y).unwrap();let mut o=fixtures::load(&r,f,|x,y,z|match case{
    "terrain-near"|"terrain-far"|"terrain-shift"|"terrain-edit"=>terrain::terrain_material(seed,x,y,z)as usize,
    "homogeneous"=>3,"diverse-opaque"=>fixtures::shape("solid",seed,x,y,z),"unknown"=>fixtures::shape("unsupported",seed,x,y,z),
    "probe-air"=>if cross_cell(x,y,z){3}else{0},"probe-unknown"=>if cross_cell(x,y,z){3}else{8},"probe-checker"=>if cross_cell(x,y,z){3}else{fixtures::shape("checker",seed,x,y,z)},"probe-veto"=>if(x.rem_euclid(16),y.rem_euclid(16),z.rem_euclid(16))==(2,2,2){8}else{3},_=>fixtures::shape(case,seed,x,y,z)});
  if case=="terrain-edit"{let k=f.keys().next().unwrap();let old=mesh3::signature(&o,&p,k).unwrap();let raw=ids[0];let idx={let v=o.view(k).unwrap();(0..4096).find(|&i|i/256==15&&v.cells[i]==raw).expect("known seam air")};let s=o.entry(k).unwrap();o.edit(s,idx,raw,o.bound_line(materials::ORIGINAL[7]).unwrap()).unwrap();for arm in 0..3{let mut v=Vec::new();assert_eq!(build(&o,&p,&old,&mut v,limit,arm),Err(mesh3::Error::Stale));assert!(v.is_empty());rejects+=1}assert_eq!(mesh3::adaptive_choice(&o,&p,&old),Err(mesh3::Error::Stale));rejects+=1;}
  let sigs:Vec<_>=f.keys().map(|k|mesh3::signature(&o,&p,k).unwrap()).collect();let mut v=[Vec::new(),Vec::new(),Vec::new()];let mut total=Stats::default();let mut vertices=0;let mut h=0xcbf29ce484222325u64;let(mut selected,mut examined,mut op,mut same,mut reads,mut vetoes)=(0,0,0,0,0,0);
  for s in &sigs{
   let choice=oracle(o.view(s.center.key).unwrap().cells,&ids);assert_eq!(mesh3::adaptive_choice(&o,&p,s),Ok(choice.0));choices+=1;assert!(choice.1<=32&&choice.4<=224);selected+=usize::from(choice.0);examined+=choice.1;op+=choice.2;same+=choice.3;reads+=choice.4;vetoes+=usize::from(choice.5);
   let a=build(&o,&p,s,&mut v[0],limit,0).unwrap();total.add(a).unwrap();vertices+=v[0].len();h=digest(h,&v[0]);let mut q=Vec::new();assert_eq!(mesh3::build(&o,&p,s,&mut q,limit,Path::Scalar).unwrap(),a);reference::exact(&v[0],&q);
   for arm in 1..3{let b=build(&o,&p,s,&mut v[arm],limit,arm).unwrap();assert_eq!(a,b);reference::exact(&v[0],&v[arm]);assert_eq!(v[0].capacity(),v[arm].capacity());nverify+=1;vertex_verify+=v[arm].len();}
   if a.known_faces>0{for arm in 0..3{let mut q=Vec::new();assert_eq!(build(&o,&p,s,&mut q,a.known_faces as usize*6-1,arm),Err(mesh3::Error::Limit));assert!(q.is_empty());rejects+=1;}}
   for arm in 0..3{let mut q=Vec::new();assert_eq!(build(&o,&fp,s,&mut q,limit,arm),Err(mesh3::Error::Policy));assert!(q.is_empty());rejects+=1;}
  }
  if matches!(case,"probe-air"|"probe-unknown"|"probe-checker"|"homogeneous"){assert_eq!(selected,18)}if case=="probe-veto"{assert_eq!((selected,vetoes),(0,18));}
  if verify_only{println!("verify,{case},{selected},{examined},{op},{same},{reads},{vetoes}");continue}
  for arm in 0..3{let _=sample(&o,&p,&sigs,&mut v[arm],limit,arm,n);}
  for i in 0..24{let order=orders[i%6];let mut times=[(0u64,0u128);3];for arm in order{times[arm]=sample(&o,&p,&sigs,&mut v[arm],limit,arm,n);}reference::exact(&v[0],&v[1]);reference::exact(&v[0],&v[2]);assert_eq!(v[0].capacity(),v[1].capacity());assert_eq!(v[0].capacity(),v[2].capacity());let label=order.map(|a|["A","C","H"][a]).join("");for(arm,(t,w))in times.into_iter().enumerate(){println!("{case},{i},{label},{},{},{t},{w},{vertices},{},{},{},{},{h:016x},{selected},{examined},{op},{same},{reads},{vetoes}",["A","C","H"][arm],n*sigs.len(),v[arm].capacity()*24,total.known_faces,total.deferred_faces,total.unsupported_cells);}}
 }
 eprintln!("PASS {choices} independent exact selector choices, {nverify} exact A/C/H ordered builds, {vertex_verify} exact vertices, {rejects} stale/policy/limit refusals; sample ceiling bounded, no mismatch");
}
