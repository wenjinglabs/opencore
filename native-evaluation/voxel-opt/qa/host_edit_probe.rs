// Release-like matched host CPU-time diagnostic; not phone FPS or whole-app memory.
#[path="baseline_world.rs"]mod baseline;
#[path="../native/world.rs"]mod world;
#[path="../native/mesh.rs"]mod mesh;
use std::hint::black_box;
use std::os::raw::c_long;
#[repr(C)] struct Ts{sec:c_long,nsec:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,t:*mut Ts)->i32;}
fn ns()->u64{let mut t=Ts{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.nsec as u64}
const N:usize=32;
fn a(p:[i32;3])->(u64,usize){
 let mut w=baseline::World::new(91);let mut v=Vec::new();w.mesh(&mut v);
 let t=ns();for i in 0..N{assert!(w.set(p[0],p[1],p[2],if i%2==0{3}else{0}));w.mesh(&mut v);black_box(v.as_slice());}
 (ns()-t,v.capacity()*size_of::<baseline::Vertex>())
}
fn b(p:[i32;3])->(u64,usize,usize){
 let mut w=world::World::new(91);let mut v:[Vec<mesh::PackedVertex>;4]=std::array::from_fn(|_|Vec::new());
 let mut rev:[u64;4]=std::array::from_fn(|i|w.chunk_revision(i).unwrap());for i in 0..4{mesh::build_chunk(&w,i,&mut v[i]);}
 let mut rebuilds=0;let t=ns();for i in 0..N{assert!(w.set(p[0],p[1],p[2],if i%2==0{3}else{0}));
  for c in 0..4{let r=w.chunk_revision(c).unwrap();if rev[c]!=r{mesh::build_chunk(&w,c,&mut v[c]);rev[c]=r;rebuilds+=1;}black_box(v[c].as_slice());}}
 (ns()-t,v.iter().map(|v|v.capacity()*size_of::<mesh::PackedVertex>()).sum(),rebuilds)
}
fn main(){
 println!("case,order,edits,a_cpu_ns,b_cpu_ns,a_scratch_bytes,b_scratch_bytes,b_rebuilds");
 for (label,p) in [("interior",[4,23,4]),("seam",[15,23,4]),("corner",[15,23,15])]{
  let _=a(p);let _=b(p);
  for pair in 0..8{let (av,bv,order)=if pair%2==0{(a(p),b(p),"AB")}else{let bv=b(p);(a(p),bv,"BA")};
   println!("{label},{order},{N},{},{},{},{},{}",av.0,bv.0,av.1,bv.1,bv.2);}
 }
}
