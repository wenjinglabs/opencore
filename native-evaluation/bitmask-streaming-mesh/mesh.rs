// SPDX-License-Identifier: Apache-2.0
//! Original approved full-cube section-local mesh. Unknown is deferred,
//! not interpreted as air, texture or approximate cube.
use crate::{owner::{self,Registry,Key,Stamp},section_play::{Session,LookupCache,ORIGINAL,Frame},world::Vertex};
include!("../unified-slot-game/faces.rs");
const EXT:u16=owner::codec::registry::EXTENSION_START;
const UNKNOWN:u8=255;
pub const MAX_SECTION_VERTICES:usize=4096*6*6;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{Missing,Policy,Limit,Allocation,Invariant}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Kind{Air,Solid(u8),Unsupported}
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
    #[inline]pub fn kind(&self,raw:u16)->Kind{
        let Some(id)=raw.checked_sub(EXT).and_then(|i|self.map.get(i as usize)).copied()else{return Kind::Unsupported};
        match id{0=>Kind::Air,1..=7=>Kind::Solid(id),_=>Kind::Unsupported}
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Signature{pub center:Stamp,pub neighbors:[Option<Stamp>;6],pub policy:[u8;32]}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Stats{pub known_faces:u32,pub deferred_faces:u32,pub unsupported_cells:u32}
impl Stats{
    pub fn add(&mut self,b:Stats){self.known_faces+=b.known_faces;self.deferred_faces+=b.deferred_faces;self.unsupported_cells+=b.unsupported_cells;}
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
fn reserve6(out:&mut Vec<Vertex>,limit:usize)->Result<(),Error>{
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
#[inline(never)]fn build_plain<const STRIPS:bool,C:LookupCache>(s:&Session<'_,STRIPS,C>,p:&Palette,k:Key,out:&mut Vec<Vertex>,limit:usize)->Result<(Signature,Stats),Error>{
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
            for (f,face)in FACES.iter().enumerate(){
                match raw_neighbor(cells,&neighbors,i,x,y,z,f).map(|raw|p.kind(raw)){
                    Some(Kind::Air)=>{},
                    Some(Kind::Solid(_))=>continue,
                    None|Some(Kind::Unsupported)=>{stats.deferred_faces+=1;continue}
                }
                if let Err(e)=reserve6(out,limit){out.clear();return Err(e)}
                let color=p.colors[id][f];
                let quad=[0,1,2,0,2,3].map(|c|{
                    let [u,v,w]=face.corners[c];Vertex{position:[x as f32+u,y as f32+v,z as f32+w],color}
                });
                out.extend_from_slice(&quad);stats.known_faces+=1;
            }
        }
    }}
    debug_assert_eq!(out.len(),stats.known_faces as usize*6);
    Ok((signature,stats))
}
/// Exact two-bit occupancy planes, 16 X bits per (y,z) row. Classify each
/// center cell once; neighbor edges classified once and unknown is neither
/// air nor solid. Preserve y,z,x,face order for visible unit geometry.
#[inline]fn pair(kind:Kind)->(bool,bool){match kind{Kind::Air=>(true,false),Kind::Solid(_)=>(false,true),Kind::Unsupported=>(false,false)}}
#[derive(Clone,Copy)]struct Row{air:u16,solid:u16}
const EMPTY_ROW:Row=Row{air:0,solid:0};
#[inline]fn put(row:&mut Row,kind:Kind,x:usize){let bit=1u16<<x;match kind{Kind::Air=>row.air|=bit,Kind::Solid(_)=>row.solid|=bit,Kind::Unsupported=>{}}}
#[inline]fn known_row(p:&Palette,v:&[u16;4096],base:usize)->Row{
    let mut row=EMPTY_ROW;
    for x in 0..16{put(&mut row,p.kind(v[base+x]),x);}
    row
}
#[inline]fn edge(p:&Palette,v:Option<&owner::View<'_>>,i:usize,bit:u16)->Row{
    let Some(v)=v else{return EMPTY_ROW};let (a,s)=pair(p.kind(v.cells[i]));
    Row{air:if a{bit}else{0},solid:if s{bit}else{0}}
}
#[inline(never)]fn build_masked<const STRIPS:bool,C:LookupCache>(s:&Session<'_,STRIPS,C>,p:&Palette,k:Key,out:&mut Vec<Vertex>,limit:usize,require_dense:bool)->Result<(Signature,Stats),Error>{
    if limit>MAX_SECTION_VERTICES||out.capacity()>limit{return Err(Error::Limit)}
    let(center,neighbors)=views(s,p,k)?;let signature=sig(&center,&neighbors,p);
    out.clear();let mut stats=Stats::default();let cells=center.cells;
    let mut rows=[EMPTY_ROW;256];let mut solids=0;
    for (i,r)in rows.iter_mut().enumerate(){
        *r=known_row(p,cells,i*16);
        stats.unsupported_cells+=16-(r.air|r.solid).count_ones();
        solids+=r.solid.count_ones();
    }
    // Sampling can be adversarial or noisy. Verify dense threshold with
    // the exact masks before choosing their emit path. Fall back before
    // any geometry is emitted or allocation altered.
    if require_dense&&solids<3072{return build_plain(s,p,k,out,limit)}
    for y in 0..16{for z in 0..16{
        let ri=y*16+z;let base=ri*16;let c=rows[ri];
        if c.solid==0{continue}
        let xe=edge(p,neighbors[0].as_ref(),base,0x8000);let xw=edge(p,neighbors[1].as_ref(),base+15,1);
        let zplus=if z<15{rows[ri+1]}else if let Some(v)=neighbors[4].as_ref(){known_row(p,v.cells,y*256)}else{EMPTY_ROW};
        let zminus=if z>0{rows[ri-1]}else if let Some(v)=neighbors[5].as_ref(){known_row(p,v.cells,y*256+15*16)}else{EMPTY_ROW};
        let n=[
            Row{air:(c.air>>1)|xe.air,solid:(c.solid>>1)|xe.solid},
            Row{air:(c.air<<1)|xw.air,solid:(c.solid<<1)|xw.solid},
            if y<15{rows[ri+16]}else{EMPTY_ROW},
            if y>0{rows[ri-16]}else{EMPTY_ROW},
            zplus,zminus,
        ];
        let visible=n.map(|r|c.solid&r.air);
        for r in n{stats.deferred_faces+=(c.solid&!(r.air|r.solid)).count_ones();}
        let mut bits=visible.iter().fold(0u16,|a,b|a|b);
        while bits!=0{
            let x=bits.trailing_zeros()as usize;let bit=1u16<<x;bits&=bits-1;
            let Kind::Solid(id)=p.kind(cells[base+x])else{out.clear();return Err(Error::Invariant)};
            for (f,face)in FACES.iter().enumerate(){
                if visible[f]&bit==0{continue}
                if let Err(e)=reserve6(out,limit){out.clear();return Err(e)}
                let color=p.colors[id as usize][f];
                let quad=[0,1,2,0,2,3].map(|c|{
                    let [u,v,w]=face.corners[c];Vertex{position:[x as f32+u,y as f32+v,z as f32+w],color}
                });
                out.extend_from_slice(&quad);stats.known_faces+=1;
            }
        }
    }}
    debug_assert_eq!(out.len(),stats.known_faces as usize*6);
    Ok((signature,stats))
}
/// Performance-only cue. Neither correctness nor collision depends on
/// the sample. 64 deterministic spread points, stop as soon as 48/64
/// is impossible. Exact density confirmation in mask setup is required.
pub fn sample_dense(cells:&[u16;4096],p:&Palette)->bool{
    let mut missed=0;
    for i in 0..64{
        if !matches!(p.kind(cells[(17+i*67)%4096]),Kind::Solid(_)){missed+=1;if missed>16{return false}}
    }
    true
}
pub fn build<const STRIPS:bool,C:LookupCache>(s:&Session<'_,STRIPS,C>,p:&Palette,k:Key,out:&mut Vec<Vertex>,limit:usize)->Result<(Signature,Stats),Error>{
    if limit>MAX_SECTION_VERTICES||out.capacity()>limit{return Err(Error::Limit)}
    let c=s.view(k).ok_or(Error::Missing)?;
    if c.fingerprint!=p.fingerprint(){return Err(Error::Policy)}
    if sample_dense(c.cells,p){build_masked(s,p,k,out,limit,true)}else{build_plain(s,p,k,out,limit)}
}
pub fn force_mask<const STRIPS:bool,C:LookupCache>(s:&Session<'_,STRIPS,C>,p:&Palette,k:Key,out:&mut Vec<Vertex>,limit:usize)->Result<(Signature,Stats),Error>{
    build_masked(s,p,k,out,limit,false)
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
