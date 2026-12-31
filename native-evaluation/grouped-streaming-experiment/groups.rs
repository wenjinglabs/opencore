// SPDX-License-Identifier: Apache-2.0
//! Fixed globally aligned z runs per x row, deterministic exact order.
use crate::{owner::Key,mesh::{self,Palette,Signature,Stats,Error,MAX_SECTION_VERTICES},section_play::{Session,LookupCache,Frame},world::Vertex};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct GroupKey{pub x:i32,pub z_base:i32}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct GroupSignature{pub key:GroupKey,pub width:u8,pub members:[Option<Signature>;4]}
impl GroupSignature{pub fn sections(&self)->usize{self.members.iter().flatten().count()}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Width{Two,Four}
impl Width{pub fn n(self)->i32{match self{Self::Two=>2,Self::Four=>4}}}
pub fn base(z:i32,w:Width)->i32{z.div_euclid(w.n())*w.n()}
pub fn keys(center:Key,r:i32,w:Width)->Result<impl Iterator<Item=GroupKey>,Error>{
    let max=crate::owner::residency::MAX_COORD;
    if !(0..=3).contains(&r)||center.x < -max+r||center.x>max-r||center.z < -max+r||center.z>max-r{return Err(Error::Limit)}
    let start=base(center.z-r,w);let end=base(center.z+r,w);
    Ok((center.x-r..=center.x+r).flat_map(move|x|(start..=end).step_by(w.n()as usize).map(move|z_base|GroupKey{x,z_base})))
}
pub fn signature<const S:bool,C:LookupCache>(s:&Session<'_,S,C>,p:&Palette,g:GroupKey,w:Width)->Result<Option<GroupSignature>,Error>{
    if g.z_base!=base(g.z_base,w){return Err(Error::Invariant)}
    let mut members=[None;4];
    for z in 0..w.n(){
        let key=Key{x:g.x,z:g.z_base.checked_add(z).ok_or(Error::Invariant)?};
        if s.frame().contains(key){members[z as usize]=Some(mesh::signature(s,p,key)?);}
    }
    if members.iter().all(Option::is_none){Ok(None)} else{Ok(Some(GroupSignature{key:g,width:w.n() as u8,members}))}
}
/// Integer local location of group origin, possibly just beyond active window
/// border for a partial group. Every member itself is in the active window.
pub fn offset(frame:Frame,key:GroupKey,w:Width)->Result<[f32;3],Error>{
    if key.z_base!=base(key.z_base,w)||!(0..w.n()).any(|i|key.z_base.checked_add(i).is_some_and(|z|frame.contains(Key{x:key.x,z}))){return Err(Error::Missing)}
    let c=frame.center();
    let x=key.x.checked_sub(c.x).and_then(|v|v.checked_mul(16)).ok_or(Error::Invariant)?;
    let z=key.z_base.checked_sub(c.z).and_then(|v|v.checked_mul(16)).ok_or(Error::Invariant)?;
    Ok([x as f32,0.,z as f32])
}
pub fn build<const S:bool,C:LookupCache>(s:&Session<'_,S,C>,p:&Palette,g:GroupKey,w:Width,
    scratch:&mut Vec<Vertex>,out:&mut Vec<Vertex>,section_limit:usize,group_limit:usize)->Result<(GroupSignature,Stats),Error>{
    if section_limit>MAX_SECTION_VERTICES||group_limit>w.n()as usize*MAX_SECTION_VERTICES||out.capacity()>group_limit{return Err(Error::Limit)}
    let expected=signature(s,p,g,w)?.ok_or(Error::Missing)?;out.clear();
    let mut stats=Stats::default();
    for(i,member)in expected.members.iter().enumerate(){
        let Some(sig)=member else{continue};
        let (built,st)=match mesh::build(s,p,sig.center.key,scratch,section_limit){Ok(v)=>v,Err(e)=>{out.clear();return Err(e)}};
        if built!=*sig{out.clear();return Err(Error::Invariant)}
        let need=out.len().checked_add(scratch.len()).ok_or(Error::Limit)?;
        if need>group_limit{out.clear();return Err(Error::Limit)}
        if need>out.capacity(){
            let target=out.capacity().max(4).saturating_mul(2).max(need).min(group_limit);
            if out.try_reserve_exact(target-out.len()).is_err(){out.clear();return Err(Error::Allocation)}
            if out.capacity()>group_limit{*out=Vec::new();return Err(Error::Limit)}
        }
        let delta=(i*16)as f32;
        out.extend(scratch.iter().map(|v|Vertex{position:[v.position[0],v.position[1],v.position[2]+delta],color:v.color}));
        stats.add(st);
    }
    debug_assert_eq!(out.len(),stats.known_faces as usize*6);
    Ok((expected,stats))
}
