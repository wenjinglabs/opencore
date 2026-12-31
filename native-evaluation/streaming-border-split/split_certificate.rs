// SPDX-License-Identifier: Apache-2.0
//! Cold exact border masks for private split cache. No signature duplicated.
//! Only parent renderer can pair masks with its hot metadata, and it
//! obtains current actual Session signature before any comparison.
use crate::{owner::{Key,View},mesh::{Palette,Signature,Kind,Error},section_play::{Session,LookupCache}};
const FACES:[usize;4]=[0,1,4,5];
#[derive(Clone,Copy,Debug,PartialEq,Eq,Default)]
struct Border{air:[u64;4],opaque:[u64;4]}
impl Border{
    fn read(c:&[u16;4096],face:usize,p:&Palette)->Self{
        let mut b=Self::default();
        for y in 0..16{for u in 0..16{
            // Exact adjacent cell for each horizontal center boundary.
            let i=match face{
                0=>y*256+u*16,       // +X neighbor, local x=0
                1=>y*256+u*16+15,   // -X neighbor, local x=15
                4=>y*256+u,         // +Z neighbor, local z=0
                5=>y*256+240+u,     // -Z neighbor, local z=15
                _=>unreachable!()
            };
            let bit=y*16+u;let mask=1u64<<(bit%64);
            match p.kind(c[i]){
                Kind::Air=>b.air[bit/64]|=mask,
                Kind::Solid(_)=>b.opaque[bit/64]|=mask,
                Kind::Unsupported=>{},
            }
        }}b
    }
}
/// Present vs missing is retained in the authoritative Signature's Option
/// stamps. Present + neither mask bit means unsupported (not air/solid).
/// Different approved opaque colors have identical neighbor occlusion.
#[derive(PartialEq,Eq)]
pub(super) struct ColdBorders{borders:[Border;4]}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct Check{pub reusable:bool,pub scanned:usize,pub changed:usize}
fn neighbor(k:Key,face:usize)->Option<Key>{
    match face{
        0=>k.x.checked_add(1).map(|x|Key{x,z:k.z}),
        1=>k.x.checked_sub(1).map(|x|Key{x,z:k.z}),
        4=>k.z.checked_add(1).map(|z|Key{x:k.x,z}),
        5=>k.z.checked_sub(1).map(|z|Key{x:k.x,z}),
        _=>None,
    }
}
fn read<'a>(p:&Palette,s:&Signature,face:usize,get:&mut impl FnMut(Key)->Option<View<'a>>)->Result<Border,Error>{
    let view=neighbor(s.center.key,face).and_then(get);
    match (s.neighbors[face],view){
        (None,None)=>Ok(Border::default()),
        (Some(stamp),Some(v)) if v.stamp==stamp&&stamp.window==s.center.window&&
            Some(stamp.key)==neighbor(s.center.key,face)&&v.fingerprint==s.policy&&v.fingerprint==p.fingerprint()=>
            Ok(Border::read(v.cells,face,p)),
        _=>Err(Error::Policy),
    }
}
fn center_ok<'a>(p:&Palette,s:&Signature,get:&mut impl FnMut(Key)->Option<View<'a>>)->bool{
    s.policy==p.fingerprint()&&s.neighbors[2].is_none()&&s.neighbors[3].is_none()&&
    get(s.center.key).is_some_and(|v|v.stamp==s.center&&v.fingerprint==s.policy)
}
impl ColdBorders{
    /// Capture only after an exact completed mesh build under immutable
    /// current owner views. No retained cell borrow or second payload.
    fn capture_with<'a>(p:&Palette,s:&Signature,mut get:impl FnMut(Key)->Option<View<'a>>)->Result<(Self,usize),Error>{
        if !center_ok(p,s,&mut get){return Err(Error::Policy)}
        let mut borders=[Border::default();4];let mut scanned=0;
        for (i,face)in FACES.into_iter().enumerate(){
            borders[i]=read(p,s,face,&mut get)?;
            scanned+=usize::from(s.neighbors[face].is_some());
        }
        Ok((Self{borders},scanned))
    }
    // Private parent cache guarantees association via parallel vectors.
    // Current signature is derived from the same immutable live Session.
    fn check_with<'a>(&self,p:&Palette,old:&Signature,new:&Signature,mut get:impl FnMut(Key)->Option<View<'a>>)->Result<Check,Error>{
        if old.center!=new.center||old.policy!=new.policy||new.policy!=p.fingerprint()||
            old.neighbors[2].is_some()||old.neighbors[3].is_some()||
            new.neighbors[2].is_some()||new.neighbors[3].is_some(){
            return Ok(Check{reusable:false,scanned:0,changed:0})
        }
        if old==new{return Ok(Check{reusable:true,scanned:0,changed:0})}
        if !center_ok(p,new,&mut get){return Err(Error::Policy)}
        let mut scanned=0;let mut changed=0;
        for (i,face)in FACES.into_iter().enumerate(){
            if old.neighbors[face]==new.neighbors[face]{continue}
            changed+=1;
            // Availability is exact, even though missing/unsupported both
            // defer a face today. Do not treat newly arriving as old unknown.
            if old.neighbors[face].is_none()||new.neighbors[face].is_none(){
                return Ok(Check{reusable:false,scanned,changed})
            }
            let b=read(p,new,face,&mut get)?;scanned+=1;
            if b!=self.borders[i]{return Ok(Check{reusable:false,scanned,changed})}
        }
        Ok(Check{reusable:true,scanned,changed})
    }
    pub(super) fn capture_session<const STRIPS:bool,C:LookupCache>(s:&Session<'_,STRIPS,C>,p:&Palette,built:&Signature)->Result<(Self,usize),Error>{
        Self::capture_with(p,built,|k|s.view(k))
    }
    pub(super) fn check_session<const STRIPS:bool,C:LookupCache>(&self,s:&Session<'_,STRIPS,C>,p:&Palette,old:&Signature,new:&Signature)->Result<Check,Error>{
        self.check_with(p,old,new,|k|s.view(k))
    }
}
const _:()=assert!(size_of::<ColdBorders>()==256);
