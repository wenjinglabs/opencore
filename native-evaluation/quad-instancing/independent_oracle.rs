#[path="../voxel-opt/native/world.rs"] mod world;
#[path="../voxel-opt/native/mesh.rs"] mod packed;
#[path="quad_mesh.rs"] mod quad;
use world::World;
fn cmp(w:&World,c:usize,a:&mut Vec<packed::PackedVertex>,b:&mut Vec<quad::Quad>) {
 packed::build_chunk(w,c,a);quad::build_chunk(w,c,b);
 assert_eq!(a.len(),b.len()*6,"vertex count chunk {c}");
 for (i,q) in b.iter().enumerate(){
  let [x,y,z,code,du,dv,pad1,pad2]=q.data;
  assert!((6..42).contains(&code)&&du>0&&dv>0&&pad1==0&&pad2==0);
  let f=code%6;let axis=f/2;let base=[x as i32,y as i32,z as i32];
  // Separately reconstruct six vertices from coordinate corner min/max,
  // triangle corner bit sequence for original packed winding.
  let (u,v)=match axis{0=>(1,2),1=>(0,2),_=>(0,1)};
  let seq: [u8;6]=match f{
   0|3=>[0,1,3,0,3,2],1|2=>[2,3,1,2,1,0],
   4=>[1,3,2,1,2,0],5=>[0,2,3,0,3,1],_=>unreachable!()
  };
  let own=seq.map(|k|{let mut p=base;if k&1!=0{p[u]+=du as i32;}if k&2!=0{p[v]+=dv as i32;}
   assert!(p[0]<=32&&p[1]<=24&&p[2]<=32);[p[0]as u8,p[1]as u8,p[2]as u8,code]});
  assert_eq!(q.expand(),Some(own));
  for j in 0..6 {assert_eq!(a[i*6+j].data,own[j]);}
 }
}
fn main() {
 let mut pairs=0; let mut vertices=0;
 let(mut a,mut b)=(Vec::new(),Vec::new());
 for seed in 0..24u32 {
  let mut w=World::new(seed.wrapping_mul(0x9e3779b9));let mut rng=seed as u64|1;
  for mode in 0..8 {
    for y in 0..24 {for z in 0..32 {for x in 0..32 {
      rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;
      let value=match mode{
       0=>w.get(x,y,z),1=>0,2=>6,3=>if(x+y+z)%2==0{(rng%6+1)as u8}else{0},
       4=>if [0,15,16,31].contains(&x)||[0,15,16,31].contains(&z)||[0,23].contains(&y){(rng%6+1)as u8}else{0},
       5=>if y==0||y==23{(rng%6+1)as u8}else{0},
       6=>if rng&7==0{(rng%6+1)as u8}else{0},
       _=>(rng%7)as u8
      };
      w.set(x,y,z,value);
    }}}
    for c in [3,0,2,1,4,usize::MAX] {cmp(&w,c,&mut a,&mut b);vertices+=a.len();pairs+=1;}
    let saved=w.save();let w2=World::load(&saved).unwrap();assert_eq!(saved,w2.save());for c in 0..4{cmp(&w2,c,&mut a,&mut b);pairs+=1;vertices+=a.len();}
    for (x,y,z) in [(0,0,0),(31,23,31),(15,0,15),(16,23,16),(15,23,16),(16,0,15)] {
      let v=w.get(x,y,z);assert!(w.set(x,y,z,(v+1)%7));
      for c in 0..4{cmp(&w,c,&mut a,&mut b);pairs+=1;vertices+=a.len();}
    }
  }
 }
 let mut invalid=0usize;
 for face in 0..6 {
  for code in [6+face,36+face] {
   let original=[0,0,0,code,1,1,0,0];
   assert!(quad::Quad{data:original}.valid());
   // Attack each individual field with all bytes: independent validity.
   for field in 0..8{for val in 0..=u8::MAX{
    let mut d=original;d[field]=val;let q=quad::Quad{data:d};
    let [x,y,z,c,du,dv,a,b]=d;let axis=(c%6)/2;let p=[x as u16,y as u16,z as u16];let limit=[32,24,32];
    let (u,v)=match axis{0=>(1,2),1=>(0,2),_=>(0,1)};
    let valid=(6..42).contains(&c)&&du>0&&dv>0&&a==0&&b==0&&p.into_iter().zip(limit).all(|(a,b)|a<=b)
     &&p[u]+du as u16<=limit[u]&&p[v]+dv as u16<=limit[v];
    assert_eq!(q.valid(),valid);assert_eq!(q.expand().is_some(),valid);if !valid{invalid+=1}
   }}
  }
 }
 println!("PASS {pairs} exact chunk rebuilds, {vertices} ordered vertices (independent expansion), {invalid} malformed descriptors rejected");
}
