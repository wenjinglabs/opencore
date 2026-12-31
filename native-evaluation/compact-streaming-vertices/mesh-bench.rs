// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
use owner::{Key,Format,Limits as OwnerLimits,HOT_BYTES,codec::MAX_BYTES};
use section_play::{Session,Frame};
use fixtures::{registry,inputs,refs};
use std::{ffi::c_long,time::Instant,hint::black_box};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
const MAX:usize=mesh::MAX_SECTION_VERTICES;
type Game<'a>=Session<'a,true>;
fn shape(case:&str,x:i32,y:i32,z:i32)->usize{
 let r=(x as u32).wrapping_mul(0x9e37_79b1)^(z as u32).wrapping_mul(0x85eb_ca77)^(y as u32).wrapping_mul(0xc2b2_ae3d)^41;
 let q=r^(r>>15);
 match case{
  "terrain"=>if y==0{1+(q%6)as usize}else if y==1&&q%127==0{7}else{0},
  "empty"=>0,
  "solid"=>1+(q%7)as usize,
  "checker"=>if (x+y+z)&1==0{1+(q%7)as usize}else{0},
  "sparse"=>if q%37==0{1+(q%7)as usize}else if q%79==0{8}else{0},
  "mixed"=>if q%9==0{0}else if q%13==0{8}else{1+(q%7)as usize},
  _=>unreachable!()
 }
}
#[inline(never)]
fn a(s:&Game<'_>,p:&mesh::Palette,keys:&[Key],n:usize,out:&mut Vec<world::Vertex>)->(u64,u128){
 let c=cpu();let t=Instant::now();for _ in 0..n{for &k in keys{black_box(mesh::build(s,p,k,out,MAX).unwrap());black_box(out.as_slice());}}
 (cpu()-c,t.elapsed().as_nanos())
}
#[inline(never)]
fn b(s:&Game<'_>,p:&compact_mesh::Palette,keys:&[Key],n:usize,out:&mut Vec<compact_mesh::PackedVertex>)->(u64,u128){
 let c=cpu();let t=Instant::now();for _ in 0..n{for &k in keys{black_box(compact_mesh::build(s,p,k,out,MAX).unwrap());black_box(out.as_slice());}}
 (cpu()-c,t.elapsed().as_nanos())
}
fn exact(a:&[world::Vertex],b:&[compact_mesh::PackedVertex],cp:&compact_mesh::Palette){
 assert_eq!(a.len(),b.len());for (a,b)in a.iter().zip(b){let v=b.decode(cp).unwrap();assert_eq!(a.position.map(f32::to_bits),v.position.map(f32::to_bits));assert_eq!(a.color.map(f32::to_bits),v.color.map(f32::to_bits));}
}
fn main(){
 let reg=registry();let p=mesh::Palette::new(&reg).unwrap();let cp=compact_mesh::Palette::new(&reg).unwrap();
 let center=Key{x:-65,z:71};let f=Frame::new(center,1,-2).unwrap();let anchor=f.anchor();
 let keys=fixtures::incoming_keys(None,f,1);
 println!("case,pair,order,builds,a_cpu_ns,b_cpu_ns,a_wall_ns,b_wall_ns,vertices_per_pass,a_scratch,b_scratch");
 for(case,n)in [("terrain",16),("empty",32),("solid",16),("checker",4),("sparse",16),("mixed",8)]{
  let source=inputs(&reg,None,f,1,Format::Mcc1,|x,y,z|if x==anchor[0]+8&&z==anchor[2]+8&&(1..=2).contains(&y){0}else{shape(case,x,y,z)});
  let s=Game::load(&reg,f,OwnerLimits{max_owned_payloads:19,max_owned_payload_bytes:18*HOT_BYTES+MAX_BYTES},Format::Mcc1,&refs(&source),[8.5,1.01,8.5]).unwrap();
  let(mut x,mut y)=(Vec::new(),Vec::new());let mut count=0usize;
  for &k in &keys{assert_eq!(mesh::build(&s,&p,k,&mut x,MAX),compact_mesh::build(&s,&cp,k,&mut y,MAX));exact(&x,&y,&cp);assert_eq!(x.capacity(),y.capacity());count+=x.len();}
  let _=a(&s,&p,&keys,n,&mut x);let _=b(&s,&cp,&keys,n,&mut y);
  for i in 0..18{
   let (t,u,o)=if i%2==0{(a(&s,&p,&keys,n,&mut x),b(&s,&cp,&keys,n,&mut y),"AB")}else{let u=b(&s,&cp,&keys,n,&mut y);(a(&s,&p,&keys,n,&mut x),u,"BA")};
   exact(&x,&y,&cp);assert_eq!(x.capacity(),y.capacity());
   println!("{case},{i},{o},{},{},{},{},{},{count},{},{}",n*keys.len(),t.0,u.0,t.1,u.1,x.capacity()*24,y.capacity()*4);
  }
 }
}
