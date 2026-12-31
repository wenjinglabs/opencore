// SPDX-License-Identifier: Apache-2.0
//! Exact horizontal neighbor classification certificates for same center
//! stamp and same policy. No probabilistic hash or raw-cell mutation.
use crate::{owner::{Key,View},mesh::{self,Palette,Signature,Kind,Error},section_play::{Session,LookupCache}};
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
pub struct Certificate{signature:Signature,borders:[Border;4]}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Check{pub reusable:bool,pub scanned:usize,pub changed:usize}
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
impl Certificate{
    /// Capture only after an exact completed mesh build under immutable
    /// current owner views. No retained cell borrow or second payload.
    fn capture_with<'a>(p:&Palette,s:&Signature,mut get:impl FnMut(Key)->Option<View<'a>>)->Result<(Self,usize),Error>{
        if !center_ok(p,s,&mut get){return Err(Error::Policy)}
        let mut borders=[Border::default();4];let mut scanned=0;
        for (i,face)in FACES.into_iter().enumerate(){
            borders[i]=read(p,s,face,&mut get)?;
            scanned+=usize::from(s.neighbors[face].is_some());
        }
        Ok((Self{signature:*s,borders},scanned))
    }
    pub fn signature(&self)->&Signature{&self.signature}
    /// Current signature must be obtained from exact live mesh::signature.
    /// The associated old signature is private, never supplied by caller.
    /// Only update it after every changed present border compares exactly.
    fn refresh_with<'a>(&mut self,p:&Palette,new:&Signature,mut get:impl FnMut(Key)->Option<View<'a>>)->Result<Check,Error>{
        let old=&self.signature;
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
        self.signature=*new;Ok(Check{reusable:true,scanned,changed})
    }
    /// Only actual immutable Session inputs; no externally supplied new
    /// signature/View callback can claim a stale cache hit. The exact built
    /// signature is verified against live center and all border views.
    pub fn capture_session<const STRIPS:bool,C:LookupCache>(s:&Session<'_,STRIPS,C>,p:&Palette,built:&Signature)->Result<(Self,usize),Error>{
        Self::capture_with(p,built,|k|s.view(k))
    }
    pub fn refresh_session<const STRIPS:bool,C:LookupCache>(&mut self,s:&Session<'_,STRIPS,C>,p:&Palette)->Result<Check,Error>{
        let now=mesh::signature(s,p,self.signature.center.key)?;
        self.refresh_with(p,&now,|k|s.view(k))
    }
    /// Test-only adapter for the actual checked Owner without gameplay.
    #[cfg(cert_oracle)]
    pub fn capture_owner<const STRIPS:bool>(w:&crate::owner::Owner<'_,STRIPS>,p:&Palette,key:Key)->Result<(Self,usize),Error>{
        let sig=owner_signature(w,p,key)?;Self::capture_with(p,&sig,|k|w.view(k))
    }
    #[cfg(cert_oracle)]
    pub fn refresh_owner<const STRIPS:bool>(&mut self,w:&crate::owner::Owner<'_,STRIPS>,p:&Palette)->Result<Check,Error>{
        let sig=owner_signature(w,p,self.signature.center.key)?;self.refresh_with(p,&sig,|k|w.view(k))
    }
    pub fn extra_bytes(&self)->usize{size_of::<Self>()-size_of::<Signature>()}
}
#[cfg(cert_oracle)]
fn owner_signature<const STRIPS:bool>(w:&crate::owner::Owner<'_,STRIPS>,p:&Palette,key:Key)->Result<Signature,Error>{
    let c=w.view(key).ok_or(Error::Missing)?;
    if c.fingerprint!=p.fingerprint(){return Err(Error::Policy)}
    Ok(Signature{center:c.stamp,neighbors:std::array::from_fn(|f|neighbor(key,f).and_then(|k|w.view(k).map(|v|v.stamp))),policy:p.fingerprint()})
}
const _:()=assert!(size_of::<Certificate>()-size_of::<Signature>()==256);
