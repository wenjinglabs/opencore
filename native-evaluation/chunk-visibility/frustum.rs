// SPDX-License-Identifier: Apache-2.0
//! Conservative homogeneous clip-space AABB rejection for the finite voxel
//! experiment. True means "possibly visible": uncertainty always retains.
#[derive(Clone,Copy,Debug)]
pub struct Aabb{pub min:[f32;3],pub max:[f32;3]}
// Far below the minimum highp range; independently bound inputs as well as products.
const SAFE_SCALE:f64=1e12;
#[derive(Clone,Copy)]
struct Plane{n:[f64;3],d:f64}
#[derive(Clone,Copy)]
pub struct Frustum{
    planes:[Plane;6],
    // Max absolute coefficient of ORIGINAL rows, not cancelled row sums.
    abs_row_max:[f64;4],
    valid:bool,
}
impl Frustum {
    /// View-projection is OpenGL column-major, maps world [x,y,z,1] to
    /// homogeneous clip coordinates. Clip volume is -w <= x,y,z <= w.
    pub fn from_matrix(m:&[f32;16])->Self{
        let mut f=Self{planes:[Plane{n:[0.;3],d:0.};6],abs_row_max:[0.;4],valid:false};
        if !m.iter().all(|x|x.is_finite()&&f64::from(*x).abs()<=SAFE_SCALE){return f}
        for col in 0..4 {
            f.abs_row_max[col]=(0..4).map(|row|f64::from(m[col*4+row]).abs()).fold(0.,f64::max);
        }
        // Six conservative half-space tests. No normalizing, dividing by w,
        // or projecting eight corners; near/eye-plane crossing is allowed.
        for axis in 0..3 {
            for sign in 0..2 {
                let s=if sign==0{1.0}else{-1.0};
                let coeff=|col:usize|f64::from(m[col*4+3])+s*f64::from(m[col*4+axis]);
                f.planes[axis*2+sign]=Plane{n:[coeff(0),coeff(1),coeff(2)],d:coeff(3)};
            }
        }
        f.valid=true;f
    }

    /// Reject only when every point of the AABB is definitely outside the
    /// SAME clip half-space. This is conservative (false positives allowed).
    /// Includes a deliberately enlarged highp arithmetic margin. Not an
    /// assertion about nonconforming drivers or arbitrary custom vertex shaders.
    #[inline]
    pub fn visible(&self,b:&Aabb)->bool{
        if !self.valid{return true}
        let mut lo=[0.;3];let mut hi=[0.;3];
        let mut scale=self.abs_row_max[3];
        for i in 0..3{
            let a=f64::from(b.min[i]);let z=f64::from(b.max[i]);
            if !a.is_finite()||!z.is_finite()||a>z{return true}
            let extent=a.abs().max(z.abs());if extent>SAFE_SCALE{return true}
            lo[i]=a;hi[i]=z;
            scale+=self.abs_row_max[i]*extent;
        }
        // Bound all original row dot-product contributions first. Extremely
        // large scales are deliberately not culled: shader precision/range
        // and non-finite intermediate results would be unsafe to infer.
        if !scale.is_finite()||scale>SAFE_SCALE{return true}
        // Each w±axis plane has absolute contributions <=2*scale. The
        // 0.1% relative cushion covers normal highp dot-product rounding
        // conservatively; absolute floor retains points near zero/subnormal.
        let margin=0.002*scale+1e-5;
        for p in &self.planes {
            let pick=|axis:usize|if p.n[axis]>=0.{hi[axis]}else{lo[axis]};
            let high=p.d+p.n[0]*pick(0)+p.n[1]*pick(1)+p.n[2]*pick(2);
            if high < -margin{return false}
        }
        true
    }
}
/// Bounds include every possible exposed face, including shared planes.
/// Invalid index returns invalid bounds, which deliberately fail open.
pub fn chunk_bounds(i:usize)->Aabb{
    if i>=4{return Aabb{min:[f32::NAN;3],max:[f32::NAN;3]}}
    let x=(i%2)as f32*16.;let z=(i/2)as f32*16.;
    Aabb{min:[x,0.,z],max:[x+16.,24.,z+16.]}
}
pub fn chunk_mask(m:&[f32;16])->u8{
    let f=Frustum::from_matrix(m);
    let mut mask=0;
    for i in 0..4{if f.visible(&chunk_bounds(i)){mask|=1<<i}}
    mask
}
