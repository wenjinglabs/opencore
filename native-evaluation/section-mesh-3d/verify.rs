// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
mod fixtures;mod reference;
use owner::{Key,Frame,Shape};
use mesh3::{Palette,Path,Error,Stats,MAX_SECTION_VERTICES,Anchor};
fn main(){
 let mut sections=0usize;let mut vertices=0usize;let mut capacity=0usize;let mut stats=Stats::default();let mut vertical=[0u64;2];
 for extra in [false,true]{
  let r=fixtures::registry(extra);let p=Palette::new(&r).unwrap();
  for (rad,h,cx,cy,cz,seed) in [(0,2,0,-1,0,1),(1,3,-2,-3,1,17),(1,2,1_874_999,62,-1_874_999,41),(0,8,-1_875_000,-64,1_875_000,3)]{
   let f=Frame::new(Shape::new(rad,h).unwrap(),cx,cz,cy).unwrap();let anchor=Anchor::new(f).unwrap();
   assert_eq!(anchor.key(),Key{x:cx,y:cy,z:cz});
   for case in ["empty","solid","unsupported","checker","sparse","dense","vertical"]{
    let o=fixtures::load(&r,f,|x,y,z|fixtures::shape(case,seed,x,y,z));
    let(mut a,mut b,mut c)=(Vec::new(),Vec::new(),Vec::new());
    for k in f.keys(){
     let s=mesh3::signature(&o,&p,k).unwrap();let old=o.entry(k).unwrap();
     let(ref_v,ref_s,vs)=reference::section(&o,k);
     let sa=mesh3::build(&o,&p,&s,&mut a,MAX_SECTION_VERTICES,Path::Scalar).unwrap();
     let sb=mesh3::build(&o,&p,&s,&mut b,MAX_SECTION_VERTICES,Path::Indexed).unwrap();
     let sc=mesh3::build(&o,&p,&s,&mut c,MAX_SECTION_VERTICES,Path::Classes).unwrap();
     assert_eq!(sa,ref_s);assert_eq!(sb,sa);assert_eq!(sc,sa);
     reference::exact(&ref_v,&a);reference::exact(&a,&b);reference::exact(&a,&c);
     assert_eq!(a.capacity(),b.capacity());assert_eq!(b.capacity(),c.capacity());assert_eq!(o.entry(k),Some(old));
     let d=anchor.offset(k).unwrap();assert_eq!(d,[(k.x-cx)as f32*16.,(k.y-cy)as f32*16.,(k.z-cz)as f32*16.]);
     sections+=1;vertices+=a.len();capacity=capacity.max(a.capacity());stats.add(sa).unwrap();vertical[0]+=u64::from(vs[0]);vertical[1]+=u64::from(vs[1]);
    }
    if case=="checker"{
     let s=mesh3::signature(&o,&p,f.keys().next().unwrap()).unwrap();
     let mut tiny=Vec::new();for path in [Path::Scalar,Path::Indexed,Path::Classes]{assert!(mesh3::build(&o,&p,&s,&mut tiny,6,path).is_err());assert!(tiny.is_empty());tiny=Vec::new();}
    }
   }
  }
 }
 assert!(vertical[0]>0&&vertical[1]>0);
 // Exact actual stale center/neighbor stamps, policy and owner checks.
 let r=fixtures::registry(false);let p=Palette::new(&r).unwrap();let f=Frame::new(Shape::new(1,3).unwrap(),-1,-1,-1).unwrap();
 let shape=|x,y,z|fixtures::shape("vertical",99,x,y,z);let mut o=fixtures::load(&r,f,shape);
 let c=Key{x:-1,y:0,z:-1};let n=Key{x:-1,y:1,z:-1};
 let before=mesh3::signature(&o,&p,c).unwrap();let old_center=o.entry(c).unwrap();
 let mut out=Vec::new();mesh3::build(&o,&p,&before,&mut out,MAX_SECTION_VERTICES,Path::Indexed).unwrap();
 let st=o.entry(n).unwrap();let raw=o.view(n).unwrap().cells[10];let air=r.parse_line(crate::materials::ORIGINAL[0]).unwrap().raw();
 let line=if raw==air{crate::materials::ORIGINAL[3]}else{crate::materials::ORIGINAL[0]};
 let bound=o.bound_line(line).unwrap();let changed=o.edit(st,10,raw,bound).unwrap();assert_ne!(changed,st);assert_eq!(o.entry(c),Some(old_center));
 assert_eq!(mesh3::build(&o,&p,&before,&mut out,MAX_SECTION_VERTICES,Path::Indexed),Err(Error::Stale));assert!(out.is_empty());
 let now=mesh3::signature(&o,&p,c).unwrap();let exact=reference::section(&o,c);let st=mesh3::build(&o,&p,&now,&mut out,MAX_SECTION_VERTICES,Path::Classes).unwrap();assert_eq!(st,exact.1);reference::exact(&out,&exact.0);
 // Metadata-only pin transition also conservatively stales full stamp.
 let pin=o.set_pin(old_center,true).unwrap();
 assert_eq!(mesh3::build(&o,&p,&now,&mut out,MAX_SECTION_VERTICES,Path::Scalar),Err(Error::Stale));
 o.set_pin(pin,false).unwrap();
 let foreign=fixtures::registry(true);let fp=Palette::new(&foreign).unwrap();
 assert_eq!(mesh3::signature(&o,&fp,c),Err(Error::Policy));assert_eq!(mesh3::build(&o,&fp,&now,&mut out,MAX_SECTION_VERTICES,Path::Indexed),Err(Error::Policy));
 let other=fixtures::load(&r,f,shape);let fresh=mesh3::signature(&o,&p,c).unwrap();
 assert_eq!(mesh3::build(&other,&p,&fresh,&mut out,MAX_SECTION_VERTICES,Path::Indexed),Err(Error::Stale));
 assert_eq!(mesh3::signature(&o,&p,Key{x:i32::MIN,y:0,z:0}),Err(Error::Missing));
 assert_eq!(mesh3::build(&o,&p,&fresh,&mut out,MAX_SECTION_VERTICES+1,Path::Indexed),Err(Error::Limit));
 // Actual pending vertical incoming remains invisible until commit.
 let b=o.snapshot(changed).unwrap();o.acknowledge_saved(changed,b.bytes()).unwrap();
 let old=mesh3::signature(&o,&p,c).unwrap();let target=Frame::new(Shape::new(1,3).unwrap(),-1,-1,0).unwrap();
 let ticket=o.begin(target).unwrap();let keys=o.incoming(ticket).unwrap().to_vec();assert_eq!(keys.len(),9);
 for k in &keys{let v=fixtures::section(&r,*k,shape);o.stage(ticket,*k,v.bytes()).unwrap();}
 assert_eq!(mesh3::signature(&o,&p,c).unwrap(),old);assert!(o.view(Key{x:-1,y:2,z:-1}).is_none());
 mesh3::build(&o,&p,&old,&mut out,MAX_SECTION_VERTICES,Path::Indexed).unwrap();
 o.commit(ticket).unwrap();
 let moved=mesh3::signature(&o,&p,c).unwrap();assert_eq!(moved.center,old.center);assert_ne!(moved.neighbors,old.neighbors);
 assert_eq!(mesh3::build(&o,&p,&old,&mut out,MAX_SECTION_VERTICES,Path::Classes),Err(Error::Stale));
 assert!(o.view(Key{x:-1,y:2,z:-1}).is_some());let(v,st,_)=reference::section(&o,c);
 assert_eq!(mesh3::build(&o,&p,&moved,&mut out,MAX_SECTION_VERTICES,Path::Scalar).unwrap(),st);reference::exact(&v,&out);
 println!("PASS actual 3D owner {sections} section builds x3, {vertices} exact ordered vertices/path, known {} deferred {} unsupported {}, vertical boundary known-air {} deferred {}, max Vec cap {capacity}; stale center/neighbor/owner, foreign registry, cap, pending invisible and vertical commit exact",stats.known_faces,stats.deferred_faces,stats.unsupported_cells,vertical[0],vertical[1]);
}
