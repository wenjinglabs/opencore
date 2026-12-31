// SPDX-License-Identifier: Apache-2.0
//! Exact original full cube mesh from the actual immutable 3D payload
//! owner. Six live adjacent section views, no missing-as-air coercion.
use crate::{owner::{PayloadOwner,Registry,Key,Entry,OwnedView,Frame},materials::ORIGINAL,world::Vertex};
include!("faces.rs");
const EXT:u16=crate::owner::codec::registry::EXTENSION_START;
const UNSUP:u8=254;const MISSING:u8=255;
pub const MAX_SECTION_VERTICES:usize=4096*6*6;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{Missing,Policy,Stale,Invariant,Limit,Allocation}
type R<T>=Result<T,Error>;
pub struct Palette{fingerprint:[u8;32],map:[u8;64],colors:[[[f32;3];6];8]}
impl Palette{
    pub fn new(reg:&Registry)->R<Self>{
        let mut map=[UNSUP;64];let mut colors=[[[0.;3];6];8];
        for(id,line)in ORIGINAL.iter().enumerate(){
            let bound=reg.parse_line(line).map_err(|_|Error::Policy)?;
            if reg.canonical(bound)!=Some(*line){return Err(Error::Policy)}
            let i=bound.raw().checked_sub(EXT).ok_or(Error::Policy)?as usize;
            if i>=map.len()||map[i]!=UNSUP{return Err(Error::Policy)}
            map[i]=id as u8;
            let base=if id==7{[230f32/255.,141f32/255.,47f32/255.]}else{PALETTE[id]};
            for(f,face)in FACES.iter().enumerate(){colors[id][f]=base.map(|v|v*face.brightness);}
        }Ok(Self{fingerprint:reg.fingerprint(),map,colors})
    }
    pub fn fingerprint(&self)->[u8;32]{self.fingerprint}
    #[inline]fn classify(&self,raw:u16)->u8{raw.checked_sub(EXT).and_then(|i|self.map.get(i as usize)).copied().unwrap_or(UNSUP)}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Signature{pub center:Entry,pub neighbors:[Option<Entry>;6],pub policy:[u8;32]}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Stats{pub known_faces:u32,pub deferred_faces:u32,pub unsupported_cells:u32}
impl Stats{
    pub fn add(&mut self,b:Self)->R<()>{let next=Self{known_faces:self.known_faces.checked_add(b.known_faces).ok_or(Error::Limit)?,
        deferred_faces:self.deferred_faces.checked_add(b.deferred_faces).ok_or(Error::Limit)?,unsupported_cells:self.unsupported_cells.checked_add(b.unsupported_cells).ok_or(Error::Limit)?};*self=next;Ok(())}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Path{Scalar,Indexed,Classes}
fn adjacent(k:Key,f:usize)->Option<Key>{
    match f{0=>k.x.checked_add(1).map(|x|Key{x,..k}),1=>k.x.checked_sub(1).map(|x|Key{x,..k}),
        2=>k.y.checked_add(1).map(|y|Key{y,..k}),3=>k.y.checked_sub(1).map(|y|Key{y,..k}),
        4=>k.z.checked_add(1).map(|z|Key{z,..k}),5=>k.z.checked_sub(1).map(|z|Key{z,..k}),_=>None}
}
fn origin(k:Key)->Option<[i32;3]>{Some([k.x.checked_mul(16)?,k.y.checked_mul(16)?,k.z.checked_mul(16)?])}
fn valid(v:&OwnedView<'_>,key:Key,owner_id:u64,p:&Palette)->bool{
    v.stamp.owner_id==owner_id&&owner_id!=0&&v.stamp.key==key&&origin(key)==Some(v.origin)&&v.fingerprint==p.fingerprint()
}
struct Views<'a>{center:OwnedView<'a>,neighbors:[Option<OwnedView<'a>>;6],signature:Signature}
fn views<'a>(o:&'a PayloadOwner<'_>,p:&Palette,key:Key)->R<Views<'a>>{
    if o.registry().fingerprint()!=p.fingerprint(){return Err(Error::Policy)}
    let frame=o.frame();if !frame.contains(key){return Err(Error::Missing)}
    let c=o.view(key).ok_or(Error::Missing)?;
    let owner_id=c.stamp.owner_id;
    if !valid(&c,key,owner_id,p){return Err(Error::Invariant)}
    let mut ns=[None,None,None,None,None,None];
    for (f,n) in ns.iter_mut().enumerate(){
        let k=adjacent(key,f).ok_or(Error::Invariant)?;
        let v=o.view(k);
        // Actual committed owner is complete inside Frame. Missing outside
        // is explicit unknown; a missing inside would be invariant failure.
        if frame.contains(k)!=v.is_some(){return Err(Error::Invariant)}
        if v.as_ref().is_some_and(|v|!valid(v,k,owner_id,p)){return Err(Error::Invariant)}
        *n=v;
    }
    let signature=Signature{center:c.stamp,neighbors:std::array::from_fn(|i|ns[i].as_ref().map(|v|v.stamp)),policy:p.fingerprint()};
    Ok(Views{center:c,neighbors:ns,signature})
}
pub fn signature(o:&PayloadOwner<'_>,p:&Palette,key:Key)->R<Signature>{Ok(views(o,p,key)?.signature)}
#[inline]fn raw_scalar(c:&[u16;4096],ns:&[Option<OwnedView<'_>>;6],x:usize,y:usize,z:usize,f:usize)->Option<u16>{
    let d=FACES[f].normal;let nx=x as i32+d[0];let ny=y as i32+d[1];let nz=z as i32+d[2];
    let index=nx.rem_euclid(16)as usize+16*nz.rem_euclid(16)as usize+256*ny.rem_euclid(16)as usize;
    if (0..16).contains(&nx)&&(0..16).contains(&ny)&&(0..16).contains(&nz){Some(c[index])}else{ns[f].as_ref().map(|v|v.cells[index])}
}
#[inline]fn raw_indexed(c:&[u16;4096],ns:&[Option<OwnedView<'_>>;6],i:usize,x:usize,y:usize,z:usize,f:usize)->Option<u16>{
    let border=match f{
        0 if x<15=>return Some(c[i+1]),0=>i-15,
        1 if x>0=>return Some(c[i-1]),1=>i+15,
        2 if y<15=>return Some(c[i+256]),2=>i-15*256,
        3 if y>0=>return Some(c[i-256]),3=>i+15*256,
        4 if z<15=>return Some(c[i+16]),4=>i-15*16,
        5 if z>0=>return Some(c[i-16]),5=>i+15*16,
        _=>unreachable!(),
    };
    ns[f].as_ref().map(|v|v.cells[border])
}
fn class_borders(ns:&[Option<OwnedView<'_>>;6],p:&Palette)->[[u8;256];6]{
    let mut out=[[MISSING;256];6];
    for(f,n)in ns.iter().enumerate(){if let Some(v)=n{
        for b in 0..256{let a=b%16;let h=b/16;
            let i=match f{0=>h*256+a*16,1=>h*256+a*16+15,2=>h*16+a,3=>15*256+h*16+a,4=>h*256+a,5=>h*256+15*16+a,_=>unreachable!()};
            out[f][b]=p.classify(v.cells[i]);
        }
    }}out
}
#[inline]fn neighbor_class(c:&[u8;4096],b:&[[u8;256];6],i:usize,x:usize,y:usize,z:usize,f:usize)->u8{
    match f{
        0 if x<15=>c[i+1],0=>b[0][y*16+z],
        1 if x>0=>c[i-1],1=>b[1][y*16+z],
        2 if y<15=>c[i+256],2=>b[2][z*16+x],
        3 if y>0=>c[i-256],3=>b[3][z*16+x],
        4 if z<15=>c[i+16],4=>b[4][y*16+x],
        5 if z>0=>c[i-16],5=>b[5][y*16+x],
        _=>unreachable!(),
    }
}
fn reserve6(out:&mut Vec<Vertex>,limit:usize)->R<()>{
    let needed=out.len().checked_add(6).ok_or(Error::Limit)?;
    if needed>limit{return Err(Error::Limit)}
    if needed<=out.capacity(){return Ok(())}
    let target=out.capacity().max(4).saturating_mul(2).max(needed).min(limit);
    out.try_reserve_exact(target-out.len()).map_err(|_|Error::Allocation)?;
    if out.capacity()>limit{*out=Vec::new();return Err(Error::Limit)}Ok(())
}
fn emit(p:&Palette,out:&mut Vec<Vertex>,limit:usize,class:impl Fn(usize)->u8,neighbor:impl Fn(usize,usize,usize,usize,usize)->u8)->R<Stats>{
    let mut st=Stats::default();
    for y in 0..16{for z in 0..16{for x in 0..16{
        let i=y*256+z*16+x;
        let id=class(i);
        if id==0{continue}
        if id==UNSUP{st.unsupported_cells+=1;continue}
        if !(1..=7).contains(&id){return Err(Error::Invariant)}
        for(f,face)in FACES.iter().enumerate(){
            match neighbor(i,x,y,z,f){0=>{},1..=7=>continue,UNSUP|MISSING=>{st.deferred_faces+=1;continue},_=>return Err(Error::Invariant)}
            reserve6(out,limit)?;let color=p.colors[id as usize][f];
            let quad=[0,1,2,0,2,3].map(|j|{let[u,v,w]=face.corners[j];Vertex{position:[x as f32+u,y as f32+v,z as f32+w],color}});
            out.extend_from_slice(&quad);st.known_faces+=1;
        }
    }}}
    debug_assert_eq!(out.len(),st.known_faces as usize*6);Ok(st)
}
/// Same exact full current signature across all paths. Wrong/stale owner,
/// policy, neighbor, center or bound clears output and refuses publication.
pub fn build(o:&PayloadOwner<'_>,p:&Palette,expected:&Signature,out:&mut Vec<Vertex>,limit:usize,path:Path)->R<Stats>{
    out.clear();
    if limit>MAX_SECTION_VERTICES||out.capacity()>limit{return Err(Error::Limit)}
    if expected.policy!=p.fingerprint(){return Err(Error::Policy)}
    let v=views(o,p,expected.center.key)?;
    if v.signature!=*expected{return Err(Error::Stale)}
    let c=v.center.cells;let ns=&v.neighbors;
    let result=match path{
        Path::Scalar=>emit(p,out,limit,|i|p.classify(c[i]),|_,x,y,z,f|raw_scalar(c,ns,x,y,z,f).map_or(MISSING,|raw|p.classify(raw))),
        Path::Indexed=>emit(p,out,limit,|i|p.classify(c[i]),|i,x,y,z,f|raw_indexed(c,ns,i,x,y,z,f).map_or(MISSING,|raw|p.classify(raw))),
        Path::Classes=>{
            let data:[u8;4096]=std::array::from_fn(|i|p.classify(c[i]));
            let b=class_borders(ns,p);
            emit(p,out,limit,|i|data[i],|i,x,y,z,f|neighbor_class(&data,&b,i,x,y,z,f))
        }
    };
    if result.is_err(){out.clear()}result
}
/// Derive a local anchor from exact signed Frame keys. No global float
/// conversion. X/Z center of odd contiguous width, Y lowest section.
pub struct Anchor{frame:Frame,key:Key}
impl Anchor{
    pub fn new(frame:Frame)->R<Self>{
        let mut keys=frame.keys();let first=keys.next().ok_or(Error::Missing)?;
        let last=keys.last().unwrap_or(first);
        let dx=last.x.checked_sub(first.x).ok_or(Error::Invariant)?;let dy=last.y.checked_sub(first.y).ok_or(Error::Invariant)?;let dz=last.z.checked_sub(first.z).ok_or(Error::Invariant)?;
        if !(0..=6).contains(&dx)||!(0..=7).contains(&dy)||dx!=dz||dx%2!=0{return Err(Error::Invariant)}
        Ok(Self{frame,key:Key{x:first.x+dx/2,y:first.y,z:first.z+dz/2}})
    }
    pub fn key(&self)->Key{self.key}
    pub fn matches(&self,frame:Frame)->bool{self.frame==frame}
    pub fn offset(&self,k:Key)->R<[f32;3]>{
        if !self.frame.contains(k){return Err(Error::Missing)}
        let d=[k.x.checked_sub(self.key.x),k.y.checked_sub(self.key.y),k.z.checked_sub(self.key.z)];
        let mut o=[0.;3];for i in 0..3{let n=d[i].and_then(|n|n.checked_mul(16)).ok_or(Error::Invariant)?;if !(-48..=112).contains(&n){return Err(Error::Invariant)}o[i]=n as f32}Ok(o)
    }
}
