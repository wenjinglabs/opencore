// SPDX-License-Identifier: Apache-2.0
#![allow(dead_code)]
#[path="../section-payload-owner/owner.rs"]mod owner;
#[path="../voxel-opt/native/world.rs"]pub mod world;
#[path="../signed-section-game/controller.rs"]mod controller;
#[path="../signed-section-game/section_play.rs"]mod section_play;
#[path="../signed-section-game/fixtures.rs"]mod fixtures;
#[path="mesh.rs"]mod mesh;
use owner::{Key,Format,HOT_BYTES,Limits,codec::MAX_BYTES,residency::MAX_COORD};
use section_play::{Session,Frame};
use mesh::{Palette,Stats,MAX_SECTION_VERTICES};
use fixtures::{registry,inputs,refs};
const COLOR:[[f32;3];8]=[[0.,0.,0.],[0.35,0.65,0.28],[0.48,0.29,0.16],[0.48,0.51,0.54],[0.84,0.76,0.49],[0.53,0.34,0.18],[0.19,0.48,0.25],[230./255.,141./255.,47./255.]];
const SHADE:[f32;6]=[0.79,0.66,1.,0.53,0.72,0.86];
type P=[i32;3];
fn shape(case:u32,x:i32,y:i32,z:i32)->usize{
 if x.rem_euclid(16)==8&&z.rem_euclid(16)==8&&(1..=2).contains(&y){return 0}
 let a=(x as u32).wrapping_mul(0x83782511)^(z as u32).wrapping_mul(0x3727214b)^((y as u32).wrapping_mul(0x836bf7d9))^case*101;
 match case%4{0=>a as usize%9,1=>if y==0{3}else if (x^z^y)&1==1{0}else{1+a as usize%8},2=>if y<8{5}else{0},_=>if a%31==0{7}else if a%13==0{8}else{0}}
}
fn diff(a:P,b:P)->P{std::array::from_fn(|i|a[i]-b[i])}
fn cross(a:P,b:P)->P{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn run<const S:bool>(reg:&owner::Registry,p:&Palette,case:u32,r:u8,layer:i32,center:Key,format:Format)->(usize,usize,usize){
 let f=Frame::new(center,r,layer).unwrap();let n=(r as usize*2+1).pow(2);let lim=Limits{max_owned_payloads:2*n+1,max_owned_payload_bytes:2*n*HOT_BYTES+MAX_BYTES};let src=inputs(reg,None,f,r,format,|x,y,z|shape(case,x,y,z));
 let s=Session::<S>::load(reg,f,lim,format,&refs(&src),[8.5,1.01,8.5]).unwrap();let mut verts=0;let mut faces=0;
 let (lo,hi)=(-i32::from(r),i32::from(r));
 let mut out=Vec::new();
 for dx in lo..=hi{for dz in lo..=hi{
   let k=Key{x:center.x+dx,z:center.z+dz};let before=s.entry(k).unwrap();let stamp=mesh::signature(&s,p,k).unwrap();
   let (sig,got)=mesh::build(&s,p,k,&mut out,MAX_SECTION_VERTICES).unwrap();assert_eq!(sig,stamp);assert_eq!(mesh::offset(f,k).unwrap(),[16.*dx as f32,0.,16.*dz as f32]);assert_eq!(s.entry(k),Some(before));
   let expected=|x:i32,y:i32,z:i32|->Option<usize>{
    let gx=k.x*16+x;let gz=k.z*16+z;if !(0..16).contains(&y)||!f.contains(Key{x:gx.div_euclid(16),z:gz.div_euclid(16)}){None}else{Some(shape(case,gx,y,gz))}
   };
   let mut stats=Stats::default();let mut at=0;
   for y in 0..16{for z in 0..16{for x in 0..16{
     let id=expected(x,y,z).unwrap();if id==0{continue}if id==8{stats.unsupported_cells+=1;continue}
     for axis in 0..3{for sign in [1,-1]{
       let c=[x,y,z];let mut adj=c;adj[axis]+=sign;
       match expected(adj[0],adj[1],adj[2]){
          None|Some(8)=>{stats.deferred_faces+=1;continue;}
          Some(1..=7)=>continue,
          Some(0)=>{},
          _=>panic!(),
       }
       let face=axis*2+usize::from(sign==-1);let vertices=&out[at..at+6];at+=6;
       let mut corners=std::collections::BTreeSet::new();
       for v in vertices{
          let pos=v.position.map(|x|{assert_eq!(x,x.round());x as i32});let local=diff(pos,c);
          assert_eq!(local[axis],if sign>0{1}else{0});
          assert!(local.iter().all(|x|(0..=1).contains(x)));corners.insert(local);
          assert_eq!(v.color.map(f32::to_bits),COLOR[id].map(|x|(x*SHADE[face]).to_bits()));
       }assert_eq!(corners.len(),4);
       let pts:Vec<_>=vertices.iter().map(|v|v.position.map(|x|x as i32)).collect();
       for j in [0,3]{let n=cross(diff(pts[j+1],pts[j]),diff(pts[j+2],pts[j]));assert_eq!(n,std::array::from_fn(|i|if i==axis{sign}else{0}));}
       stats.known_faces+=1;
     }}
   }}}
   assert_eq!(got,stats);assert_eq!(at,out.len());verts+=at;faces+=stats.known_faces as usize;
   // Failure on strict cap cannot publish success; prior scratch is not served.
   if at>6{let mut tiny=Vec::new();assert!(matches!(mesh::build(&s,p,k,&mut tiny,6),Err(mesh::Error::Limit)));assert!(tiny.is_empty());}
   let second=Session::<S>::load(reg,f,lim,format,&refs(&src),[8.5,1.01,8.5]).unwrap();assert_ne!(mesh::signature(&second,p,k).unwrap(),sig,"distinct owner identity");
 }}
 let foreign=owner::Registry::new(&section_play::ORIGINAL).unwrap();let wrong=Palette::new(&foreign).unwrap();assert!(matches!(mesh::signature(&s,&wrong,center),Err(mesh::Error::Policy)));
 (n,verts,faces)
}
fn main(){
 let reg=registry();let p=Palette::new(&reg).unwrap();let(mut n,mut v,mut f)=(0,0,0);
 for c in 0..16{let r=if c%4==0{0}else if c%4==1{2}else{1};let b=MAX_COORD-i32::from(r);
    let center=match c%3{0=>Key{x:-b,z:b},1=>Key{x:0,z:-1},_=>Key{x:b,z:-b}};
    let layer=if c&1==0{-MAX_COORD}else{MAX_COORD};let format=if c%2==0{Format::Mcc1}else{Format::Mcs2};
    let (a,b,c)=run::<true>(&reg,&p,c,r,layer,center,format);n+=a;v+=b;f+=c;
 }
 println!("PASS independent streaming mesh {n} exact section builds, {v} vertices/{f} ordered faces and both triangle winding, original RGB f32, unknown seams and cap/policy/window identity");
}
