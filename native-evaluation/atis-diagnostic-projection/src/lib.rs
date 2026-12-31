// SPDX-License-Identifier: Apache-2.0
//! Separate read-only diagnostic projection. NOT the original gameplay policy,
//! Minecraft renderer, collision model, or conversion into playable blocks.
#![forbid(unsafe_code)]
use anvil_typed_import::{ImportedSection,State,CELLS};
pub mod fixtures;
pub mod oracle;
pub const MAX_VERTICES:usize=CELLS*6*6;
#[repr(u8)]#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Kind{Air,Stone,Dirt,Unsupported}
pub fn classify(s:State<'_>)->Kind{
    // Storage mapping is intentionally ignored. Exact canonical literal and
    // verified empty property list only. Never infer cave/void air, default
    // grass properties, modded states or unknown shapes.
    if s.properties().len()!=0{return Kind::Unsupported}
    match s.name(){"minecraft:air"=>Kind::Air,"minecraft:stone"=>Kind::Stone,"minecraft:dirt"=>Kind::Dirt,_=>Kind::Unsupported}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{Coordinate,Policy,Invariant,Cap,Allocation}
type R<T>=Result<T,Error>;
pub struct View<'a>{section:&'a ImportedSection,palette:Vec<Kind>}
impl<'a> View<'a>{
    pub fn new(section:&'a ImportedSection)->R<Self>{
        let n=section.palette_len();if n==0||n>CELLS{return Err(Error::Invariant)}
        let mut palette=Vec::new();palette.try_reserve_exact(n).map_err(|_|Error::Allocation)?;
        if palette.capacity()>CELLS{return Err(Error::Cap)}
        for i in 0..n{palette.push(classify(section.state(i as u16).ok_or(Error::Invariant)?));}
        Ok(Self{section,palette})
    }
    pub fn section(&self)->&ImportedSection{self.section}
    pub fn class_backing_bytes(&self)->usize{self.palette.capacity()*std::mem::size_of::<Kind>()}
    #[inline]fn kind<const DIRECT:bool>(&self,i:usize)->R<Kind>{
        if DIRECT{Ok(classify(self.section.at(i).ok_or(Error::Invariant)?))}
        else{let p=self.section.local_index(i).ok_or(Error::Invariant)?;self.palette.get(p as usize).copied().ok_or(Error::Invariant)}
    }
}
/// Neighbor order +X,-X,+Y,-Y,+Z,-Z. All provided sections must have exact
/// matching origin and registry identity. Unknown neighbor is not air.
pub const DIR:[[i32;3];6]=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
pub struct Neighborhood<'v,'s>{center:&'v View<'s>,neighbors:[Option<&'v View<'s>>;6]}
impl<'v,'s> Neighborhood<'v,'s>{
    pub fn new(center:&'v View<'s>,neighbors:[Option<&'v View<'s>>;6])->R<Self>{
        let origin=center.section.origin();
        for (f,n) in neighbors.iter().enumerate(){if let Some(n)=n{
            let mut expected=origin;
            for j in 0..3{expected[j]=expected[j].checked_add(DIR[f][j]*16).ok_or(Error::Coordinate)?}
            if n.section.origin()!=expected{return Err(Error::Coordinate)}
            if n.section.builtin_fingerprint()!=center.section.builtin_fingerprint(){return Err(Error::Policy)}
        }}
        Ok(Self{center,neighbors})
    }
    pub fn center(&self)->&ImportedSection{self.center.section}
    pub fn neighbor(&self,f:usize)->Option<&ImportedSection>{self.neighbors.get(f).copied().flatten().map(|v|v.section)}
    #[inline]fn adjacent<const DIRECT:bool>(&self,i:usize,x:usize,y:usize,z:usize,f:usize)->R<Option<Kind>>{
        let edge=match f{
            0 if x<15=>return self.center.kind::<DIRECT>(i+1).map(Some),0=>i-15,
            1 if x>0=>return self.center.kind::<DIRECT>(i-1).map(Some),1=>i+15,
            2 if y<15=>return self.center.kind::<DIRECT>(i+256).map(Some),2=>i-15*256,
            3 if y>0=>return self.center.kind::<DIRECT>(i-256).map(Some),3=>i+15*256,
            4 if z<15=>return self.center.kind::<DIRECT>(i+16).map(Some),4=>i-15*16,
            5 if z>0=>return self.center.kind::<DIRECT>(i-16).map(Some),5=>i+15*16,
            _=>return Err(Error::Invariant),
        };
        self.neighbors[f].map(|v|v.kind::<DIRECT>(edge)).transpose()
    }
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Stats{
    pub air_cells:u64,pub stone_cells:u64,pub dirt_cells:u64,pub unsupported_cells:u64,
    pub known_faces:u64,pub hidden_supported_faces:u64,pub deferred_missing_faces:u64,pub deferred_unsupported_faces:u64,
}
impl Stats{
    pub fn add(&mut self,b:Self){self.air_cells+=b.air_cells;self.stone_cells+=b.stone_cells;self.dirt_cells+=b.dirt_cells;
        self.unsupported_cells+=b.unsupported_cells;self.known_faces+=b.known_faces;self.hidden_supported_faces+=b.hidden_supported_faces;
        self.deferred_missing_faces+=b.deferred_missing_faces;self.deferred_unsupported_faces+=b.deferred_unsupported_faces;}
    pub fn cells(self)->u64{self.air_cells+self.stone_cells+self.dirt_cells+self.unsupported_cells}
    pub fn consistent(self)->bool{self.known_faces+self.hidden_supported_faces+self.deferred_missing_faces+self.deferred_unsupported_faces==6*(self.stone_cells+self.dirt_cells)}
}
/// Four-byte exact local position + diagnostic material/face tag. No UVs,
/// textures, original Minecraft light or rendered-pixel claims.
#[repr(C)]#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Vertex{pub xyz:[u8;3],pub tag:u8}
#[derive(Clone,Copy,Debug,PartialEq)]pub struct NeutralVertex{pub position:[f32;3],pub color:[f32;3]}
pub const STONE_RGB:[f32;3]=[0.62,0.64,0.65];
pub const DIRT_RGB:[f32;3]=[0.54,0.43,0.32];
pub const BRIGHTNESS:[f32;6]=[0.79,0.66,1.,0.53,0.72,0.86];
const CORNERS:[[[u8;3];4];6]=[
    [[1,0,0],[1,1,0],[1,1,1],[1,0,1]],
    [[0,0,1],[0,1,1],[0,1,0],[0,0,0]],
    [[0,1,1],[1,1,1],[1,1,0],[0,1,0]],
    [[0,0,0],[1,0,0],[1,0,1],[0,0,1]],
    [[1,0,1],[1,1,1],[0,1,1],[0,0,1]],
    [[0,0,0],[0,1,0],[1,1,0],[1,0,0]],
];
impl Vertex{
    pub fn expand(self)->R<NeutralVertex>{
        if self.tag>=12||self.xyz.iter().any(|&v|v>16){return Err(Error::Invariant)}
        let f=(self.tag%6)as usize;let rgb=if self.tag<6{STONE_RGB}else{DIRT_RGB};
        Ok(NeutralVertex{position:self.xyz.map(f32::from),color:rgb.map(|v|v*BRIGHTNESS[f])})
    }
}
fn reserve6(out:&mut Vec<Vertex>,limit:usize)->R<()>{
    let needed=out.len().checked_add(6).ok_or(Error::Cap)?;
    if needed>limit{return Err(Error::Cap)}
    if needed>out.capacity(){
        let target=out.capacity().max(4).saturating_mul(2).max(needed).min(limit);
        out.try_reserve_exact(target-out.len()).map_err(|_|Error::Allocation)?;
        if out.capacity()>limit{*out=Vec::new();return Err(Error::Cap)}
    }Ok(())
}
#[inline]fn inner<const DIRECT:bool>(n:&Neighborhood<'_,'_>,out:&mut Vec<Vertex>,limit:usize)->R<Stats>{
    let mut st=Stats::default();
    for y in 0..16{for z in 0..16{for x in 0..16{
        let i=y*256+z*16+x;
        let tag=match n.center.kind::<DIRECT>(i)?{Kind::Air=>{st.air_cells+=1;continue},Kind::Unsupported=>{st.unsupported_cells+=1;continue},Kind::Stone=>{st.stone_cells+=1;0},Kind::Dirt=>{st.dirt_cells+=1;6}};
        for f in 0..6{
            match n.adjacent::<DIRECT>(i,x,y,z,f)?{
                Some(Kind::Air)=>{},
                Some(Kind::Stone|Kind::Dirt)=>{st.hidden_supported_faces+=1;continue},
                Some(Kind::Unsupported)=>{st.deferred_unsupported_faces+=1;continue},
                None=>{st.deferred_missing_faces+=1;continue},
            }
            reserve6(out,limit)?;
            let quad=[0,1,2,0,2,3].map(|k|{
                let c=CORNERS[f][k];Vertex{xyz:[x as u8+c[0],y as u8+c[1],z as u8+c[2]],tag:tag+f as u8}
            });
            out.extend_from_slice(&quad);st.known_faces+=1;
        }
    }}}
    if st.cells()!=CELLS as u64||!st.consistent()||out.len()!=st.known_faces as usize*6{return Err(Error::Invariant)}Ok(st)
}
/// Exact bounded result; any error clears output (never returns partial mesh).
pub fn build<const DIRECT:bool>(n:&Neighborhood<'_,'_>,out:&mut Vec<Vertex>,limit:usize)->R<Stats>{
    out.clear();
    if limit>MAX_VERTICES{return Err(Error::Cap)}
    if out.capacity()>limit{*out=Vec::new();return Err(Error::Cap)}
    match inner::<DIRECT>(n,out,limit){Ok(v)=>Ok(v),Err(e)=>{out.clear();Err(e)}}
}

