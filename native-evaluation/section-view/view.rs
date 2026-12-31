// SPDX-License-Identifier: Apache-2.0
//! Read-only typed section borrows and a synthetic opaque-cube exposure metric.
//! Unknown neighbors are counted separately; not a full MC collision/lighting
//! or mesh-generation implementation.
use super::{Data,Error,Origin,R,SECTION_CELLS,SparseWorld,StateId,valid_origin};

/// Immutable borrow of one resident section. It cannot outlive its world,
/// so Rust rejects attempts to edit/replace the world while a view is in use.
#[derive(Clone,Copy,Debug)]
pub enum SectionView<'a>{
    Uniform(StateId),
    Dense(&'a [StateId;SECTION_CELLS]),
}
impl<'a> SectionView<'a>{
    fn from_data(data:&'a Data)->Self {
        match data{Data::Uniform(id)=>Self::Uniform(*id),Data::Dense(c)=>Self::Dense(c.as_ref())}
    }
    #[inline] pub fn at(self,i:usize)->Option<StateId>{
        if i>=SECTION_CELLS{return None}
        Some(self.at_valid(i))
    }
    #[inline] fn at_valid(self,i:usize)->StateId{
        match self{Self::Uniform(id)=>id,Self::Dense(c)=>c[i]}
    }
    pub fn at_xyz(self,x:usize,y:usize,z:usize)->Option<StateId>{
        if x>=16||y>=16||z>=16{return None}
        Some(self.at_valid(x+16*z+256*y))
    }
    /// One representation dispatch, then row-major fill or direct narrow copy.
    pub fn copy_to(self,out:&mut [StateId;SECTION_CELLS]){
        match self{Self::Uniform(id)=>out.fill(id),Self::Dense(c)=>out.copy_from_slice(c)}
    }
    /// Replay all cells in x-fastest/z/y order without per-cell world lookup.
    pub fn visit(self,mut f:impl FnMut(usize,StateId)){
        match self{
            Self::Uniform(v)=>{for i in 0..SECTION_CELLS{f(i,v);}}
            Self::Dense(c)=>{for(i,&v)in c.iter().enumerate(){f(i,v);}}
        }
    }
}
/// Face order: +X, -X, +Y, -Y, +Z, -Z.
pub const FACE_DIRS:[[i32;3];6]=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
#[derive(Clone,Copy,Debug)]
pub struct Neighborhood<'a>{
    pub origin:Origin,
    pub center:SectionView<'a>,
    pub neighbors:[Option<SectionView<'a>>;6],
}
impl<'a> Neighborhood<'a>{
    /// Sample center-local coordinates or exactly one adjacent face halo:
    /// one axis -1 or 16, the other two 0..15. Corners/edges beyond a single
    /// face and more distant coordinates are errors, not clamped or air.
    pub fn sample(self,p:[i32;3])->R<Option<StateId>>{
        let mut axis=None;
        for (i,&v) in p.iter().enumerate(){
            if !(-1..=16).contains(&v){return Err(Error::Coordinate)}
            if v==-1||v==16{
                if axis.is_some(){return Err(Error::Coordinate)}
                axis=Some((i,v==16));
            }
        }
        let local=p.map(|v|v.rem_euclid(16)as usize);
        let i=local[0]+16*local[2]+256*local[1];
        if let Some((a,positive))=axis{
            Ok(self.neighbors[2*a+usize::from(!positive)].map(|v|v.at_valid(i)))
        }else{Ok(Some(self.center.at_valid(i)))}
    }
    pub fn exposure(self)->Exposure{exposure(self.center,self.neighbors)}
}
impl SparseWorld {
    /// Bounds/error semantics match export_mcsr and compact_uniform.
    /// Missing section stays None, even when all neighboring sections are air.
    pub fn section_view(&self,origin:Origin)->R<Option<SectionView<'_>>>{
        if !valid_origin(origin){return Err(Error::Origin)}
        Ok(self.slot(origin).ok().map(|i|SectionView::from_data(&self.slots[i].data)))
    }
    /// Exactly seven lookups at most (center, six face neighbors). Domain
    /// exterior and absent in-domain sections both yield unknown/None.
    pub fn section_neighborhood(&self,origin:Origin)->R<Option<Neighborhood<'_>>>{
        let Some(center)=self.section_view(origin)? else{return Ok(None)};
        let mut neighbors=[None;6];
        for (i,d) in FACE_DIRS.iter().enumerate(){
            let mut p=origin;let mut valid=true;
            for a in 0..3{
                if let Some(v)=p[a].checked_add(d[a]*16){p[a]=v}else{valid=false;break}
            }
            if valid&&valid_origin(p){neighbors[i]=self.section_view(p)?;}
        }
        Ok(Some(Neighborhood{origin,center,neighbors}))
    }
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Exposure{
    /// Oriented unit faces owned by this section and adjacent to known air.
    pub known_exposed:u32,
    /// Own occupied faces whose neighbor section is absent/outside the domain.
    /// Not assumed visible or air; separate from known_exposed.
    pub unknown_boundary:u32,
}
impl Exposure {
    /// Add counts from disjoint parts of one bounded world (≤4096 sections;
    /// each owns ≤24,576 faces). Not a generic unbounded accumulator.
    pub fn add(&mut self,other:Self){
        self.known_exposed+=other.known_exposed;
        self.unknown_boundary+=other.unknown_boundary;
    }
}
/// For this *synthetic metric only* IDs 0/1/2 (air variants) are empty;
/// all other supported state IDs are considered opaque full cubes. This
/// deliberately does NOT claim shape/translucency/model/lighting semantics.
#[inline] fn occupied(id:StateId)->bool{id.byte()>=3}

