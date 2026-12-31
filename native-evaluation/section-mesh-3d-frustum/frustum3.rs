// SPDX-License-Identifier: Apache-2.0
//! Exact local-min 3D section AABB homogeneous clip test. Adapted from our
//! earlier 2D streaming-frustum study. Only draw calls may be omitted.
use crate::{owner::{Frame,Key},mesh3::Anchor,diagnostic::Work,packed_gl::CacheWork};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum PlaneId{Left,Right,Bottom,Top,Far}
const PLANES:[PlaneId;5]=[PlaneId::Left,PlaneId::Right,PlaneId::Bottom,PlaneId::Top,PlaneId::Far];
#[derive(Clone,Copy)]struct Plane{c:[f64;4],margin:f64}
impl Plane{
 #[inline]fn extreme(self,lo:[f64;3],hi:[f64;3],max:bool)->f64{let select=|i:usize|if (self.c[i]>=0.)==max{hi[i]}else{lo[i]};self.c[0]*select(0)+self.c[1]*select(1)+self.c[2]*select(2)+self.c[3]}
}
const REL:f64=1./1024.;const ABS:f64=1./1048576.;
pub struct Frustum3{frame:Frame,min:Key,bounds:[i32;3],side_far:[Plane;5],w:Plane,near:Plane}
impl Frustum3{
 /// Only the exact existing committed scene *minimum* anchor is accepted.
 /// A midpoint/foreign/stale anchor or invalid matrix disables culling,
 /// independently of the original renderer's normal error handling.
 pub fn new(m:&[f32;16],f:Frame,a:&Anchor)->Option<Self>{
  if !a.matches(f)||m.iter().any(|&x|!x.is_finite()||x.abs()>1_048_576.){return None}
  let mut keys=f.keys();let min=keys.next()?;let max=keys.last().unwrap_or(min);if a.key()!=min{return None}
  let d=[max.x.checked_sub(min.x)?,max.y.checked_sub(min.y)?,max.z.checked_sub(min.z)?];
  if !(0..=6).contains(&d[0])||!(0..=7).contains(&d[1])||d[0]!=d[2]||d[0]%2!=0{return None}
  let bounds=d.map(|x|(x+1)*16);
  // Exact GPU section offset for real min anchor: integer, nonnegative,
  // <=112 in X/Z and <=128 including max Y face. No global float subtraction.
  if a.offset(min).ok()!=Some([0.;3])||a.offset(max).ok()!=Some(d.map(|x|(x*16)as f32)){return None}
  let row=|i:usize|std::array::from_fn::<_,4,_>(|j|f64::from(m[4*j+i]));let w=row(3);let weights=[f64::from(bounds[0]),f64::from(bounds[1]),f64::from(bounds[2]),1.];
  let mag=|r:[f64;4]|r.into_iter().zip(weights).map(|(a,b)|a.abs()*b).sum::<f64>();let wm=mag(w);
  // Bound on absolute terms before cancellation, wider than f32 arithmetic
  // error in these small local coordinates; actual shader/driver separately
  // verified on Mesa, not universal physical device proof.
  let plane=|r:[f64;4],sign:f64|Plane{c:std::array::from_fn(|i|w[i]+sign*r[i]),margin:REL*(wm+mag(r))+ABS};
  Some(Self{frame:f,min,bounds,side_far:[plane(row(0),1.),plane(row(0),-1.),plane(row(1),1.),plane(row(1),-1.),plane(row(2),-1.)],w:Plane{c:w,margin:REL*wm+ABS},near:plane(row(2),1.)})
 }
 fn aabb(&self,k:Key)->Option<([f64;3],[f64;3])>{
  if !self.frame.contains(k){return None}let d=[k.x.checked_sub(self.min.x)?.checked_mul(16)?,k.y.checked_sub(self.min.y)?.checked_mul(16)?,k.z.checked_sub(self.min.z)?.checked_mul(16)?];
  for i in 0..3{if d[i]<0||d[i].checked_add(16)?>self.bounds[i]{return None}}
  let lo=d.map(f64::from);let hi=lo.map(|v|v+16.);Some((lo,hi))
 }
 /// Affine plane support extreme equals testing all eight AABB corners.
 /// Camera section, near/w boundary/intersection/behind/uncertain stay in
 /// draw set. No culling on near plane even if wholly behind it.
 pub fn classify(&self,k:Key)->Option<PlaneId>{
  let(lo,hi)=self.aabb(k)?;
  if self.w.extreme(lo,hi,false)<=self.w.margin||self.near.extreme(lo,hi,false)<=self.near.margin{return None}
  for(i,p)in self.side_far.iter().enumerate(){if p.extreme(lo,hi,true)< -p.margin{return Some(PLANES[i])}}None
 }
 pub fn backing_bytes(&self)->usize{std::mem::size_of::<Self>()}
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct Counters{pub enabled:bool,pub sections:usize,pub culled_boxes:usize,pub skipped_draws:usize,pub skipped_vertices:usize,pub planes:[usize;5]}
impl Counters{
 pub fn new(enabled:bool)->Self{Self{enabled,..Default::default()}}
 /// Counters bounded by 392 actual sections / 147456 vertices per section.
 /// Only this classification decides whether to issue *draw*. All upstream
 /// mesh/cache/signatures and GL uploads stay unchanged even for culled boxes.
 pub fn test(&mut self,f:Option<&Frustum3>,k:Key,vertices:usize)->bool{self.sections+=1;if let Some(plane)=f.and_then(|f|f.classify(k)){self.culled_boxes+=1;self.planes[PLANES.iter().position(|p|*p==plane).unwrap()]+=1;if vertices!=0{self.skipped_draws+=1;self.skipped_vertices+=vertices;}true}else{false}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct DiagnosticCullWork{pub work:Work,pub cull:Counters}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct CacheCullWork{pub work:CacheWork,pub cull:Counters}
