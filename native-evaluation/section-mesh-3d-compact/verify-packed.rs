// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");mod fixtures;mod reference;
use owner::{Frame,Shape,Key};use mesh3::{Palette,Packed,MAX_SECTION_VERTICES,Path};
fn exact<const FACE:bool>(p:&Palette,packed:&[Packed],float:&[world::Vertex]){
 let mut at=0;for &r in packed{let(v,n)=mesh3::expand::<FACE>(p,r).unwrap();reference::exact(&v[..n],&float[at..at+n]);at+=n;}assert_eq!(at,float.len());
}
fn main(){let reg=fixtures::registry(false);let p=Palette::new(&reg).unwrap();let mut sections=0;let mut vertices=0;let mut stats=mesh3::Stats::default();let mut max=[0;3];let mut ab=Vec::new();let mut pb=Vec::new();let mut fb=Vec::new();
 for (rad,h,x,y,z,case) in [(0,8,-1875000,-64,1875000,"vertical"),(1,3,-1,-1,-1,"checker"),(1,2,1874999,62,-1874999,"dense"),(1,3,-1,-1,-1,"sparse"),(0,2,0,0,0,"unsupported"),(0,1,1,0,1,"solid"),(3,8,-11,-3,7,"sparse"),(3,2,7,3,-5,"vertical"),(1,1,1,0,1,"empty")]{
  let f=Frame::new(Shape::new(rad,h).unwrap(),x,z,y).unwrap();let o=fixtures::load(&reg,f,|x,y,z|fixtures::shape(case,147,x,y,z));
  for k in f.keys(){let s=mesh3::signature(&o,&p,k).unwrap();let(refv,st,_)=reference::section(&o,k);let a=mesh3::build(&o,&p,&s,&mut ab,MAX_SECTION_VERTICES,Path::Indexed).unwrap();let b=mesh3::build_packed::<false>(&o,&p,&s,&mut pb,MAX_SECTION_VERTICES).unwrap();let c=mesh3::build_packed::<true>(&o,&p,&s,&mut fb,MAX_SECTION_VERTICES).unwrap();assert_eq!(a,st);assert_eq!(a,b);assert_eq!(a,c);reference::exact(&ab,&refv);exact::<false>(&p,&pb,&refv);exact::<true>(&p,&fb,&refv);assert_eq!(pb.len(),refv.len());assert_eq!(fb.len()*6,refv.len());vertices+=refv.len();sections+=1;stats.add(a).unwrap();max[0]=max[0].max(ab.capacity()*24);max[1]=max[1].max(pb.capacity()*4);max[2]=max[2].max(fb.capacity()*4);}
 }
 let f=Frame::new(Shape::new(0,2).unwrap(),-1,-1,-1).unwrap();let mut o=fixtures::load(&reg,f,|x,y,z|if x==-8&&y==-1&&z==-8{7}else{0});let mut a=Vec::new();let mut b=Vec::new();let k=Key{x:-1,y:-1,z:-1};let upper=Key{y:0,..k};let sig=mesh3::signature(&o,&p,k).unwrap();let s=mesh3::build_packed::<true>(&o,&p,&sig,&mut a,36).unwrap();assert_eq!(s.known_faces,6);assert!(mesh3::build_packed::<true>(&o,&p,&sig,&mut a,35).is_err());assert!(a.is_empty());
 assert!(mesh3::build_packed::<false>(&o,&p,&sig,&mut b,35).is_err());assert!(b.is_empty());
 let e=o.entry(upper).unwrap();let raw=o.view(upper).unwrap().cells[8+8*16];let bound=o.bound_line(materials::ORIGINAL[3]).unwrap();let e=o.edit(e,8+8*16,raw,bound).unwrap();
 assert!(mesh3::build_packed::<true>(&o,&p,&sig,&mut a,MAX_SECTION_VERTICES).is_err());assert!(a.is_empty());assert!(mesh3::build_packed::<false>(&o,&p,&sig,&mut b,MAX_SECTION_VERTICES).is_err());assert!(b.is_empty());
 let current=mesh3::signature(&o,&p,k).unwrap();let s=mesh3::build_packed::<true>(&o,&p,&current,&mut a,MAX_SECTION_VERTICES).unwrap();assert_eq!(s.known_faces,5);
 let other=fixtures::load(&reg,f,|_,_,_|0);assert!(mesh3::build_packed::<true>(&other,&p,&current,&mut a,MAX_SECTION_VERTICES).is_err());assert!(a.is_empty());
 let foreign=fixtures::registry(true);let foreign_p=Palette::new(&foreign).unwrap();assert!(mesh3::build_packed::<false>(&o,&foreign_p,&current,&mut b,MAX_SECTION_VERTICES).is_err());assert!(b.is_empty());
 let snap=o.snapshot(e).unwrap();o.acknowledge_saved(e,snap.bytes()).unwrap();let current=mesh3::signature(&o,&p,upper).unwrap();let next=Frame::new(Shape::new(0,2).unwrap(),-1,-1,0).unwrap();let t=o.begin(next).unwrap();let incoming=o.incoming(t).unwrap().to_vec();for k in incoming{let s=fixtures::section(&reg,k,|_,_,_|0);o.stage(t,k,s.bytes()).unwrap();}assert_eq!(current,mesh3::signature(&o,&p,upper).unwrap());o.commit(t).unwrap();assert!(mesh3::build_packed::<true>(&o,&p,&current,&mut a,MAX_SECTION_VERTICES).is_err());
 // Exhaust all byte values for color and boundary coordinate independently.
 let mut malformed=0;for value in 0..=255{let r=Packed([8,4,5,value]);assert_eq!(mesh3::expand::<true>(&p,r).is_ok(),(6..48).contains(&value));assert_eq!(mesh3::expand::<false>(&p,r).is_ok(),(6..48).contains(&value));if !(6..48).contains(&value){malformed+=2;}}
 for axis in 0..3{for value in 0..=255{let mut r=[8,4,5,6];r[axis]=value;assert_eq!(mesh3::expand::<true>(&p,Packed(r)).is_ok(),value<=15);assert_eq!(mesh3::expand::<false>(&p,Packed(r)).is_ok(),value<=16);malformed+=usize::from(value>15)+usize::from(value>16);}}
 println!("PASS {sections} actual Owner3D sections; {vertices} ordered full f32 vertices each reference/packed vertex/face expansion; stats {stats:?}; observed scratch bytes {max:?}; stale/foreign/cap/vertical pending; {malformed} malformed records rejected");
}
