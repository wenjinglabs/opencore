// SPDX-License-Identifier: Apache-2.0
//! Original typed two-half power-state adapter for the narrow authored door
//! oracle. No placement/removal/collision/world I/O or arbitrary block ids.
use crate::owner::{PayloadOwner,BoundCode,CellChange,BatchReceipt,BatchError,Key,Entry};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum DoorStyle{NorthLeft,EastRight}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum DoorError{Coordinate,Policy,Missing,PairMismatch,Stale,Batch(BatchError)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct DoorPair{lower:[i32;3],style:DoorStyle}
#[derive(Clone,Copy)]pub struct DoorPolicy{fingerprint:[u8;32],codes:[[u16;4];2]}
pub const LINES:[&str;8]=[
    "native_demo:door\tfacing=north\thalf=lower\thinge=left\topen=false\tpowered=false",
    "native_demo:door\tfacing=north\thalf=upper\thinge=left\topen=false\tpowered=false",
    "native_demo:door\tfacing=north\thalf=lower\thinge=left\topen=true\tpowered=true",
    "native_demo:door\tfacing=north\thalf=upper\thinge=left\topen=true\tpowered=true",
    "native_demo:door\tfacing=east\thalf=lower\thinge=right\topen=false\tpowered=false",
    "native_demo:door\tfacing=east\thalf=upper\thinge=right\topen=false\tpowered=false",
    "native_demo:door\tfacing=east\thalf=lower\thinge=right\topen=true\tpowered=true",
    "native_demo:door\tfacing=east\thalf=upper\thinge=right\topen=true\tpowered=true",
];
impl DoorPolicy{
    pub fn new(o:&PayloadOwner<'_>)->Result<Self,DoorError>{
        let r=o.registry();let mut raw=[0u16;8];
        for(i,line)in LINES.iter().enumerate(){let state=r.parse_line(line).map_err(|_|DoorError::Policy)?;if r.canonical(state)!=Some(*line)||raw[..i].contains(&state.raw()){return Err(DoorError::Policy)}raw[i]=state.raw()}
        Ok(Self{fingerprint:r.fingerprint(),codes:[raw[..4].try_into().unwrap(),raw[4..].try_into().unwrap()]})
    }
    fn style(self,s:DoorStyle)->[u16;4]{self.codes[match s{DoorStyle::NorthLeft=>0,DoorStyle::EastRight=>1}]}
}
fn locate([x,y,z]:[i32;3])->(Key,usize){
    (Key{x:x.div_euclid(16),y:y.div_euclid(16),z:z.div_euclid(16)},(x.rem_euclid(16)+16*z.rem_euclid(16)+256*y.rem_euclid(16))as usize)
}
impl DoorPair{
    pub fn new(lower:[i32;3],style:DoorStyle)->Result<Self,DoorError>{lower[1].checked_add(1).ok_or(DoorError::Coordinate)?;Ok(Self{lower,style})}
    fn cells(self)->[(Key,usize);2]{let mut upper=self.lower;upper[1]+=1;[locate(self.lower),locate(upper)]}
    pub fn read(self,o:&PayloadOwner<'_>,p:DoorPolicy)->Result<([Entry;2],bool),DoorError>{
        if o.registry().fingerprint()!=p.fingerprint{return Err(DoorError::Policy)}
        let [(a,i),(b,j)]=self.cells();let (va,vb)=(o.view(a).ok_or(DoorError::Missing)?,o.view(b).ok_or(DoorError::Missing)?);
        let codes=p.style(self.style);let raw=[va.cells[i],vb.cells[j]];
        let power=if raw==codes[..2]{false}else if raw==codes[2..]{true}else{return Err(DoorError::PairMismatch)};
        Ok(([va.stamp,vb.stamp],power))
    }
    /// Caller explicit expected old pair and direct power request.
    /// No trigger timing, adjacency or generalized redstone coupling inferred.
    pub fn set_power(self,o:&mut PayloadOwner<'_>,p:DoorPolicy,expected:[Entry;2],was_powered:bool,power:bool)->Result<BatchReceipt,DoorError>{
        let (stamps,actual)=self.read(o,p)?;
        if stamps!=expected||actual!=was_powered{return Err(DoorError::Stale)}
        let positions=self.cells();let codes=p.style(self.style);
        let mut change:[CellChange;2]=std::array::from_fn(|i|CellChange{stamp:stamps[i],index:positions[i].1,expected:codes[i+if actual{2}else{0}],new:BoundCode{fingerprint:p.fingerprint,raw:codes[i+if power{2}else{0}]}});
        change.sort_unstable_by_key(|e|(e.stamp.key,e.index));
        o.edit_batch(&change).map_err(DoorError::Batch)
    }
}
