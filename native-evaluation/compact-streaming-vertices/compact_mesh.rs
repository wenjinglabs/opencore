// SPDX-License-Identifier: Apache-2.0
//! Compact exact integer-local approved cube mesh, mechanically adapted
//! from streaming-playable-host/mesh.rs, same order/semantics. Unknown
//! remains deferred. No approximation or production source changes.
use crate::{owner::{self,Registry,Key},section_play::{Session,LookupCache,ORIGINAL,Frame}};
include!("../unified-slot-game/faces.rs");
const EXT:u16=owner::codec::registry::EXTENSION_START;
const UNKNOWN:u8=255;
pub const MAX_SECTION_VERTICES:usize=4096*6*6;

pub use crate::mesh::{Error,Kind,Signature,Stats};
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct PackedVertex { data:[u8;4] }
impl PackedVertex {
    pub fn decode(&self,p:&Palette)->Option<crate::world::Vertex>{
        let [x,y,z,id]=self.data;
        if x>16||y>16||z>16||!(6..48).contains(&id){return None}
        Some(crate::world::Vertex{position:[x as f32,y as f32,z as f32],color:p.colors[id as usize/6][id as usize%6]})
    }
    pub fn bytes(&self)->[u8;4]{self.data}
}
const _:()=assert!(size_of::<PackedVertex>()==4);
// Precompute the exact unit corner word in the explicit output byte order.
// No f32 casts in the hot loop. At x/y/z<=15 every 0/1 addition remains
// within that byte (<=16), so the three packed lanes do not carry.
const CORNER_WORDS:[[u32;6];6]={
    let mut table=[[0u32;6];6];let order=[0,1,2,0,2,3];
    let mut f=0;
    while f<6{
        let mut c=0;
        while c<6{
            let mut a=0;
            while a<3{
                let v=FACES[f].corners[order[c]][a];
                // Future fractional/negative geometry cannot silently truncate.
                assert!(v.to_bits()==0.0f32.to_bits()||v.to_bits()==1.0f32.to_bits());
                table[f][c]|=(v as u32)<<(a*8);a+=1;
            }
            c+=1;
        }f+=1;
    }table
};
pub struct Palette{
    fingerprint:[u8;32], map:[u8;64],
    colors:[[[f32;3];6];8],
}
impl Palette{
    pub fn new(reg:&Registry)->Result<Self,Error>{
        let mut map=[UNKNOWN;64];let mut colors=[[[0.;3];6];8];
        for (id,&line) in ORIGINAL.iter().enumerate(){
            let bound=reg.parse_line(line).map_err(|_|Error::Policy)?;
            if reg.canonical(bound)!=Some(line){return Err(Error::Policy)}
            let r=bound.raw().checked_sub(EXT).ok_or(Error::Policy)?as usize;
            if r>=map.len()||map[r]!=UNKNOWN{return Err(Error::Policy)}
            map[r]=id as u8;
            let base=if id==7{[230f32/255.,141f32/255.,47f32/255.]}else{PALETTE[id]};
            for (f,face)in FACES.iter().enumerate(){colors[id][f]=base.map(|v|v*face.brightness);}
        }
        Ok(Self{fingerprint:reg.fingerprint(),map,colors})
    }
    pub fn fingerprint(&self)->[u8;32]{self.fingerprint}
    /// Same exact f32 products as float mesher; no RGB quantization.
    pub fn face_colors(&self)->&[[[f32;3];6];8]{&self.colors}
    #[inline]pub fn kind(&self,raw:u16)->Kind{
        let Some(id)=raw.checked_sub(EXT).and_then(|i|self.map.get(i as usize)).copied()else{return Kind::Unsupported};
        match id{0=>Kind::Air,1..=7=>Kind::Solid(id),_=>Kind::Unsupported}
    }
}
fn neighboring(k:Key)->[Option<Key>;6]{
    [k.x.checked_add(1).map(|x|Key{x,z:k.z}),k.x.checked_sub(1).map(|x|Key{x,z:k.z}),None,None,
     k.z.checked_add(1).map(|z|Key{x:k.x,z}),k.z.checked_sub(1).map(|z|Key{x:k.x,z})]
}
fn views<'a,const STRIPS:bool,C:LookupCache>(s:&'a Session<'_,STRIPS,C>,p:&Palette,k:Key)->Result<(owner::View<'a>,[Option<owner::View<'a>>;6]),Error>{
    let center=s.view(k).ok_or(Error::Missing)?;
    if center.fingerprint!=p.fingerprint(){return Err(Error::Policy)}
    let mut neighbors:[Option<owner::View<'_>>;6]=[None,None,None,None,None,None];
    for (i,k)in neighboring(k).into_iter().enumerate(){
        if let Some(k)=k{neighbors[i]=s.view(k);if neighbors[i].as_ref().is_some_and(|v|v.fingerprint!=p.fingerprint()){return Err(Error::Policy)}}
    }
    Ok((center,neighbors))
}
fn sig(center:&owner::View<'_>,neighbors:&[Option<owner::View<'_>>;6],p:&Palette)->Signature{
    Signature{center:center.stamp,neighbors:std::array::from_fn(|i|neighbors[i].as_ref().map(|v|v.stamp)),policy:p.fingerprint()}
}
pub fn signature<const STRIPS:bool,C:LookupCache>(s:&Session<'_,STRIPS,C>,p:&Palette,k:Key)->Result<Signature,Error>{
    let(c,n)=views(s,p,k)?;Ok(sig(&c,&n,p))
}
#[inline]fn raw_neighbor(c:&[u16;4096],neighbors:&[Option<owner::View<'_>>;6],i:usize,x:usize,y:usize,z:usize,f:usize)->Option<u16>{
    let border=match f{
        0 if x<15=>return Some(c[i+1]),0=>i-15,
        1 if x>0=>return Some(c[i-1]),1=>i+15,
        2 if y<15=>return Some(c[i+256]),2=>i-15*256,
        3 if y>0=>return Some(c[i-256]),3=>i+15*256,
        4 if z<15=>return Some(c[i+16]),4=>i-15*16,
        5 if z>0=>return Some(c[i-16]),5=>i+15*16,
        _=>unreachable!(),
    };
    neighbors[f].as_ref().map(|v|v.cells[border])
}
fn reserve6(out:&mut Vec<PackedVertex>,limit:usize)->Result<(),Error>{
    let needed=out.len().checked_add(6).ok_or(Error::Limit)?;
    if needed>limit{return Err(Error::Limit)}
    if needed<=out.capacity(){return Ok(())}
    // One scratch section, hard logical vertex capacity. Grow geometrically
    // without asking for a larger allocation than the configured bound.
    let target=out.capacity().max(4).saturating_mul(2).max(needed).min(limit);
    out.try_reserve_exact(target-out.len()).map_err(|_|Error::Allocation)?;
    if out.capacity()>limit{*out=Vec::new();return Err(Error::Limit)}
    Ok(())
}
pub fn build<const STRIPS:bool,C:LookupCache>(s:&Session<'_,STRIPS,C>,p:&Palette,k:Key,out:&mut Vec<PackedVertex>,limit:usize)->Result<(Signature,Stats),Error>{
    if limit>MAX_SECTION_VERTICES||out.capacity()>limit{return Err(Error::Limit)}
    let(center,neighbors)=views(s,p,k)?;
    let signature=sig(&center,&neighbors,p);
    out.clear();let mut stats=Stats::default();
    let cells=center.cells;
    for y in 0..16{for z in 0..16{
        let base=y*256+16*z;
        for x in 0..16{
            let i=base+x;
            let id=match p.kind(cells[i]){
                Kind::Air=>continue,
                Kind::Unsupported=>{stats.unsupported_cells+=1;continue},
                Kind::Solid(id)=>id as usize,
            };
            let xyz=(x as u32)|((y as u32)<<8)|((z as u32)<<16);
            let material=(id as u32*6)<<24;
            for (f,&corners)in CORNER_WORDS.iter().enumerate(){
                match raw_neighbor(cells,&neighbors,i,x,y,z,f).map(|raw|p.kind(raw)){
                    Some(Kind::Air)=>{},
                    Some(Kind::Solid(_))=>continue,
                    None|Some(Kind::Unsupported)=>{stats.deferred_faces+=1;continue}
                }
                if let Err(e)=reserve6(out,limit){out.clear();return Err(e)}
                let word=xyz|material;
                let word=word+((f as u32)<<24);
                let quad=corners.map(|corner|PackedVertex{data:(word+corner).to_le_bytes()});
                out.extend_from_slice(&quad);stats.known_faces+=1;
            }
        }
    }}
    debug_assert_eq!(out.len(),stats.known_faces as usize*6);
    Ok((signature,stats))
}
/// Exact section-local offset in current signed local float frame. Integer
/// difference before float conversion; no subtraction of distant f32 world
/// positions. Same Y layer, so zero Y offset.
pub fn offset(frame:Frame,key:Key)->Result<[f32;3],Error>{
    if !frame.contains(key){return Err(Error::Missing)}
    let c=frame.center();
    let x=key.x.checked_sub(c.x).and_then(|v|v.checked_mul(16)).ok_or(Error::Invariant)?;
    let z=key.z.checked_sub(c.z).and_then(|v|v.checked_mul(16)).ok_or(Error::Invariant)?;
    Ok([x as f32,0.,z as f32])
}
pub fn window_radius<const STRIPS:bool,C:LookupCache>(s:&Session<'_,STRIPS,C>,max:usize)->Result<i32,Error>{
    let n=s.memory().resident_count;
    if n==0||n>max{return Err(Error::Limit)}
    let side=(1..=63).step_by(2).find(|v|v*v==n).ok_or(Error::Invariant)?;
    Ok(((side-1)/2)as i32)
}
