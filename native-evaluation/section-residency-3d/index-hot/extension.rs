// SPDX-License-Identifier: Apache-2.0
// Temporary exact pinned planner addition; no mutation API.
/// Borrowed hot lookup view: signed modulo residues computed once for
/// the immutable current Frame. A borrow prevents Window moves/edits
/// before the view is dropped. Full owner/key checks preserved.
pub struct HotLookup<'a>{window:&'a Window,min_x:i32,max_x:i32,min_z:i32,max_z:i32,min_y:i32,end_y:i32,side:i32,height:i32,base_x:i32,base_z:i32,base_y:i32}
impl Window{
    /// Benchmark-only exact original get body, same inline opportunity
    /// as specialized view. Actual frozen original source unchanged.
    #[inline(always)]pub fn get_inline_baseline(&self,k:Key)->Option<Entry>{
        if !self.frame.contains(k){return None}
        self.slots[self.frame.shape.index(k)].filter(|e|e.owner_id==self.owner_id&&e.key==k)
    }
    pub fn hot_lookup(&self)->HotLookup<'_>{
        let f=self.frame;let r=i32::from(f.shape.r);let side=f.shape.side();let height=i32::from(f.shape.h);
        let min_x=f.x-r;let min_z=f.z-r;let min_y=f.y;
        HotLookup{window:self,min_x,max_x:f.x+r,min_z,max_z:f.z+r,min_y,end_y:min_y+height,side,height,
            base_x:min_x.rem_euclid(side),base_z:min_z.rem_euclid(side),base_y:min_y.rem_euclid(height)}
    }
}
impl HotLookup<'_>{
    #[inline]fn wrap(v:i32,dim:i32)->i32{if v>=dim{v-dim}else{v}}
    #[inline]pub fn get(&self,k:Key)->Option<Entry>{
        if k.x<self.min_x||k.x>self.max_x||k.z<self.min_z||k.z>self.max_z||k.y<self.min_y||k.y>=self.end_y{return None}
        // All subtractions now bounded small, no extreme signed overflow.
        let x=Self::wrap(self.base_x+(k.x-self.min_x),self.side);
        let z=Self::wrap(self.base_z+(k.z-self.min_z),self.side);
        let y=Self::wrap(self.base_y+(k.y-self.min_y),self.height);
        let index=((y*self.side+z)*self.side+x)as usize;
        self.window.slots[index].filter(|e|e.owner_id==self.window.owner_id&&e.key==k)
    }
}
#[cfg(test)]mod hot_tests{
use super::*;
#[test]fn exact_signed_all_shapes_and_extreme_misses(){
    let mut seed=0xa93u32;fn r(x:&mut u32)->u32{*x^=*x<<13;*x^=*x>>17;*x^=*x<<5;*x}
    for rad in 0..=3{for h in 1..=8{let s=Shape::new(rad,h).unwrap();for (x,z,y)in [(-1,-2,-64),(0,0,0),(1_875_000-i32::from(rad),-1_875_000+i32::from(rad),63-i32::from(h)+1)]{
        let f=Frame::new(s,x,z,y).unwrap();let tags:Vec<_>=f.keys().map(|k|k.x as u32^k.y as u32^k.z as u32).collect();let w=Window::new(f,&tags,2*s.count()).unwrap();let view=w.hot_lookup();
        for k in f.keys(){assert_eq!(view.get(k),w.get(k));assert_eq!(w.get_inline_baseline(k),w.get(k))}
        for _ in 0..1000{let k=Key{x:r(&mut seed)as i32,y:r(&mut seed)as i32,z:r(&mut seed)as i32};assert_eq!(view.get(k),w.get(k))}
        for x in [i32::MIN,i32::MAX]{for y in [i32::MIN,i32::MAX]{for z in [i32::MIN,i32::MAX]{assert_eq!(view.get(Key{x,y,z}),None)}}}
    }}}
}
#[test]fn recreate_after_exact_move(){
    let s=Shape::new(3,8).unwrap();let f=Frame::new(s,-10,10,-6).unwrap();let tags:Vec<_>=f.keys().map(|k|k.x as u32^k.y as u32^k.z as u32).collect();
    let mut w=Window::new(f,&tags,2*s.count()).unwrap();
    for n in 0..100{
        let q=Frame::new(s,-10+n,10-n,-6+n%10).unwrap();
        if q!=w.frame(){let t=w.begin(q).unwrap();for k in w.incoming(t).unwrap().to_vec(){w.stage(t,k,k.x as u32^k.y as u32^k.z as u32).unwrap()}w.commit(t).unwrap()}
        let view=w.hot_lookup();for k in q.keys(){assert_eq!(view.get(k),w.get(k))}
    }
}
}
