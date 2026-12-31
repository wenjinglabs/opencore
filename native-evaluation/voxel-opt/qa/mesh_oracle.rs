// Independent exact expanded unit-face oracle. Baseline source pinned from prior release.
#[path="baseline_world.rs"]mod baseline;
#[path="../native/world.rs"]mod world;
#[path="../native/mesh.rs"]mod mesh;
use world::{World,WIDTH as W,HEIGHT as H,DEPTH as D,CHUNK_COUNT};
use mesh::{PackedVertex,build_chunk};
use std::collections::{BTreeSet,BTreeMap};
type P=[i32;3];
type Face=(P,P,u8);
const DIR:[P;6]=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
fn get(w:&World,p:P)->u8{w.get(p[0],p[1],p[2])}
fn set(w:&mut World,p:P,id:u8)->bool{w.set(p[0],p[1],p[2],id)}
fn clear()->World{let mut w=World::new(123);for y in 0..H{for z in 0..D{for x in 0..W{w.set(x,y,z,0);}}}w}
fn step(s:&mut u64)->u64{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s}
fn sub(a:P,b:P)->P{std::array::from_fn(|i|a[i]-b[i])}
fn cross(a:P,b:P)->P{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn owner(p:P)->usize{(p[0]/16+2*(p[2]/16))as usize}
fn adjacency(w:&World)->BTreeSet<Face>{
 let mut faces=BTreeSet::new();
 for y in 0..H{for z in 0..D{for x in 0..W{
  let p=[x,y,z];let id=get(w,p);if id==0{continue;}
  for d in DIR{let n=std::array::from_fn(|i|p[i]+d[i]);if get(w,n)==0{assert!(faces.insert((p,d,id)));}}
 }}}
 faces
}
fn read_baseline(w:&World)->(BTreeSet<Face>,BTreeMap<(u8,P),[f32;3]>,usize){
 let b=baseline::World::load(&w.save()).expect("new save must remain old-format readable");
 let mut plain=Vec::new();b.mesh(&mut plain);
 let mut faces=BTreeSet::new();let mut palette=BTreeMap::new();
 for quad in plain.chunks_exact(6){
  let a=quad[0].position.map(|x|x as i32);let bb=quad[1].position.map(|x|x as i32);let c=quad[2].position.map(|x|x as i32);
  let normal=cross(sub(bb,a),sub(c,a));assert!(DIR.contains(&normal));
  let center=std::array::from_fn::<_,3,_>(|i|(a[i]+bb[i]+c[i])as f32/3.);
  let p=std::array::from_fn::<_,3,_>(|i|(center[i]-0.01*normal[i]as f32).floor()as i32);
  let id=b.get(p[0],p[1],p[2]);assert!(id>0);assert!(faces.insert((p,normal,id)));
  let color=quad[0].color;assert!(quad.iter().all(|v|v.color==color));
  if let Some(prior)=palette.insert((id,normal),color){assert_eq!(color,prior);}
 }
 (faces,palette,plain.capacity()*size_of::<baseline::Vertex>())
}
fn decode(v:PackedVertex)->(P,u8){([v.data[0]as i32,v.data[1]as i32,v.data[2]as i32],v.data[3])}
fn expand(w:&World,chunk:usize,packed:&[PackedVertex])->BTreeSet<Face>{
 assert_eq!(packed.len()%6,0);
 let mut actual=BTreeSet::new();
 for q in packed.chunks_exact(6){
  let coords:Vec<_>=q.iter().map(|&v|decode(v).0).collect();let tag=decode(q[0]).1;
  assert!(q.iter().all(|&v|decode(v).1==tag));
  let id=tag/6;let face=(tag%6)as usize;assert!((1..=6).contains(&id),"unknown material tag {tag}");
  let normal=DIR[face];let axis=normal.iter().position(|v|*v!=0).unwrap();
  let other:Vec<_>=(0..3).filter(|i|*i!=axis).collect();
  let lo=P::from(std::array::from_fn(|i|coords.iter().map(|p|p[i]).min().unwrap()));
  let hi=P::from(std::array::from_fn(|i|coords.iter().map(|p|p[i]).max().unwrap()));
  assert_eq!(lo[axis],hi[axis]);assert!(other.iter().all(|&i|hi[i]>lo[i]));
  let area=(hi[other[0]]-lo[other[0]])*(hi[other[1]]-lo[other[1]]);
  let wanted_normal=normal.map(|n|n*area);
  let mut triangles=vec![];
  for t in coords.chunks_exact(3){
   assert_eq!(cross(sub(t[1],t[0]),sub(t[2],t[0])),wanted_normal,"invalid rectangle winding/area");
   assert!(t.iter().all(|p|other.iter().all(|&i|p[i]==lo[i]||p[i]==hi[i])));
   let s:BTreeSet<_>=t.iter().copied().collect();assert_eq!(s.len(),3);triangles.push(s);
  }
  let overlap:Vec<_>=triangles[0].intersection(&triangles[1]).copied().collect();
  assert_eq!(overlap.len(),2);assert!(other.iter().all(|&i|overlap[0][i]!=overlap[1][i]),"triangles must share the diagonal");
  // Expand merged rectangle to every exact unit face, including material and outward direction.
  for a in lo[other[0]]..hi[other[0]]{for b in lo[other[1]]..hi[other[1]]{
   let mut p=lo;p[axis]-=if normal[axis]>0{1}else{0};p[other[0]]=a;p[other[1]]=b;
   assert!((0..W).contains(&p[0])&&(0..H).contains(&p[1])&&(0..D).contains(&p[2]));
   assert_eq!(owner(p),chunk,"cross-chunk rectangle/ownership error");assert_eq!(get(w,p),id,"wrong material / winding");
   assert_eq!(get(w,std::array::from_fn(|i|p[i]+normal[i])),0,"hidden interior/chunk seam face");
   assert!(actual.insert((p,normal,id)),"duplicate unit-face coverage");
  }}
 }
 actual
}
fn check(w:&World,label:&str){
 assert_eq!(size_of::<PackedVertex>(),4);
 let want=adjacency(w);let (before,colors,baseline_cap)=read_baseline(w);assert_eq!(want,before,"baseline differs from independent occupancy");
 let pal=mesh::palette();for ((id,normal),color) in colors{let f=DIR.iter().position(|x|*x==normal).unwrap();assert_eq!(pal[id as usize*6+f],color,"palette precision parity");}
 let mut got=BTreeSet::new();let mut nv=0;let mut capacity=0;
 for ch in 0..CHUNK_COUNT{
  let mut packed=Vec::new();build_chunk(w,ch,&mut packed);nv+=packed.len();capacity+=packed.capacity()*size_of::<PackedVertex>();
  for f in expand(w,ch,&packed){assert!(got.insert(f));}
 }
 assert_eq!(got,want,"candidate unit face set differs");
 println!("{label}: exact_exposed_faces={} baseline_vertices={} packed_vertices={} baseline_scratch_capacity_B={} packed_scratch_capacity_B={}",want.len(),want.len()*6,nv,baseline_cap,capacity);
}
#[test]fn empty_seeded_seams_material_and_checkerboard(){
 let mut w=clear();check(&w,"empty");
 for id in 1..=6{set(&mut w,[3*id as i32,20,2],id);}check(&w,"all materials, all six directions");
 let mut packed=Vec::new();build_chunk(&w,0,&mut packed);assert!(!packed.is_empty());let cap=packed.capacity();build_chunk(&w,4,&mut packed);assert!(packed.is_empty()&&packed.capacity()==cap);
 for p in [[0,0,0],[31,23,31],[15,6,15],[16,6,15],[15,6,16],[16,6,16]] {set(&mut w,p,1);}
 check(&w,"seam-corner boundary blocks");
 for x in 9..23{for z in 9..23{for y in 9..13{set(&mut w,[x,y,z],if (x+z)%3==0{2}else{3});}}}
 check(&w,"multimaterial spanning seams");
 for seed in [0,1,44,0xffab1234,u32::MAX]{check(&World::new(seed),&format!("seed-{seed}"));}
 let mut w=clear();for y in 0..H{for z in 0..D{for x in 0..W{if (x+y+z)%2==0{w.set(x,y,z,((x+y+z)%6+1)as u8);}}}}
 check(&w,"checkerboard");
 let mut w=clear();for y in 0..H{for z in 0..D{for x in 0..W{w.set(x,y,z,6);}}}check(&w,"solid all");
}
fn revisions(w:&World)->[u64;4]{std::array::from_fn(|i|w.chunk_revision(i).expect("known chunk"))}
fn expected_dirty(p:P)->BTreeSet<usize>{
 let mut d=BTreeSet::from([owner(p)]);for dir in DIR{
  let q=std::array::from_fn(|i|p[i]+dir[i]);
  if (0..W).contains(&q[0])&&(0..D).contains(&q[2])&&(0..H).contains(&q[1]){d.insert(owner(q));}
 }d
}
#[test]fn dirty_cache_random_seam_mutations_and_save_compat(){
 let mut w=World::new(443);let old=baseline::World::load(&w.save()).unwrap();assert_eq!(old.save(),w.save());
 assert_eq!(w.chunk_revision(4),None);assert_eq!(w.chunk_revision(usize::MAX),None);
 let mut caches:[Vec<PackedVertex>;4]=std::array::from_fn(|_|Vec::new());
 for c in 0..4{build_chunk(&w,c,&mut caches[c]);}
 let mut rnd=8931u64;
 let mut points=vec![[15,9,15],[16,9,15],[15,9,16],[16,9,16],[15,0,0],[16,23,31],[0,9,16],[31,9,15]];
 for _ in 0..48{points.push([(step(&mut rnd)%32)as i32,(step(&mut rnd)%24)as i32,(step(&mut rnd)%32)as i32]);}
 for p in points{
  let before=revisions(&w);let old_id=get(&w,p);let new=(old_id+1)%7;
  assert!(set(&mut w,p,new));let after=revisions(&w);let expected=expected_dirty(p);
  assert!(!set(&mut w,p,new));assert_eq!(after,revisions(&w));assert!(!set(&mut w,p,255));assert_eq!(after,revisions(&w));
  for c in 0..4{
   let dirty=expected.contains(&c);assert_eq!(after[c],before[c]+if dirty{1}else{0});
   if dirty{build_chunk(&w,c,&mut caches[c]);}
  }
  let mut got=BTreeSet::new();for c in 0..4{for face in expand(&w,c,&caches[c]){assert!(got.insert(face));}}
  assert_eq!(got,adjacency(&w),"cached chunks stale after edit {p:?}");
 }
 let bytes=w.save();let old=baseline::World::load(&bytes).unwrap();
 assert_eq!(old.save(),bytes,"legacy readability");
 let r=World::load(&old.save()).unwrap();assert_eq!(r.save(),bytes);assert_eq!(revisions(&r),[1;4]);check(&r,"saved-edited roundtrip");
}
