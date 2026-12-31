//! Isolated candidate: same native greedy mask scan, one 8-byte quad per rectangle.
//! Each plane is swept once for both directions; only solid/air boundaries
//! owned by this chunk are emitted, reading actual world neighbors at seams.
use crate::world::{World,WIDTH,HEIGHT,DEPTH};

pub const CHUNK_COUNT:usize=4;
const EDGE:i32=16;
const SIZE:[i32;3]=[EDGE,HEIGHT,EDGE];
const MASK_MAX:usize=(HEIGHT*EDGE) as usize;
const _:()=assert!(WIDTH==2*EDGE&&DEPTH==2*EDGE&&HEIGHT<=255&&WIDTH<=255&&DEPTH<=255);

/// Eight bytes, 4-byte aligned, world-space integer origin + face/material
/// + tangent extents. Padding stays zero. One instance is one greedy quad.
#[repr(C,align(4))]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Quad{pub data:[u8;8]}
const _:()=assert!(size_of::<Quad>()==8);
const LIMITS:[u16;3]=[WIDTH as u16,HEIGHT as u16,DEPTH as u16];
const TANGENTS:[[usize;2];3]=[[1,2],[0,2],[0,1]];
const ORDER:[[usize;4];6]=[[0,1,2,3],[3,2,1,0],[3,2,1,0],[0,1,2,3],[1,2,3,0],[0,3,2,1]];
impl Quad{
    /// Decoder precondition also used before uploading externally held Vec data.
    pub fn valid(self)->bool{
        let [x,y,z,code,du,dv,a,b]=self.data;
        if !(6..42).contains(&code)||du==0||dv==0||a!=0||b!=0{return false}
        let origin=[u16::from(x),u16::from(y),u16::from(z)];
        if (0..3).any(|i|origin[i]>LIMITS[i]){return false}
        let [u,v]=TANGENTS[(code%6/2)as usize];
        origin[u]+u16::from(du)<=LIMITS[u]&&origin[v]+u16::from(dv)<=LIMITS[v]
    }
    /// Exact CPU reference expansion, only used in tests/diagnostics, not rendering.
    pub fn expand(self)->Option<[[u8;4];6]>{
        if !self.valid(){return None}
        let [x,y,z,code,du,dv,_,_]=self.data;
        let face=(code%6)as usize;let [u,v]=TANGENTS[face/2];
        let [a,b,c,d]=ORDER[face];
        Some([a,b,c,a,c,d].map(|corner|{
            let mut p=[x,y,z,code];
            if corner==1||corner==2{p[u]+=du}
            if corner==2||corner==3{p[v]+=dv}
            p
        }))
    }
}
/// Reuses caller scratch allocation. A rectangle can combine only identical
/// visible block+normal cells, never span beyond its owning chunk. Vertices
/// are integer world coordinates, outer boundaries inclusive, triangles CCW via expansion.
pub fn build_chunk(world:&World,chunk:usize,out:&mut Vec<Quad>){
    out.clear();
    if chunk>=CHUNK_COUNT{return;}
    let min=[(chunk%2)as i32*EDGE,0,(chunk/2)as i32*EDGE];
    let mut mask=[0u8;MASK_MAX];
    let blocks=world.mesh_blocks();
    sweep::<0,1,2>(blocks,min,&mut mask,out);
    sweep::<1,0,2>(blocks,min,&mut mask,out);
    sweep::<2,0,1>(blocks,min,&mut mask,out);
}

const WORLD_SIZE:[i32;3]=[WIDTH,HEIGHT,DEPTH];
const WORLD_VOLUME:usize=(WIDTH*HEIGHT*DEPTH)as usize;
const STRIDE:[usize;3]=[1,(WIDTH*DEPTH) as usize,WIDTH as usize];