#[inline] fn dense_internal(c:&[StateId;SECTION_CELLS])->u32{
    let mut n=0u32;
    // Count each internal solid/air interface once, independent of side and
    // material. Both sides belong to this section. X-fastest traversal.
    for y in 0..16{for z in 0..16{
        let base=256*y+16*z;
        for x in 0..16{
            let i=base+x;let a=occupied(c[i]);
            if x<15{n+=u32::from(a!=occupied(c[i+1]));}
            if z<15{n+=u32::from(a!=occupied(c[i+16]));}
            if y<15{n+=u32::from(a!=occupied(c[i+256]));}
        }
    }}
    n
}
/// Return own outer-face index and actual neighbor opposite-face index.
#[inline] fn face_indices(face:usize,u:usize,v:usize)->(usize,usize){
    match face{
        0=>(15+16*u+256*v,16*u+256*v),
        1=>(16*u+256*v,15+16*u+256*v),
        2=>(u+16*v+256*15,u+16*v),
        3=>(u+16*v,u+16*v+256*15),
        4=>(u+16*15+256*v,u+256*v),
        5=>(u+256*v,u+16*15+256*v),
        _=>unreachable!(),
    }
}
fn count_boundary(center:SectionView<'_>,neighbor:Option<SectionView<'_>>,face:usize)->Exposure{
    let mut out=Exposure::default();
    match (center,neighbor){
        (SectionView::Uniform(v),_) if !occupied(v)=>{},
        (SectionView::Uniform(_),None)=>out.unknown_boundary=256,
        (SectionView::Uniform(_),Some(SectionView::Uniform(n)))=>{
            if !occupied(n){out.known_exposed=256}
        }
        (SectionView::Uniform(_),Some(SectionView::Dense(n)))=>{
            for v in 0..16{for u in 0..16{out.known_exposed+=u32::from(!occupied(n[face_indices(face,u,v).1]));}}
        }
        (SectionView::Dense(c),None)=>{
            for v in 0..16{for u in 0..16{out.unknown_boundary+=u32::from(occupied(c[face_indices(face,u,v).0]));}}
        }
        (SectionView::Dense(_),Some(SectionView::Uniform(n))) if occupied(n)=>{},
        (SectionView::Dense(c),Some(SectionView::Uniform(_)))=>{
            for v in 0..16{for u in 0..16{out.known_exposed+=u32::from(occupied(c[face_indices(face,u,v).0]));}}
        }
        (SectionView::Dense(c),Some(SectionView::Dense(n)))=>{
            for v in 0..16{for u in 0..16{
                let (a,b)=face_indices(face,u,v);out.known_exposed+=u32::from(occupied(c[a])&&!occupied(n[b]));
            }}
        }
    }
    out
}
/// Same count kernel for equal dense-u8 reference and sparse storage. Pass
/// neighbor array in FACE_DIRS order. No per-cell world lookup or allocation.
pub fn exposure(center:SectionView<'_>,neighbors:[Option<SectionView<'_>>;6])->Exposure{
    let mut out=Exposure{known_exposed:match center{SectionView::Uniform(_)=>0,SectionView::Dense(c)=>dense_internal(c)},unknown_boundary:0};
    for(i,neighbor)in neighbors.into_iter().enumerate(){out.add(count_boundary(center,neighbor,i));}
    out
}
