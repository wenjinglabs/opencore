// SPDX-License-Identifier: Apache-2.0
//! Conservative section-local AABB homogeneous clip test. This is a
//! draw-only experiment; uncertain, near-plane or invalid cases stay visible.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum PlaneId{Left,Right,Bottom,Top,Far}
#[derive(Clone,Copy,Debug)]
struct Plane{c:[f64;4],margin:f64}
impl Plane{
    #[inline]fn extreme(self,lo:[f64;3],hi:[f64;3],maximum:bool)->f64{
        let pick=|i:usize|if (self.c[i]>=0.)==maximum{hi[i]}else{lo[i]};
        self.c[0]*pick(0)+self.c[1]*pick(1)+self.c[2]*pick(2)+self.c[3]
    }
    #[inline]fn max(self,lo:[f64;3],hi:[f64;3])->f64{self.extreme(lo,hi,true)}
    #[inline]fn min(self,lo:[f64;3],hi:[f64;3])->f64{self.extreme(lo,hi,false)}
}
/// Deliberately wide margin on complete absolute term sums, not on a
/// potentially cancelled clip-coordinate result. 2^-10 relative +2^-20
/// absolute is much wider than ordinary highp float roundoff; device shader
/// precision/driver correctness still requires actual target verification.
const REL:f64=1./1024.;
const ABS:f64=1./1048576.;
pub struct Frustum{
    side_far:[Plane;5],w:Plane,near:Plane,bound:f64,
}
impl Frustum{
    pub fn new(m:&[f32;16],radius:i32)->Option<Self>{
        if !(0..=3).contains(&radius)||m.iter().any(|&v|!v.is_finite()||v.abs()>1_048_576.){return None}
        // Vertices and anchor offsets are exact integer f32 in this bounded
        // local frame; no far-world subtraction. Full box corners 0..16.
        let bound=16.0*f64::from(radius+1);
        let row=|i:usize|std::array::from_fn::<_,4,_>(|j|f64::from(m[4*j+i]));
        let w=row(3);
        let weights=[bound,16.,bound,1.];
        let mag=|r:[f64;4]|r.into_iter().zip(weights).map(|(a,b)|a.abs()*b).sum::<f64>();
        let wm=mag(w);
        let plane=|r:[f64;4],sign:f64|{
            Plane{c:std::array::from_fn(|i|w[i]+sign*r[i]),margin:REL*(wm+mag(r))+ABS}
        };
        Some(Self{side_far:[plane(row(0),1.),plane(row(0),-1.),plane(row(1),1.),plane(row(1),-1.),plane(row(2),-1.)],
            w:Plane{c:w,margin:REL*wm+ABS},near:plane(row(2),1.),bound})
    }
    fn bounds(&self,o:[f32;3])->Option<([f64;3],[f64;3])>{
        if o[1]!=0.||[o[0],o[2]].iter().any(|&v|!v.is_finite()||v%16.!=0.){return None}
        let lo=o.map(f64::from);let hi=lo.map(|x|x+16.);
        if lo[0]<16.-self.bound||lo[2]<16.-self.bound||hi[0]>self.bound||hi[2]>self.bound{return None}
        Some((lo,hi))
    }
    /// AABB support-point maximum equals max over all 8 corners for an
    /// affine homogeneous plane. Skip only if even that maximum is strictly
    /// below the negative conservative margin. All boxes touching/crossing
    /// w=0 or the near plane are deliberately retained, including behind.
    pub fn classify(&self,o:[f32;3])->Option<PlaneId>{
        let(lo,hi)=self.bounds(o)?;
        if self.w.min(lo,hi)<=self.w.margin||self.near.min(lo,hi)<=self.near.margin{return None}
        for(i,p)in self.side_far.iter().enumerate(){
            if p.max(lo,hi) < -p.margin{return Some([PlaneId::Left,PlaneId::Right,PlaneId::Bottom,PlaneId::Top,PlaneId::Far][i])}
        }
        None
    }
    pub fn culled(&self,o:[f32;3])->bool{self.classify(o).is_some()}
    pub fn backing_bytes(&self)->usize{size_of::<Self>()}
}