#[cfg(test)]mod tests{
    use super::*;
    use fixtures::{Case,section};
    use anvil_typed_import::Builtins;
    fn compare(n:&Neighborhood<'_,'_>)->Stats{
        let(mut a,mut b)=(Vec::new(),Vec::new());
        let sa=build::<true>(n,&mut a,MAX_VERTICES).unwrap();let sb=build::<false>(n,&mut b,MAX_VERTICES).unwrap();
        assert_eq!(sa,sb);assert_eq!(a,b);assert_eq!(a.capacity(),b.capacity());oracle::check(n,&b,sb);sb
    }
    #[test]fn exact_policy_and_empty_properties(){
        let b=Builtins::new().unwrap();let s=section(&b,[-16,0,16],Case::Mixed,71,true);
        let view=View::new(&s).unwrap();let mut allowed=0;
        for i in 0..s.palette_len(){
            let v=s.state(i as u16).unwrap();
            let expected=match(v.name(),v.properties().len()){
                ("minecraft:air",0)=>Kind::Air,("minecraft:stone",0)=>Kind::Stone,("minecraft:dirt",0)=>Kind::Dirt,_=>Kind::Unsupported};
            assert_eq!(view.palette[i],expected);allowed+=usize::from(expected!=Kind::Unsupported);
        }
        assert_eq!(allowed,3);assert!(view.class_backing_bytes()<=16);
        assert_eq!(std::mem::size_of::<Vertex>(),4);
        assert!(Vertex{xyz:[17,0,0],tag:0}.expand().is_err());
        assert!(Vertex{xyz:[0,0,0],tag:12}.expand().is_err());
    }
    #[test]fn all_faces_known_missing_unsupported(){
        let b=Builtins::new().unwrap();let c=section(&b,[0,0,0],Case::Stone,0,false);let cv=View::new(&c).unwrap();
        let missing=Neighborhood::new(&cv,[None;6]).unwrap();let st=compare(&missing);
        assert_eq!((st.stone_cells,st.known_faces,st.deferred_missing_faces,st.hidden_supported_faces),(4096,0,1536,23040));
        let neighbors=DIR.map(|d|section(&b,d.map(|a|a*16),Case::Air,0,true));
        let v=neighbors.each_ref().map(|s|View::new(s).unwrap());
        let n=Neighborhood::new(&cv,v.each_ref().map(Some)).unwrap();let st=compare(&n);
        assert_eq!((st.known_faces,st.deferred_missing_faces,st.deferred_unsupported_faces),(1536,0,0));
        let neighbors=DIR.map(|d|section(&b,d.map(|a|a*16),Case::Unsupported,9,false));
        let v=neighbors.each_ref().map(|s|View::new(s).unwrap());
        let n=Neighborhood::new(&cv,v.each_ref().map(Some)).unwrap();let st=compare(&n);
        assert_eq!((st.known_faces,st.deferred_missing_faces,st.deferred_unsupported_faces),(0,0,1536));
    }
    #[test]fn exact_signed_all_axes_and_immutable(){
        let b=Builtins::new().unwrap();
        for (seed,o) in [(1,[-32,-16,-16]),(2,[0,16,0]),(3,[29_999_968,0,-29_999_984])]{
            for case in [Case::Sparse,Case::Checker,Case::Mixed,Case::Layered,Case::Dirt]{
                let c=section(&b,o,case,seed,true);
                let prior=c.section_fingerprint();let packed=c.packed_indices().to_vec();
                let neighbors=DIR.map(|d|section(&b,std::array::from_fn(|i|o[i]+16*d[i]),Case::Mixed,seed+1,false));
                let cv=View::new(&c).unwrap();let v=neighbors.each_ref().map(|s|View::new(s).unwrap());
                let n=Neighborhood::new(&cv,v.each_ref().map(Some)).unwrap();compare(&n);
                let n=Neighborhood::new(&cv,[Some(&v[0]),None,Some(&v[2]),None,Some(&v[4]),None]).unwrap();compare(&n);
                assert_eq!(c.section_fingerprint(),prior);assert_eq!(c.packed_indices(),packed);
                assert!(Neighborhood::new(&cv,[Some(&v[1]),None,None,None,None,None]).is_err());
                assert!(Neighborhood::new(&cv,[Some(&cv),None,None,None,None,None]).is_err());
            }
        }
    }
    #[test]fn full_extent_boundary_missing(){
        let b=Builtins::new().unwrap();let c=section(&b,[29_999_984,0,-30_000_000],Case::Stone,0,true);let cv=View::new(&c).unwrap();
        let n=Neighborhood::new(&cv,[None;6]).unwrap();let st=compare(&n);assert_eq!((st.known_faces,st.deferred_missing_faces),(0,1536));
    }
    #[test]fn cap_clears_no_partial(){
        let b=Builtins::new().unwrap();let c=section(&b,[0,0,0],Case::Checker,4,false);let cv=View::new(&c).unwrap();
        let n=Neighborhood::new(&cv,[None;6]).unwrap();let mut out=Vec::new();
        assert_eq!(build::<false>(&n,&mut out,6),Err(Error::Cap));assert!(out.is_empty());
        let st=build::<false>(&n,&mut out,MAX_VERTICES).unwrap();assert!(st.known_faces>0);oracle::check(&n,&out,st);
        assert_eq!(build::<false>(&n,&mut out,MAX_VERTICES+1),Err(Error::Cap));assert!(out.is_empty());
        assert_eq!(build::<false>(&n,&mut out,3),Err(Error::Cap));assert!(out.is_empty());assert!(out.capacity()<=3);
    }
}
