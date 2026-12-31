// SPDX-License-Identifier: Apache-2.0
#[path="../section-world/world.rs"]mod world;
#[path="mesh.rs"]mod mesh;
use world::{StateId,SectionView,Neighborhood};
use mesh::{Mesh,build};
use std::collections::BTreeSet;
type Face=([i32;3],u8,u8,u8);
type Deferred=([i32;3],u8);
const DIRS:[[i32;3];6]=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
fn id(n:u8)->StateId{StateId::from_byte(n).unwrap()}
fn idx([x,y,z]:[i32;3])->usize{(x+16*z+256*y)as usize}
fn role(state:u8,face:u8)->u8{match state{9=>if face<2{2}else{1},10=>if face==2||face==3{2}else{1},11=>if face>=4{2}else{1},_=>0}}
fn view(v:SectionView<'_>,p:[i32;3])->u8{match v{SectionView::Uniform(x)=>x.byte(),SectionView::Dense(a)=>a[idx(p)].byte()}}
fn expected(n:&Neighborhood<'_>)->(BTreeSet<Face>,BTreeSet<Deferred>){
 let mut faces=BTreeSet::new();let mut defer=BTreeSet::new();
 for x in 0..16{for y in 0..16{for z in 0..16{
    let p=[x,y,z];let own=view(n.center,p);if own<3{continue}
    for (f,d) in DIRS.iter().enumerate(){
      let q=std::array::from_fn(|a|p[a]+d[a]);let v=if q.iter().all(|&x|(0..16).contains(&x)){Some(view(n.center,q))}
        else{n.neighbors[f].map(|a|view(a,q.map(|x|x.rem_euclid(16))))};
      match v{None=>{assert!(defer.insert((p,f as u8)));},Some(x) if x<3=>{assert!(faces.insert((p,f as u8,own,role(own,f as u8))));},_=>{}}
    }
 }}}
 (faces,defer)
}
fn uv(face:u8)->[usize;2]{if face<2{[2,1]}else if face<4{[0,2]}else{[0,1]}}
fn sub(a:[i32;3],b:[i32;3])->[i32;3]{std::array::from_fn(|i|a[i]-b[i])}
fn cross(a:[i32;3],b:[i32;3])->[i32;3]{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn actual(m:&Mesh)->(BTreeSet<Face>,BTreeSet<Deferred>){
 let mut f=BTreeSet::new();let mut d=BTreeSet::new();
 for q in &m.quads{
  let [x,y,z,w,h,face,state,kind]=q.bytes();
  assert!((0..6).contains(&face)&&w>0&&h>0&&w<=16&&h<=16);assert!(matches!(state,3..=6|9..=11));assert_eq!(kind,role(state,face));
  let a=[x as i32,y as i32,z as i32];let [u,v]=uv(face);let axis=(face/2)as usize;
  let mut b=a;b[u]+=w as i32;let mut c=b;c[v]+=h as i32;let mut e=a;e[v]+=h as i32;
  let corners=q.corners().map(|p|p.map(i32::from));
  let mut sorted=corners;sorted.sort();let mut target=[a,b,c,e];target.sort();assert_eq!(sorted,target);
  assert!(corners.iter().flatten().all(|&x|(0..=16).contains(&x)));
  for [i,j,k] in [[0,1,2],[0,2,3]]{
   let normal=cross(sub(corners[j],corners[i]),sub(corners[k],corners[i]));
   assert_eq!(normal,DIRS[face as usize].map(|n|n*w as i32*h as i32));
  }
  for du in 0..w{for dv in 0..h{
   let mut p=a;p[u]+=du as i32;p[v]+=dv as i32;if face%2==0{p[axis]-=1;}
   assert!(p.iter().all(|&x|(0..16).contains(&x)));
   assert!(f.insert((p,face,state,kind)),"duplicate owned face");
  }}
 }
 for face in 0..6u8{let [u,v]=uv(face);for j in 0..16{for i in 0..16{
    if m.deferred[face as usize][j]&(1u16<<i)!=0{let mut p=[0i32;3];p[(face/2)as usize]=if face%2==0{15}else{0};p[u]=i;p[v]=j as i32;assert!(d.insert((p,face)));}
 }}}
 assert_eq!(d.len(),m.deferred_count()as usize);
 (f,d)
}
fn rnd(r:&mut u64)->u64{*r^=*r<<13;*r^=*r>>7;*r^=*r<<17;*r}
fn check(n:&Neighborhood<'_>,a:&mut Mesh,b:&mut Mesh)->usize{
 let expected=expected(n);build(n,a,false).unwrap();build(n,b,true).unwrap();
 assert_eq!(actual(a),expected);assert_eq!(actual(b),expected);
 assert!(b.quads.len()<=a.quads.len());expected.0.len()+expected.1.len()
}
fn main(){
 let mut rng=0x135f23ba9ac;
 let mut a=Mesh::default();let mut b=Mesh::default();let mut total=0;let mut scenes=0;
 let states=[0,1,2,3,4,5,6,9,10,11];
 let mut dense=[id(0);4096];let mut neigh:[[StateId;4096];6]=[[id(0);4096];6];
 for c in 0..320{
  let mode=c%8;
  for i in 0..4096{
   let x=i%16;let y=i/256;let z=i/16%16;
   let n=match mode{0=>0,1=>if(x+y+z)%2==0{states[(rnd(&mut rng)%7+3)as usize]}else{0},2=>states[(rnd(&mut rng)%10)as usize],
      3=>if x==0||x==15||y==0||y==15||z==0||z==15{9+((x+y+z)%3)as u8}else{0},4=>if y<8{3}else{0},
      5=>if i%89==0{11}else{2},6=>9+(x%3)as u8,_=>6};
   dense[i]=id(n);
   for f in 0..6{neigh[f][i]=id(states[(rnd(&mut rng)%10)as usize]);}
  }
  let center=match c%5{0=>SectionView::Uniform(id(states[(c/5)%10])),_=>SectionView::Dense(&dense)};
  let neighbors=std::array::from_fn(|f|match (c+f)%5{0=>None,1=>Some(SectionView::Uniform(id(2))),2=>Some(SectionView::Uniform(id(11))),
      _=>Some(SectionView::Dense(&neigh[f]))});
  let n=Neighborhood{origin:[-16,96,16],center,neighbors};
  total+=check(&n,&mut a,&mut b);scenes+=1;
 }
 // Unsupported center/neighbor must leave previously built mesh bytes and
 // capacity untouched. Check all unsupported known registry IDs, all 6 faces.
 let supported=Neighborhood{origin:[0,0,0],center:SectionView::Uniform(id(9)),neighbors:[None;6]};
 build(&supported,&mut b,true).unwrap();let snapshot=(b.quads.clone(),b.deferred,b.backing_bytes());
 let mut negatives=0;
 for state in (0..72u8).filter(|s|!matches!(s,0..=6|9..=11)){
   for p in [[0,0,0],[15,15,15],[8,8,8]]{
      dense.fill(id(0));dense[idx(p)]=id(state);let n=Neighborhood{center:SectionView::Dense(&dense),..supported};
      let err=build(&n,&mut b,true).unwrap_err();assert_eq!(err.state,state);assert_eq!(err.local,p);
      assert_eq!((&b.quads,b.deferred,b.backing_bytes()),(&snapshot.0,snapshot.1,snapshot.2));negatives+=1;
   }
   for f in 0..6{
     dense.fill(id(0));let axis=f/2;let mut p=[4,5,6];p[axis]=if f%2==0{15}else{0};dense[idx(p)]=id(11);
     neigh[f].fill(id(0));let mut q=p;q[axis]=if f%2==0{0}else{15};neigh[f][idx(q)]=id(state);
     let n=Neighborhood{origin:[0,0,0],center:SectionView::Dense(&dense),neighbors:std::array::from_fn(|i|if i==f{Some(SectionView::Dense(&neigh[f]))}else{None})};
     let err=build(&n,&mut b,true).unwrap_err();let mut halo=p;halo[axis]=if f%2==0{16}else{-1};
     assert_eq!((err.state,err.local),(state,halo));assert_eq!((&b.quads,b.deferred,b.backing_bytes()),(&snapshot.0,snapshot.1,snapshot.2));negatives+=1;
     // Unsupported neighbor at an unrelated interior cell cannot occlude.
     neigh[f][idx(q)]=id(0);let mut q2=q;q2[axis]=if f%2==0{1}else{14};neigh[f][idx(q2)]=id(state);
     let n=Neighborhood{origin:[0,0,0],center:SectionView::Dense(&dense),neighbors:std::array::from_fn(|i|if i==f{Some(SectionView::Dense(&neigh[f]))}else{None})};
     build(&n,&mut a,true).unwrap();assert_eq!(actual(&a),expected(&n));
   }
 }
 println!("PASS {scenes} varied neighborhoods, {total} exact owned/deferred unit faces (both paths), {negatives} unsupported transactional refusals; unrelated neighbor interiors preserved");
}
