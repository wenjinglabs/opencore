// SPDX-License-Identifier: Apache-2.0
mod frustum;
use frustum::{Frustum,PlaneId};
const PLANES:[PlaneId;5]=[PlaneId::Left,PlaneId::Right,PlaneId::Bottom,PlaneId::Top,PlaneId::Far];
const CS:[(usize,f64);5]=[(0,1.),(0,-1.),(1,1.),(1,-1.),(2,-1.)];
fn corners(o:[f32;3])->[[f64;4];8]{
 std::array::from_fn(|i|[f64::from(o[0])+if i&1!=0{16.}else{0.},f64::from(o[1])+if i&2!=0{16.}else{0.},f64::from(o[2])+if i&4!=0{16.}else{0.},1.])
}
fn independent(m:&[f32;16],r:i32,o:[f32;3])->Option<PlaneId>{
 let mag=[(r+1)as f64*16.,16.,(r+1)as f64*16.,1.];
 let mut clip=[[0f64;4];8];let mut lim=[0f64;4];
 for i in 0..4{for j in 0..4{lim[i]+=f64::from(m[4*j+i]).abs()*mag[j];}}
 for (k,p)in corners(o).iter().enumerate(){
  for i in 0..4{clip[k][i]=(0..4).map(|j|f64::from(m[j*4+i])*p[j]).sum();}
 }
 let margin=|i:usize|((lim[i]+lim[3])/1024.)+1./1048576.;
 if clip.iter().any(|v|v[3]<=lim[3]/1024.+1./1048576.||v[3]+v[2]<=margin(2)){return None}
 for(i,(row,sign))in CS.into_iter().enumerate(){
  if clip.iter().all(|v|v[3]+sign*v[row]< -margin(row)){return Some(PLANES[i]);}
 }
 None
}
fn checked(m:&[f32;16],r:i32,o:[f32;3],counts:&mut [usize;6]){
 let f=Frustum::new(m,r).unwrap();
 let a=f.classify(o);let b=independent(m,r,o);assert_eq!(a,b,"corner oracle {m:?} {o:?}");
 if let Some(p)=a{
  let i=PLANES.iter().position(|&x|x==p).unwrap();counts[i]+=1;
  let (row,sign)=CS[i];
  for v in corners(o){
   let v=v.map(|n|n as f32);
   let dot=|i:usize,mode:bool|{
    if mode{m[i].mul_add(v[0],m[4+i].mul_add(v[1],m[8+i].mul_add(v[2],m[12+i]*v[3])))}
    else{m[i]*v[0]+m[4+i]*v[1]+m[8+i]*v[2]+m[12+i]*v[3]}
   };
   for mode in [false,true]{
    let w=dot(3,mode);let z=dot(2,mode);assert!(w>0.&&w+z>0.);
    assert!(w+sign as f32*dot(row,mode)<0.,"float rounded corner");
   }
  }
 }else{counts[5]+=1;}
}
fn rng(s:&mut u64)->u32{*s=s.wrapping_mul(6364136223846793005).wrapping_add(1);(*s>>32)as u32}
fn main(){
 let mut counts=[0usize;6];let mut state=77u64;
 let mut m=[0f32;16];m[15]=1.;
 // Exact and near-margin boundaries; constant homogeneous points.
 m[12]=1.001;assert!(!Frustum::new(&m,0).unwrap().culled([0.;3]));
 m[12]=1.01;assert_eq!(Frustum::new(&m,0).unwrap().classify([0.;3]),Some(PlaneId::Right));
 for p in [-1.001,1.001,-1.,1.]{m[12]=p;checked(&m,0,[0.;3],&mut counts);}
 for (i,(row,sign))in CS.into_iter().enumerate(){
  let mut m=[0f32;16];m[15]=1.;m[12+row]=-2.*sign as f32;
  assert_eq!(Frustum::new(&m,0).unwrap().classify([0.;3]),Some(PLANES[i]));checked(&m,0,[0.;3],&mut counts);
 }
 // Even a box definitely outside X is kept when near/behind w/near.
 m[12]=9.;m[14]=-1.;assert!(!Frustum::new(&m,0).unwrap().culled([0.;3]));
 m[14]=0.;m[15]=0.;assert!(!Frustum::new(&m,0).unwrap().culled([0.;3]));
 m[15]=-1.;assert!(!Frustum::new(&m,0).unwrap().culled([0.;3]));
 m[15]=1.;m[2]=-1.;assert!(!Frustum::new(&m,0).unwrap().culled([0.;3]));
 let f=Frustum::new(&[0.;16],0).unwrap();assert!(!f.culled([0.;3]));assert!(!f.culled([-16.,0.,0.]));
 for o in [[f32::NAN,0.,0.],[0.,0.,f32::INFINITY],[1.,0.,0.],[0.,1.,0.],[32.,0.,0.]]{assert!(!f.culled(o))}
 for bad in [f32::NAN,f32::INFINITY,2_000_000.]{let mut m=[0.;16];m[3]=bad;assert!(Frustum::new(&m,3).is_none());}
 assert!(Frustum::new(&[0.;16],-1).is_none());assert!(Frustum::new(&[0.;16],4).is_none());
 // Diverse matrices and every signed local box for radii0..3. w/z
 // sprinkled around projective near and strongly positive w.
 for i in 0..20_000{
  let r=i%4;
  let mut m=[0f32;16];
  let scale=match i%10{0=>1e-6,1=>1e4,2=>1e-3,_=>1.};
  for x in &mut m{*x=((rng(&mut state)%20001)as i32-10000)as f32/10000.*scale;}
  if i%3==0{m[3]=0.;m[7]=0.;m[11]=0.;m[15]=32.*scale;m[14]=0.;}
  if i%7==0{m[15]=0.0001*scale;}
  for x in -r..=r{for z in -r..=r{checked(&m,r,[16.*x as f32,0.,16.*z as f32],&mut counts);}}
 }
 println!("PASS {} support-box versus all8-corner cases, {:?} left/right/bottom/top/far/visible, all culled corners negative under f32 sequential+FMA, near/nonfinite/invalid conservative, table {} B",counts.iter().sum::<usize>(),counts,Frustum::new(&[0.;16],0).unwrap().backing_bytes());
}
