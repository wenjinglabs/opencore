#[path="../../voxel-slice/native/world.rs"] mod old;
#[path="../native/world.rs"] mod world;
#[path="../native/mesh.rs"] mod mesh;
use std::collections::BTreeSet;
type Face=([i32;3],usize,i32,[u32;3]);
fn cross(a:[i32;3],b:[i32;3])->[i32;3]{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn expand(out:&mut BTreeSet<Face>,p:[[i32;3];6],c:[u32;3]){
 let area=|tri:usize|{let a=std::array::from_fn(|i|p[tri+1][i]-p[tri][i]);let b=std::array::from_fn(|i|p[tri+2][i]-p[tri][i]);cross(a,b)};
 let aa=area(0); let bb=area(3); let axis=(0..3).find(|&i|aa[i]!=0).unwrap();
 let sign=aa[axis].signum();assert_eq!(bb[axis].signum(),sign);
 for i in 0..3{if i!=axis{assert_eq!(aa[i],0);assert_eq!(bb[i],0)}}
 assert_eq!(p[0],p[3]);assert_eq!(p[2],p[4]);
 let lo:[i32;3]=std::array::from_fn(|i|p.iter().map(|v|v[i]).min().unwrap());
 let hi:[i32;3]=std::array::from_fn(|i|p.iter().map(|v|v[i]).max().unwrap());
 let mut t=(0..3).filter(|&i|i!=axis);let u=t.next().unwrap();let v=t.next().unwrap();
 assert_eq!(lo[axis],hi[axis]); let a=(hi[u]-lo[u])*(hi[v]-lo[v]);assert!(a>0);assert_eq!(aa[axis].abs()+bb[axis].abs(),2*a);
 for i in lo[u]..hi[u]{for j in lo[v]..hi[v]{let mut owned=lo;owned[axis]-=if sign>0{1}else{0};owned[u]=i;owned[v]=j;assert!(out.insert((owned,axis,sign,c)));}}
}
fn check(w:&world::World)->(usize,usize){
 let a=old::World::load(&w.save()).unwrap();let mut oldv=Vec::new();a.mesh(&mut oldv);
 let mut want=BTreeSet::new();for v in oldv.chunks_exact(6){let p=std::array::from_fn(|i|v[i].position.map(|x|{assert_eq!(x,x.trunc());x as i32}));let c=v[0].color.map(f32::to_bits);assert!(v.iter().all(|q|q.color.map(f32::to_bits)==c));expand(&mut want,p,c);}
 let mut got=BTreeSet::new();let mut count=0;let pal=mesh::palette();
 let mut scratch=Vec::new();
 for ch in 0..4{
  mesh::build_chunk(w,ch,&mut scratch);assert_eq!(scratch.len()%6,0);count+=scratch.len();
  let mut inner=BTreeSet::new();
  for v in scratch.chunks_exact(6){
   let code=v[0].data[3];assert!((6..42).contains(&code));
   assert!(v.iter().all(|q|q.data[3]==code));
   let p=std::array::from_fn(|i|[v[i].data[0]as i32,v[i].data[1]as i32,v[i].data[2]as i32]);
   expand(&mut inner,p,pal[code as usize].map(f32::to_bits));
  }
  for k in inner{assert_eq!(k.0[0]/16+2*(k.0[2]/16),ch as i32);assert!(got.insert(k));}
 }
 assert_eq!(got,want);
 mesh::build_chunk(w,usize::MAX,&mut scratch);assert!(scratch.is_empty());
 (oldv.len(),count)
}
fn main(){
 for seed in [0,1,42,0x45a977c1,u32::MAX]{
  let mut w=world::World::new(seed);let (a,b)=check(&w);println!("seed {seed} vertices {a}->{b}");
 }
 let mut w=world::World::new(23);let mut s=123456u64;
 for kind in 0..7{
  for y in 0..24{for z in 0..32{for x in 0..32{
   s^=s<<13;s^=s>>7;s^=s<<17;
   let b=match kind{0=>0,1=>6,2=>if(x+y+z)%2==0{1}else{0},3=>if y<8{1}else{0},4=>if(x+y+z)%2==0{(s%6+1)as u8}else{0},5=>if x==15||x==16||z==15||z==16{1}else{0},_ =>(s%7)as u8};
   w.set(x,y,z,b);
  }}}
  let (a,b)=check(&w);println!("shape {kind} {a}->{b}");
 }
 println!("12 complete scenes exact old face coverage/color bits and CCW area");
}
