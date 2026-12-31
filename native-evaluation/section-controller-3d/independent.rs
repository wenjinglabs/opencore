#![allow(dead_code)]
#[path="generated/owner.rs"] mod owner;
include!("generated/paths.rs");
mod materials { include!("generated/materials.rs"); }
#[path="generated/mesh3.rs"] mod mesh3;
#[path="generated/controller.rs"] mod controller;
#[path="generated/adapter.rs"] mod adapter;
use owner::{Registry,Shape,Frame,Key,PayloadOwner,OwnerLimits,codec::{ColdSection,MAX_BYTES}};
use mesh3::{Palette,Path,Stats,Signature,Anchor,MAX_SECTION_VERTICES};
use adapter::{LocalFrame,Walker,ReadWorld};
use controller::{CellKind,PlayWorld};
use std::collections::BTreeMap;
type Model=BTreeMap<Key,Box<[u16;4096]>>;
fn idx([x,y,z]:[i32;3])->usize{(x.rem_euclid(16)+16*z.rem_euclid(16)+256*y.rem_euclid(16))as usize}
fn key([x,y,z]:[i32;3])->Key{Key{x:x.div_euclid(16),y:y.div_euclid(16),z:z.div_euclid(16)}}
fn lookup(m:&Model,xyz:[i32;3])->Option<u16>{m.get(&key(xyz)).map(|v|v[idx(xyz)])}
fn make(r:&Registry,k:Key,raw:&[u16;4096])->ColdSection {ColdSection::encode(r,r.fingerprint(),[16*k.x,16*k.y,16*k.z],raw).unwrap()}
fn rv(r:&mut u64)->u64{*r^=*r<<13;*r^=*r>>7;*r^=*r<<17;*r}
const NORMAL:[[i32;3];6]=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
// Independent coordinate construction: per face starting corner followed by signed unit tangents,
// u cross v = normal. No face table from mesher imported.
const ORIG:[[i32;3];6]=[[1,0,0],[0,0,1],[0,1,1],[0,0,0],[1,0,1],[0,0,0]];
const U:[[i32;3];6]=[[0,1,0],[0,1,0],[1,0,0],[1,0,0],[0,1,0],[0,1,0]];
const V:[[i32;3];6]=[[0,0,1],[0,0,-1],[0,0,-1],[0,0,1],[-1,0,0],[1,0,0]];
const RGB:[[f32;3];8]=[[0.,0.,0.],[0.35,0.65,0.28],[0.48,0.29,0.16],[0.48,0.51,0.54],[0.84,0.76,0.49],[0.53,0.34,0.18],[0.19,0.48,0.25],[230./255.,141./255.,47./255.]];
const B:[f32;6]=[0.79,0.66,1.,0.53,0.72,0.86];
fn geom(m:&Model,k:Key,ids:&[u16;8])->(Vec<([u32;3],[u32;3])>,Stats) {
 let mut st=Stats::default();let mut out=Vec::new();let a=[k.x*16,k.y*16,k.z*16];
 for i in 0..4096{
  let p=[(i%16)as i32,(i/256)as i32,(i%256/16)as i32];
  let q=std::array::from_fn(|j|p[j]+a[j]);let raw=lookup(m,q).unwrap();
  let Some(id)=ids.iter().position(|&n|n==raw)else{st.unsupported_cells+=1;continue};
  if id==0{continue} 
  for f in 0..6 {
   match lookup(m,std::array::from_fn(|j|q[j]+NORMAL[f][j])).and_then(|n|ids.iter().position(|&v|v==n)){
    Some(0)=>{},Some(_)=>continue,None=>{st.deferred_faces+=1;continue}
   }
   st.known_faces+=1;
   for (u,v)in[(0,0),(1,0),(1,1),(0,0),(1,1),(0,1)]{
    let xyz=std::array::from_fn(|j|((p[j]+ORIG[f][j]+u*U[f][j]+v*V[f][j])as f32).to_bits());
    let color=RGB[id].map(|c|(c*B[f]).to_bits());out.push((xyz,color));
   }
  }
 }(out,st)
}
fn meshcheck(o:&PayloadOwner<'_>,m:&Model,k:Key,p:&Palette,ids:&[u16;8])->usize{
 let s=mesh3::signature(o,p,k).unwrap();
 let (v,st)=geom(m,k,ids);let mut out=Vec::new();
 for path in [Path::Scalar,Path::Indexed,Path::Classes]{
  let got=mesh3::build(o,p,&s,&mut out,MAX_SECTION_VERTICES,path).unwrap();
  assert_eq!(got,st);assert_eq!(out.len(),v.len());
  for (q,a) in out.iter().zip(v.iter()){assert_eq!((q.position.map(f32::to_bits),q.color.map(f32::to_bits)),*a);}
  if !v.is_empty(){let mut tiny=Vec::new();assert!(mesh3::build(o,p,&s,&mut tiny,v.len()-1,path).is_err());assert!(tiny.is_empty());}
 }
 v.len()
}
fn load<'a>(r:&'a Registry,f:Frame,m:&Model)->PayloadOwner<'a>{
 let wires:Vec<_>=m.iter().map(|(&k,v)|make(r,k,v)).collect();let refs:Vec<_>=wires.iter().map(|v|v.bytes()).collect();
 let n=f.keys().count();PayloadOwner::new(r,f,OwnerLimits{max_payloads:2*n+1,max_payload_bytes:2*n*8192+MAX_BYTES},&refs).unwrap()
}
fn class(ids:&[u16;8],raw:Option<u16>)->CellKind{
 match raw.and_then(|v|ids.iter().position(|&n|n==v)){Some(0)=>CellKind::KnownAir,Some(_)=>CellKind::KnownSolid,None=>CellKind::Barrier}
}
fn checkwall(w:&ReadWorld<'_,'_>,p:[f32;3],extent:[i32;3])->bool{
 let expected=p.iter().any(|x|!x.is_finite())||p[0]<0.29||p[0]>extent[0]as f32-0.29||p[1]<0.||p[1]>extent[1]as f32-1.78||p[2]<0.29||p[2]>extent[2]as f32-0.29;
 assert_eq!(w.collision_wall(p),expected);expected
}
fn main(){
 let mut seed=0xa6237b8e9c5d41f9u64;let mut vertices=0usize;let mut meshes=0;let mut cells=0;let mut moves=0;let mut hostile=0;let mut steps=0;
 for r in 0..=3u8{for h in 1..=8u8{
  let salt=if h%2==0{1}else{-1};let edge=1_875_000-i32::from(r);let y=if salt>0{64-i32::from(h)}else{-64};
  let frame=Frame::new(Shape::new(r,h).unwrap(),salt*edge,-salt*edge,y).unwrap();
  let mut decl=materials::ORIGINAL.to_vec();decl.extend(["aaa:wrong_air","test:never_approved","zz:noncube"]);
  let reg=Registry::new(&decl).unwrap();let ids:[u16;8]=materials::ORIGINAL.map(|s|reg.parse_line(s).unwrap().raw());let unsupported=reg.parse_line("test:never_approved").unwrap().raw();
  let codes=[ids[0],ids[0],ids[0],ids[1],ids[2],ids[3],ids[4],ids[5],ids[6],ids[7],unsupported,0];
  let a=LocalFrame::from_frame(frame);let anchor=a.anchor();let extent=a.extent();assert_eq!(extent,[16*(i32::from(r)*2+1),16*i32::from(h),16*(i32::from(r)*2+1)]);
  let mut m:Model=frame.keys().map(|k|{
   let arr=std::array::from_fn(|i|{
    let xyz=[k.x*16+(i%16)as i32,k.y*16+(i/256)as i32,k.z*16+((i/16)%16)as i32];
    let l: [i32;3]=std::array::from_fn(|j|xyz[j]-anchor[j]);
    // Clear interior walking lane, with unsupported raw0 wall at x=6,
    // and known-solid floor and samples distributed along actual XYZ seams.
    if l[1]==0{ids[3]}else if (1..=7).contains(&l[1])&&(1..=8).contains(&l[2])&&l[0]==6{0}
    else if (1..=8).contains(&l[0])&&(1..=8).contains(&l[1])&&(1..=8).contains(&l[2]){ids[0]}
    else{codes[(rv(&mut seed)%codes.len()as u64)as usize]}
   });(k,Box::new(arr))
  }).collect();
  let mut o=load(&reg,frame,&m);let palette=Palette::new(&reg).unwrap();let mut probes:Vec<_>=frame.keys().filter(|k|k.x==salt*edge&&k.z==-salt*edge).collect();probes.extend([frame.keys().next().unwrap(),frame.keys().last().unwrap()]);
  probes.sort_unstable();probes.dedup();
  let mesh_anchor=Anchor::new(frame).unwrap();
  // Controller and mesh anchors differ by r*16 in horizontal axes.
  let z=mesh_anchor.key();assert_eq!([16*z.x-anchor[0],16*z.y-anchor[1],16*z.z-anchor[2]],[16*i32::from(r),0,16*i32::from(r)]);
  for k in probes.iter().copied(){vertices+=meshcheck(&o,&m,k,&palette,&ids);meshes+=1;}
  let mut w=ReadWorld::new(&o).unwrap();
  let old_entries:Vec<_>=frame.keys().map(|k|o.entry(k).unwrap()).collect();
  for _ in 0..4096{
   let c: [i32;3]=std::array::from_fn(|j|(rv(&mut seed)%(extent[j]as u64+4))as i32-2);
   let p=std::array::from_fn(|j|anchor[j]+c[j]);
   let expected=class(&ids,lookup(&m,p));assert_eq!(w.cell(c),expected);assert_eq!(w.occupied(c[0],c[1],c[2]),expected!=CellKind::KnownAir);assert_eq!(w.ray_cell(c),expected);assert_eq!(w.collision_solid(c),expected!=CellKind::KnownAir);cells+=1;
  }
  for c in [[i32::MIN,0,0],[0,i32::MAX,0],[0,0,i32::MIN],[i32::MAX,i32::MAX,i32::MAX]] {assert!(a.global_cell(c).is_none());assert_eq!(w.cell(c),CellKind::Barrier);hostile+=1;}
  for p in [[f32::NAN,1.,3.5],[3.5,f32::INFINITY,1.],[1.,1.,f32::NEG_INFINITY],[-0.001,1.,3.5],[1.,-0.001,1.],[extent[0]as f32,1.,1.],[1.,extent[1]as f32,1.],[1.,1.,extent[2]as f32],[6.5,1.01,3.5]]{
   assert!(Walker::new(&o,p).is_err());let _=checkwall(&w,p,extent);hostile+=1;
  }
  assert_eq!(w.remove_block(2,1,2),Err(adapter::Fault::ReadOnly));assert_eq!(w.place_block(2,1,2,()),Err(adapter::Fault::ReadOnly));
  assert_eq!(w.cell([6,2,3]),CellKind::Barrier);
  let mut walker=Walker::new(&o,[3.5,1.001,3.5]).unwrap();
  for t in 0..192{
   if t%3==0{walker.step(f32::NAN,f32::INFINITY,f32::NAN,f32::NEG_INFINITY,f32::NAN,false);}
   else{walker.step(10000.,1.,0.,0.,0.,false);}
   let p=walker.pose();assert!(p.iter().all(|n|n.is_finite()));assert!(p[0]<=6.-0.29+0.0002);assert!(p[1]>=0.&&p[2]>=0.29);assert!(!checkwall(&w,[p[0],p[1],p[2]],extent));
   assert_eq!(walker.global(),std::array::from_fn(|j|f64::from(anchor[j])+f64::from(p[j])));
   assert!(walker.view_projection(f32::NAN).iter().all(|v|v.is_finite()));steps+=1;
  }
  drop(walker);drop(w);
  assert_eq!(old_entries,frame.keys().map(|k|o.entry(k).unwrap()).collect::<Vec<_>>());
  let q=Frame::new(Shape::new(r,h).unwrap(),-salt*edge,salt*edge,if salt>0{-64}else{64-i32::from(h)}).unwrap();
  let ticket=o.begin(q).unwrap();let enter=o.incoming(ticket).unwrap().to_vec();
  for &k in &enter{let new=Box::new([ids[0];4096]);o.stage(ticket,k,make(&reg,k,&new).bytes()).unwrap();assert!(o.view(k).is_none());}
  let old_sig=mesh3::signature(&o,&palette,probes[0]).unwrap();assert_eq!(o.frame(),frame);
  let old=ReadWorld::new(&o).unwrap();assert_eq!(old.frame(),a);assert_eq!(old.cell([6,2,3]),CellKind::Barrier);drop(old);
  o.commit(ticket).unwrap();moves+=1;
  let mut out=Vec::new();assert!(mesh3::build(&o,&palette,&old_sig,&mut out,MAX_SECTION_VERTICES,Path::Classes).is_err());assert!(out.is_empty());
  let after=ReadWorld::new(&o).unwrap();assert_ne!(after.frame(),a);assert_eq!(after.cell([6,2,3]),CellKind::KnownAir);assert!(Walker::new(&o,[6.5,1.001,3.5]).is_ok());
  m.clear();for k in q.keys(){m.insert(k,Box::new([ids[0];4096]));}
  for k in [q.keys().next().unwrap(),q.keys().last().unwrap()]{vertices+=meshcheck(&o,&m,k,&palette,&ids);meshes+=1;}
 }}
 // All original approval lines mandatory, never alias vanilla raw0.
 let plain=Registry::new(&["test:unapproved"]).unwrap();assert!(Palette::new(&plain).is_err());
 let f=Frame::new(Shape::new(0,1).unwrap(),0,0,0).unwrap();let m=Model::from([(Key{x:0,y:0,z:0},Box::new([0;4096]))]);let o=load(&plain,f,&m);assert!(ReadWorld::new(&o).is_err());
 println!("PASS independent full 32 shapes: {meshes} actual six-neighbor section meshes x3, {vertices} independently ordered exact vertices/path, {cells} signed classified local cells, {steps} finite/NaN/clamped movement+raw0 barrier steps, {hostile} hostile coordinates/poses, {moves} invisible staged far moves and old mesh/pose anchor refusal");
}
