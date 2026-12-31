// SPDX-License-Identifier: Apache-2.0
//! Original mesh for an explicitly supported typed full-cube subset.
//! No Minecraft assets, rendering model or texture definitions. Unknown
//! neighbors defer occupied boundary faces; unsupported shape/state rejects.
use crate::world::{Neighborhood,SectionView,StateId};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Unsupported{
    pub state:u8,
    pub local:[i32;3], // center-relative coordinate (one face halo allowed)
}
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Quad{raw:[u8;8]}
const _:()=assert!(size_of::<Quad>()==8);
impl Quad{
    pub fn bytes(self)->[u8;8]{self.raw}
    pub fn origin(self)->[u8;3]{[self.raw[0],self.raw[1],self.raw[2]]}
    pub fn extents(self)->[u8;2]{[self.raw[3],self.raw[4]]}
    pub fn face(self)->u8{self.raw[5]}
    pub fn state(self)->u8{self.raw[6]}
    /// 0=full-cube material role, 1=log sides, 2=log end. Only original
    /// abstract role; no textures/assets or claim of Minecraft visual parity.
    pub fn role(self)->u8{self.raw[7]}
    /// Integer CCW corners viewed from outside the face. Triangle order:
    /// 0,1,2 and 0,2,3. Caller can convert to local-space GPU vertices.
    pub fn corners(self)->[[u8;3];4]{
        let (u,v)=axes(self.face()as usize);
        let [w,h]=self.extents();
        let a=self.origin();let mut b=a;b[u]+=w;let mut c=b;c[v]+=h;let mut d=a;d[v]+=h;
        if matches!(self.face(),1|3|4){[a,b,c,d]}else{[a,d,c,b]}
    }
}
#[derive(Debug,Default,PartialEq,Eq)]
pub struct Mesh{
    pub quads:Vec<Quad>,
    /// For each face +X,-X,+Y,-Y,+Z,-Z: 16 rows v, 16 bits in u.
    /// Marks own solid face with unknown neighbor; these faces are not drawn.
    pub deferred:[[u16;16];6],
}
impl Mesh{
    pub fn deferred_count(&self)->u32 {self.deferred.iter().flatten().map(|v|v.count_ones()).sum()}
    pub fn backing_bytes(&self)->usize {self.quads.capacity()*size_of::<Quad>()+size_of::<[[u16;16];6]>()}
}
#[inline] fn classify(id:StateId,local:[i32;3])->Result<u8,Unsupported>{
    match id.byte(){
        0..=2=>Ok(0), // three exact typed air identities are empty for this mesh
        raw @ (3..=6|9..=11)=>Ok(raw),
        state=>Err(Unsupported{state,local}),
    }
}
#[inline] fn supported_raw(id:StateId)->u8{
    match id.byte(){0..=2=>0,raw=>raw}
}
#[inline] fn axes(face:usize)->(usize,usize){
    match face/2{0=>(2,1),1=>(0,2),2=>(0,1),_=>unreachable!()}
}
#[inline] fn cell(face:usize,s:usize,u:usize,v:usize)->[usize;3]{
    let(a,b)=axes(face);let mut p=[0;3];p[face/2]=s;p[a]=u;p[b]=v;p
}
#[inline] fn index(p:[usize;3])->usize{p[0]+16*p[2]+256*p[1]}
#[inline] fn at(view:SectionView<'_>,p:[usize;3])->StateId{view.at(index(p)).unwrap()}
#[inline] fn positive(face:usize)->bool{face%2==0}
#[inline] fn boundary_s(face:usize)->usize{if positive(face){15}else{0}}
#[inline] fn opposite_s(face:usize)->usize{if positive(face){0}else{15}}
#[inline] fn halo(n:&Neighborhood<'_>,face:usize,u:usize,v:usize)->Option<StateId>{
    n.neighbors[face].map(|neighbor|at(neighbor,cell(face,opposite_s(face),u,v)))
}
#[inline] fn role(state:u8,face:usize)->u8{
    if (9..=11).contains(&state){if (state-9)as usize==face/2{2}else{1}}else{0}
}
// Reject all unsupported center cells. Need neighbor support only at face-
// adjacent occupied center cells; unrelated neighbor interior is irrelevant.
fn preflight(n:&Neighborhood<'_>)->Result<(),Unsupported>{
    match n.center{
        SectionView::Uniform(id)=>{if classify(id,[0;3])?==0{return Ok(())}},
        SectionView::Dense(c)=>{
            for(i,&id)in c.iter().enumerate(){classify(id,[(i%16)as i32,(i/256)as i32,((i/16)%16)as i32])?;}
        }
    }
    for face in 0..6{
        let Some(neighbor)=n.neighbors[face]else{continue};
        // Known supported uniform neighbor cannot introduce unsupported cells.
        if let SectionView::Uniform(id)=neighbor {
            if classify(id,[0;3]).is_ok(){continue}
        }
        for v in 0..16{for u in 0..16{
            if supported_raw(at(n.center,cell(face,boundary_s(face),u,v)))==0{continue}
            let mut p=cell(face,boundary_s(face),u,v).map(|x|x as i32);
            p[face/2]=if positive(face){16}else{-1};
            classify(at(neighbor,cell(face,opposite_s(face),u,v)),p)?;
        }}
    }
    Ok(())
}
#[inline] fn emit(out:&mut Mesh,face:usize,s:usize,u:usize,v:usize,w:usize,h:usize,state:u8){
    let mut p=cell(face,s,u,v);
    if positive(face){p[face/2]+=1;}
    out.quads.push(Quad{raw:[p[0]as u8,p[1]as u8,p[2]as u8,w as u8,h as u8,face as u8,state,role(state,face)]});
}
fn emit_plane(out:&mut Mesh,face:usize,s:usize,mask:&mut [u8;256],greedy:bool){
    for v in 0..16{let mut u=0;while u<16{
        let code=mask[16*v+u];if code==0{u+=1;continue}
        if !greedy{emit(out,face,s,u,v,1,1,code);u+=1;continue}
        let mut end=u+1;while end<16&&mask[v*16+end]==code{end+=1;}
        let mut bottom=v+1;
        while bottom<16&&mask[bottom*16+u..bottom*16+end].iter().all(|&x|x==code){bottom+=1;}
        for y in v..bottom{mask[y*16+u..y*16+end].fill(0);}
        emit(out,face,s,u,v,end-u,bottom-v,code);u=end;
    }}
}
/// Reference builder uses exactly the same face discovery, support gate and
/// uniform interior shortcut, but emits one 8-byte unit quad per visible face.
/// Candidate differs only in deterministic rectangle merging (and full
/// uniform boundary output shortcut). Both preserve exact oriented unit faces.
/// Validation occurs before clearing output; unsupported input changes nothing.
pub fn build(n:&Neighborhood<'_>,out:&mut Mesh,greedy:bool)->Result<(),Unsupported>{
    preflight(n)?;
    out.quads.clear();out.deferred=[[0;16];6];
    match n.center{
        SectionView::Uniform(id)=>{
            let state=supported_raw(id);if state==0{return Ok(())}
            for face in 0..6{
                let s=boundary_s(face);
                match n.neighbors[face]{
                    None=>out.deferred[face].fill(u16::MAX),
                    Some(SectionView::Uniform(id))=>{
                        if supported_raw(id)==0{
                            if greedy{emit(out,face,s,0,0,16,16,state)}
                            else{let mut mask=[state;256];emit_plane(out,face,s,&mut mask,false)}
                        }
                    }
                    Some(SectionView::Dense(_))=>{
                        let mut mask=[0;256];
                        for v in 0..16{for u in 0..16{
                            if supported_raw(halo(n,face,u,v).unwrap())==0{mask[16*v+u]=state;}
                        }}
                        emit_plane(out,face,s,&mut mask,greedy);
                    }
                }
            }
        }
        SectionView::Dense(c)=>{
            let mut mask=[0;256];
            for face in 0..6{for s in 0..16{
                for v in 0..16{for u in 0..16{
                    let i=v*16+u;mask[i]=0;
                    let p=cell(face,s,u,v);let state=supported_raw(c[index(p)]);
                    if state==0{continue}
                    if s==boundary_s(face){
                        if let Some(next)=halo(n,face,u,v){
                            if supported_raw(next)==0{mask[i]=state;}
                        }else{out.deferred[face][v]|=1u16<<u;}
                    }else{
                        let mut q=p;
                        if positive(face){q[face/2]+=1}else{q[face/2]-=1}
                        if supported_raw(c[index(q)])==0{mask[i]=state;}
                    }
                }}
                emit_plane(out,face,s,&mut mask,greedy);
            }}
        }
    }
    Ok(())
}
