#[path = "../native/world.rs"] mod world;
use world::{World,Vertex,WIDTH as W,HEIGHT as H,DEPTH as D};
use std::collections::{BTreeMap,BTreeSet};
const DIR:[[i32;3];6]=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
type Face=([i32;3],[i32;3]);
fn clear(seed:u32)->World{
 let mut w=World::new(seed);for y in 0..H{for z in 0..D{for x in 0..W{w.set(x,y,z,0);}}}w
}
fn step(s:&mut u64)->u64{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s}
fn cross(a:[f32;3],b:[f32;3])->[f32;3]{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn sub(a:[f32;3],b:[f32;3])->[f32;3]{std::array::from_fn(|i|a[i]-b[i])}
fn block(w:&World,p:[i32;3])->u8{w.get(p[0],p[1],p[2])}
fn mesh_oracle(w:&World,scratch:&mut Vec<Vertex>)->usize{
 let mut want=BTreeSet::<Face>::new();
 for y in 0..H{for z in 0..D{for x in 0..W{
  let p=[x,y,z];if block(w,p)==0{continue;}
  for d in DIR {let n=std::array::from_fn(|i|p[i]+d[i]);if block(w,n)==0 {assert!(want.insert((p,d)));}}
 }}}
 w.mesh(scratch);assert_eq!(scratch.len(),want.len()*6,"unexpected vertex/face count");
 let mut actual=BTreeMap::<Face,Vec<Vec<[i32;3]>>>::new();
 for tri in scratch.chunks_exact(3){
  for v in tri{
   assert!(v.position.iter().all(|p|p.is_finite()&&p.fract()==0.));
   assert!(v.color.iter().all(|c|c.is_finite()&&(0. ..=1.).contains(c)));
   assert_eq!(tri[0].color,v.color);
  }
  let a=tri[0].position;let b=tri[1].position;let c=tri[2].position;
  let normal=cross(sub(b,a),sub(c,a));
  let direction=normal.map(|n|n as i32);
  assert!(DIR.contains(&direction)&&normal==direction.map(|n|n as f32),"non-unit triangle area or normal");
  let mid=std::array::from_fn::<_,3,_>(|i|(a[i]+b[i]+c[i])/3.);
  let solid=std::array::from_fn::<_,3,_>(|i|(mid[i]-normal[i]*0.01).floor() as i32);
  let air=std::array::from_fn::<_,3,_>(|i|(mid[i]+normal[i]*0.01).floor() as i32);
  // Winding must face air. Also proves no face between neighboring solid blocks.
  assert!(block(w,solid)!=0&&block(w,air)==0,"winding/hidden surface: solid={solid:?}, air={air:?}, normal={normal:?}");
  assert!(want.contains(&(solid,direction)));
  let mut verts=vec![a.map(|v|v as i32),b.map(|v|v as i32),c.map(|v|v as i32)];
  verts.sort_unstable();verts.dedup();assert_eq!(verts.len(),3);
  for p in &verts{for i in 0..3{assert!((solid[i]..=solid[i]+1).contains(&p[i]));}}
  actual.entry((solid,direction)).or_default().push(verts);
 }
 assert_eq!(actual.len(),want.len());
 for k in want.iter(){let ts=&actual[k];assert_eq!(ts.len(),2,"duplicate/missing triangle");
  assert_ne!(ts[0],ts[1]);let all:BTreeSet<_>=ts.iter().flatten().collect();assert_eq!(all.len(),4,"quad not covered");
  let overlap:Vec<_>=ts[0].iter().filter(|p|ts[1].contains(p)).collect();assert_eq!(overlap.len(),2);
  assert_eq!((0..3).filter(|i|overlap[0][*i]!=overlap[1][*i]).count(),2,"shared edge must be the square diagonal");
 }
 want.len()
}
#[test]fn deterministic_generation_and_seed_variation(){
 let mut distinct=BTreeSet::new();
 for seed in [0,1,2,3,17,1234567,0x8fff_1212,u32::MAX]{
  let a=World::new(seed);let b=World::new(seed);
  assert_eq!(a.save(),b.save());let bytes=a.save();assert!(distinct.insert(bytes[12..bytes.len()-4].to_vec()),"seed variation must affect terrain not just save header");
  for x in 13..=19{for z in 13..=19{assert_eq!(a.get(x,6,z),1);for y in 7..H{assert_eq!(a.get(x,y,z),0)}}}
 }
}
#[test]fn geometry_exhaustive_lattice_oracle(){
 let mut m=Vec::new();let mut w=clear(51);
 assert_eq!(mesh_oracle(&w,&mut m),0);
 w.set(0,0,0,1);assert_eq!(mesh_oracle(&w,&mut m),6);
 w.set(1,0,0,2);assert_eq!(mesh_oracle(&w,&mut m),10);
 w.set(W-1,H-1,D-1,6);assert_eq!(mesh_oracle(&w,&mut m),16);
 let mut w=clear(52);for x in 3..6{for y in 7..10{for z in 9..12{w.set(x,y,z,3);}}}
 assert_eq!(mesh_oracle(&w,&mut m),54);w.set(4,8,10,0);
 assert_eq!(mesh_oracle(&w,&mut m),60);
 for seed in [0,17,u32::MAX]{
  let w=World::new(seed);assert!(mesh_oracle(&w,&mut m)>0);
 }
 let mut s=0x16a55dc91;let mut w=clear(53);
 for i in 0..1800{let x=(step(&mut s)%W as u64)as i32;let y=(step(&mut s)%H as u64)as i32;let z=(step(&mut s)%D as u64)as i32;let b=(step(&mut s)%7)as u8;w.set(x,y,z,b);
   if i%600==599{assert!(mesh_oracle(&w,&mut m)>0);}
 }
 let cap=m.capacity();let empty=clear(54);empty.mesh(&mut m);assert!(m.is_empty());assert_eq!(m.capacity(),cap);
}
#[test]fn edits_bounds_and_id_validation(){
 let mut w=clear(9);let rev=w.revision();
 for p in [[-1,0,0],[0,-1,0],[0,0,-1],[W,1,1],[0,H,0],[0,0,D],[i32::MIN,0,i32::MAX]]{
  assert_eq!(block(&w,p),0);assert!(!w.set(p[0],p[1],p[2],1));}
 for b in 7..=255{assert!(!w.set(0,0,0,b));}
 assert!(!w.set(0,0,0,0));assert_eq!(w.revision(),rev);
 for b in 1..=6{assert!(w.set(W-1,H-1,D-1,b));assert_eq!(w.get(W-1,H-1,D-1),b);assert!(!w.set(W-1,H-1,D-1,b));}
 assert_eq!(w.revision(),rev+6);
}
fn crc_table(bytes:&[u8])->u32{
 let mut table=[0u32;256];
 for (i,r) in table.iter_mut().enumerate(){let mut x=i as u32;for _ in 0..8{x=if x&1!=0{0xedb8_8320^(x>>1)}else{x>>1};}*r=x;}
 let mut crc=0xffff_ffff;for &b in bytes{crc=table[((crc^b as u32)&255)as usize]^(crc>>8);}crc^0xffff_ffff
}
#[test]fn saves_independent_format_and_mutations(){
 assert_eq!(crc_table(b"123456789"),0xcbf4_3926);
 let mut w=clear(0x12345678);let mut s=92234u64;
 for y in 0..H{for z in 0..D{for x in 0..W{w.set(x,y,z,(step(&mut s)%7)as u8);}}}
 let data=w.save();let end=data.len()-4;
 assert_eq!(data.len(),12304);assert_eq!(&data[..12],b"VXL1\x01\x20\x18\x20\x78\x56\x34\x12");
 assert_eq!(u32::from_le_bytes(data[end..].try_into().unwrap()),crc_table(&data[..end]));
 for y in 0..H{for z in 0..D{for x in 0..W{
  let i=((y*D+z)*W+x)as usize;let packed=(data[12+i/2]>>(4*(i%2)))&15;assert_eq!(packed,w.get(x,y,z));
 }}}
 let restored=World::load(&data).unwrap();assert_eq!(data,restored.save());
 // Every truncation length rejected, every selected bit mutation in header/payload/trailer rejected.
 for len in 0..data.len(){assert!(World::load(&data[..len]).is_err(),"truncated length={len} accepted");}
 let mut extra=data.clone();extra.push(0);assert!(World::load(&extra).is_err());
 for i in (0..data.len()).step_by(13){let mut bad=data.clone();bad[i]^=1;assert!(World::load(&bad).is_err(),"bit corruption offset {i} accepted");}
 // CRC-correct but invalid nibble and unsupported format still rejected independently of CRC.
 for (off,value) in [(4,2),(5,31),(6,25),(7,31),(12,0x07),(12,0x70),(end-1,0xff)]{
  let mut bad=data.clone();bad[off]=value;
  let crc=crc_table(&bad[..end]);bad[end..].copy_from_slice(&crc.to_le_bytes());assert!(World::load(&bad).is_err());
 }
}

#[test]fn adversarial_fully_exposed_mesh_bound(){
 let mut w=clear(1);let mut solids=0usize;
 for y in 0..H {for z in 0..D{for x in 0..W{if (x+y+z)%2==0{w.set(x,y,z,1);solids+=1;}}}}
 let mut m=Vec::new();w.mesh(&mut m);
 assert_eq!(m.len(),solids*36);assert_eq!(solids,(W*H*D/2)as usize);
 let bytes=m.len()*size_of::<Vertex>();let capacity=m.capacity()*size_of::<Vertex>();
 println!("checkerboard vertices={}, vertex payload={}B, Vec capacity={}B; not RSS",m.len(),bytes,capacity);
 assert!(capacity>=bytes);assert!(capacity<=bytes.next_power_of_two()*2);
}
