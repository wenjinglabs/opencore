// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
mod fixtures;mod reference;
use owner::{Frame,Shape,PayloadOwner};
use mesh3::{Palette,Signature,Path,MAX_SECTION_VERTICES,Stats};
use world::Vertex;
use std::{ffi::c_long,time::Instant,hint::black_box};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
#[inline(never)]fn sample(o:&PayloadOwner<'_>,p:&Palette,s:&[Signature],out:&mut Vec<Vertex>,path:Path,n:usize)->(u64,u128){
 let start=cpu();let wall=Instant::now();
 for _ in 0..n{for v in s{let st=mesh3::build(o,p,black_box(v),out,MAX_SECTION_VERTICES,path).unwrap();black_box(st);black_box(out.as_slice());}}
 (cpu()-start,wall.elapsed().as_nanos())
}
fn main(){
 let r=fixtures::registry(false);let p=Palette::new(&r).unwrap();let f=Frame::new(Shape::new(1,3).unwrap(),-65,71,-2).unwrap();
 let paths=[Path::Scalar,Path::Indexed,Path::Classes];let orders=[[0,1,2],[2,1,0],[1,0,2],[2,0,1],[0,2,1],[1,2,0]];
 println!("case,triplet,order,sections,arm,cpu_ns,wall_ns,vertices_per_pass,scratch_bytes,extra_class_backing,known,deferred,unsupported");
 for(case,n)in [("empty",32),("solid",8),("sparse",16),("dense",4),("checker",2),("vertical",8)]{
  let o=fixtures::load(&r,f,|x,y,z|fixtures::shape(case,41,x,y,z));
  let sigs:Vec<_>=f.keys().map(|k|mesh3::signature(&o,&p,k).unwrap()).collect();
  let mut out=[Vec::new(),Vec::new(),Vec::new()];let mut total=Stats::default();let mut vertices=0;
  for s in &sigs{
   let a=mesh3::build(&o,&p,s,&mut out[0],MAX_SECTION_VERTICES,paths[0]).unwrap();total.add(a).unwrap();vertices+=out[0].len();
   for j in 1..3{let b=mesh3::build(&o,&p,s,&mut out[j],MAX_SECTION_VERTICES,paths[j]).unwrap();assert_eq!(a,b);reference::exact(&out[0],&out[j]);assert_eq!(out[0].capacity(),out[j].capacity());}
  }
  for j in 0..3{let _=sample(&o,&p,&sigs,&mut out[j],paths[j],n);}
  for i in 0..18{
   let order=orders[i%6];let mut samples=[(0u64,0u128);3];
   for j in order{samples[j]=sample(&o,&p,&sigs,&mut out[j],paths[j],n);}
   reference::exact(&out[0],&out[1]);reference::exact(&out[0],&out[2]);assert_eq!(out[0].capacity(),out[1].capacity());assert_eq!(out[0].capacity(),out[2].capacity());
   let label=order.map(|j|["A","B","C"][j]).join("");
   for(j,(cpu,wall))in samples.into_iter().enumerate(){
    println!("{case},{i},{label},{},{},{cpu},{wall},{vertices},{},{},{},{},{}",n*sigs.len(),["scalar","indexed","classes"][j],out[j].capacity()*24,if j==2{5632}else{0},total.known_faces,total.deferred_faces,total.unsupported_cells);
   }
  }
 }
}