#[inline]fn face<const N:usize,const LOW:bool,const HIGH:bool>(lo:u8,hi:u8)->u8 {
    if LOW&&lo!=0&&hi==0{lo*6+N as u8*2}
    else if HIGH&&hi!=0&&lo==0{hi*6+N as u8*2+1}
    else{0}
}
/// The two planes are known in-bounds before entering the inner loop:
/// no per-voxel world bounds checks or coordinate multiplication. For the
/// x-contiguous tangents, use safe zipped rows amenable to vectorization.
#[inline]
fn pair_mask<const N:usize,const U:usize,const V:usize,const LOW:bool,const HIGH:bool>(
    blocks:&[u8;WORLD_VOLUME],lo:usize,hi:usize,mask:&mut [u8],w:usize,
){
    for (v,row) in mask.chunks_exact_mut(w).enumerate(){
        let lo=lo+v*STRIDE[V];let hi=hi+v*STRIDE[V];
        if STRIDE[U]==1 {
            for ((dst,&a),&b) in row.iter_mut().zip(&blocks[lo..lo+w]).zip(&blocks[hi..hi+w]){
                *dst=face::<N,LOW,HIGH>(a,b);
            }
        }else{
            for (u,dst) in row.iter_mut().enumerate(){
                let d=u*STRIDE[U];*dst=face::<N,LOW,HIGH>(blocks[lo+d],blocks[hi+d]);
            }
        }
    }
}
#[inline]
fn edge_mask<const N:usize,const U:usize,const V:usize,const POSITIVE:bool>(
    blocks:&[u8;WORLD_VOLUME],base:usize,mask:&mut [u8],w:usize,
){
    for (v,row) in mask.chunks_exact_mut(w).enumerate(){
        let row_base=base+v*STRIDE[V];
        if STRIDE[U]==1 {
            for (dst,&b) in row.iter_mut().zip(&blocks[row_base..row_base+w]){
                *dst=if b==0{0}else{b*6+N as u8*2+u8::from(!POSITIVE)};
            }
        }else{
            for (u,dst) in row.iter_mut().enumerate(){
                let b=blocks[row_base+u*STRIDE[U]];
                *dst=if b==0{0}else{b*6+N as u8*2+u8::from(!POSITIVE)};
            }
        }
    }
}

fn sweep<const N:usize,const U:usize,const V:usize>(
    blocks:&[u8;WORLD_VOLUME],min:[i32;3],mask:&mut [u8;MASK_MAX],out:&mut Vec<Quad>,
){
    let w=SIZE[U]as usize;let h=SIZE[V]as usize;
    let start=min[0]as usize+min[1]as usize*STRIDE[1]+min[2]as usize*STRIDE[2];
    for s in 0..=SIZE[N] {
        let plane=start+s as usize*STRIDE[N];
        let active=&mut mask[..w*h];
        // A missing neighbor outside the world is air. A neighboring chunk
        // contributes occupancy only; faces are owned by this chunk's cells.
        if s==0 {
            if min[N]==0{edge_mask::<N,U,V,false>(blocks,plane,active,w);}
            else{pair_mask::<N,U,V,false,true>(blocks,plane-STRIDE[N],plane,active,w);}
        }else if s==SIZE[N] {
            if min[N]+s==WORLD_SIZE[N]{edge_mask::<N,U,V,true>(blocks,plane-STRIDE[N],active,w);}
            else{pair_mask::<N,U,V,true,false>(blocks,plane-STRIDE[N],plane,active,w);}
        }else{
            pair_mask::<N,U,V,true,true>(blocks,plane-STRIDE[N],plane,active,w);
        }
        for v in 0..h {
            let mut u=0;
            while u<w {
                let code=mask[v*w+u];
                if code==0{u+=1;continue;}
                let mut end=u+1;
                while end<w&&mask[v*w+end]==code{end+=1;}
                let mut bottom=v+1;
                while bottom<h&&mask[bottom*w+u..bottom*w+end].iter().all(|&m|m==code){bottom+=1;}
                // Mark covered cells exactly once. Width-first greedy is
                // deterministic, not promised globally minimum rectangles.
                for y in v..bottom{mask[y*w+u..y*w+end].fill(0);}
                emit::<N,U,V>(min,s,u,end,v,bottom,code,out);
                u=end;
            }
        }
    }
}
#[allow(clippy::too_many_arguments)]
#[inline]
fn emit<const N:usize,const U:usize,const V:usize>(
    min:[i32;3],plane:i32,u:usize,end:usize,v:usize,bottom:usize,code:u8,out:&mut Vec<Quad>,
){
    let mut origin=min;origin[N]+=plane;origin[U]+=u as i32;origin[V]+=v as i32;
    // Same scan/greedy rectangle order as native mesh.rs; only emission differs.
    out.push(Quad{data:[origin[0] as u8,origin[1] as u8,origin[2] as u8,code,
        (end-u) as u8,(bottom-v) as u8,0,0]});
}
