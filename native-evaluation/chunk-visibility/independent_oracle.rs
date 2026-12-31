// SPDX-License-Identifier: Apache-2.0
#[path="frustum.rs"]mod frustum;
use frustum::*;
fn rng(r:&mut u64)->u64{*r^=*r<<13;*r^=*r>>7;*r^=*r<<17;*r}
fn signed(r:&mut u64)->f32{let q=(rng(r)>>32)as i32;q as f32/(i32::MAX as f32)}
fn p64(m:&[f32;16],p:[f32;3])->[f64;4]{
 std::array::from_fn(|row|m[row]as f64*p[0]as f64+m[4+row]as f64*p[1]as f64+m[8+row]as f64*p[2]as f64+m[12+row]as f64)
}
// Two IEEE32 plausible dot-product orders (including FMA), plus
// exact f64 direct corner evaluations independent of support function.
fn p32(m:&[f32;16],p:[f32;3],mode:u8)->[f32;4]{
 std::array::from_fn(|row|{
 let a=m[row];let b=m[4+row];let c=m[8+row];let d=m[12+row];
 match mode{
 0=>((a*p[0]+b*p[1])+c*p[2])+d,
 1=>(a*p[0]+b*p[1])+(c*p[2]+d),
 2=>a.mul_add(p[0],b.mul_add(p[1],c.mul_add(p[2],d))),
 _=>c.mul_add(p[2],a.mul_add(p[0],b.mul_add(p[1],d)))
 }})
}
fn negative(v:[f64;4],axis:usize,negative_sign:bool)->bool{
 let s=if negative_sign{v[3]-v[axis]}else{v[3]+v[axis]};
 s.is_finite()&&s<0.
}
fn oracle_reject(m:&[f32;16],b:&Aabb,r:&mut u64)->bool{
 let mut common=[true;6];
 let mut pts=Vec::new();
 for mask in 0..8usize{pts.push(std::array::from_fn(|i|if mask>>i&1==0{b.min[i]}else{b.max[i]}));}
 // Independently sample interior points; all-points common half-space
 // follows from linearity, so corners are sufficient exact-real proof.
 for _ in 0..8{pts.push(std::array::from_fn(|i|{let t=(signed(r)+1.)*0.5;(b.min[i]as f64+(b.max[i]as f64-b.min[i]as f64)*t as f64)as f32}));}
 for p in pts{
    let a=p64(m,p);
    for face in 0..6{
      common[face]&=negative(a,face/2,face%2==1);
      for mode in 0..4 {let f=p32(m,p,mode);common[face]&=negative(f.map(f64::from),face/2,face%2==1);}
    }
 }
 common.into_iter().any(|b|b)
}
fn main(){
 let mut r=0x8912acb391u64;let mut total=0;let mut rejects=0;
 for iteration in 0..250000{
   let mut m=[0f32;16];
   let scale=10f32.powi((rng(&mut r)%31)as i32-15);
   for x in &mut m{*x=signed(&mut r)*scale;}
   // Cases with cancellation between rows, exact near clip boundaries,
   // zero and negative w, huge coefficients and mixed scales.
   if iteration%5==0{
    for i in 0..4{m[i*4+3]=m[i*4];m[i*4+((iteration%3)+1)%3]+=signed(&mut r)*scale*1e-5;}
   }
   if iteration%7==0{m[15]=1.;m[3]=0.;m[7]=0.;m[11]=0.;}
   let d=10f32.powi((rng(&mut r)%19)as i32-9);
   let lo=std::array::from_fn(|_|signed(&mut r)*d);
   let hi=std::array::from_fn(|i|lo[i]+signed(&mut r).abs()*d);
   let a=Aabb{min:lo,max:hi};
   let f=Frustum::from_matrix(&m);let v=f.visible(&a);total+=1;
   if !v{rejects+=1;assert!(oracle_reject(&m,&a,&mut r),"false reject iter {iteration}: {m:?} {a:?}");}
   let mask=chunk_mask(&m);for i in 0..4{
      let a=chunk_bounds(i);assert_eq!(f.visible(&a),mask&(1<<i)!=0);total+=1;
      if mask&(1<<i)==0{rejects+=1;assert!(oracle_reject(&m,&a,&mut r),"bad chunk {i}, {m:?}");}
   }
 }
 let id=[1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.];
 let f=Frustum::from_matrix(&id);
 for k in 0..3{
   let mut a=Aabb{min:[-0.5;3],max:[0.5;3]};a.min[k]=1.;a.max[k]=2.;assert!(f.visible(&a));a.min[k]=1.000001;assert!(f.visible(&a));a.min[k]=1.1;assert!(!f.visible(&a));
   a.min[k]=-2.;a.max[k]=-1.;assert!(f.visible(&a));a.max[k]=-1.000001;assert!(f.visible(&a));a.max[k]=-1.1;assert!(!f.visible(&a));
 }
 for m in [[f32::NAN;16],[f32::INFINITY;16],[f32::MAX;16],[-f32::MAX;16]]{
   assert_eq!(chunk_mask(&m),15);
 }
 for a in [Aabb{min:[f32::NAN;3],max:[0.;3]},Aabb{min:[1.;3],max:[-1.;3]},Aabb{min:[f32::NEG_INFINITY;3],max:[1.;3]},Aabb{min:[1e30;3],max:[1e31;3]}]{assert!(f.visible(&a));}
 assert!(f.visible(&Aabb{min:[-1e12;3],max:[1e12;3]}));
 println!("PASS {total} independent visibility cases, {rejects} rejects each proven common clip half-plane by exact corners and multiple IEEE32/FMA orders; invalid/near boundaries fail-open");
}
