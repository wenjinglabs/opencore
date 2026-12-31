//! Original greedy chunk mesh: finite 16×24×16 chunks, 4-byte vertices.
//! Each plane is swept once for both directions; only solid/air boundaries
//! owned by this chunk are emitted, reading actual world neighbors at seams.
use crate::world::{World,WIDTH,HEIGHT,DEPTH};

pub const CHUNK_COUNT:usize=4;
const EDGE:i32=16;
const SIZE:[i32;3]=[EDGE,HEIGHT,EDGE];
const MASK_MAX:usize=(HEIGHT*EDGE) as usize;
const _:()=assert!(WIDTH==2*EDGE&&DEPTH==2*EDGE&&HEIGHT<=255&&WIDTH<=255&&DEPTH<=255);

#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct PackedVertex{pub data:[u8;4]}
const _:()=assert!(size_of::<PackedVertex>()==4);

/// Codes 0..5 are reserved for air, never emitted. For block 1..6 the code is
/// block*6+face, where 0=+X,1=-X,2=+Y,3=-Y,4=+Z,5=-Z.
/// Exact display palette and flat face brightness from original world.rs.
pub fn palette()->[[f32;3];42] {
    const BASE:[[f32;3];7]=[
        [0.0,0.0,0.0],[0.35,0.65,0.28],[0.48,0.29,0.16],[0.48,0.51,0.54],
        [0.84,0.76,0.49],[0.53,0.34,0.18],[0.19,0.48,0.25],
    ];
    const SHADE:[f32;6]=[0.79,0.66,1.0,0.53,0.72,0.86];
    let mut colors=[[0.;3];42];
    for (block,b) in BASE.iter().enumerate(){for (face,f) in SHADE.iter().enumerate(){
        colors[block*6+face]=[b[0]*f,b[1]*f,b[2]*f];
    }}
    colors
}

/// Reuses caller scratch allocation. A rectangle can combine only identical
/// visible block+normal cells, never span beyond its owning chunk. Vertices
/// are integer world coordinates, outer boundaries inclusive, triangles CCW.
pub fn build_chunk(world:&World,chunk:usize,out:&mut Vec<PackedVertex>){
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
    blocks:&[u8;WORLD_VOLUME],min:[i32;3],mask:&mut [u8;MASK_MAX],out:&mut Vec<PackedVertex>,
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
    min:[i32;3],plane:i32,u:usize,end:usize,v:usize,bottom:usize,code:u8,out:&mut Vec<PackedVertex>,
){
    let mut corners=[PackedVertex{data:[0;4]};4];
    for (i,(x,y)) in [(u,v),(end,v),(end,bottom),(u,bottom)].into_iter().enumerate(){
        let mut p=min;p[N]+=plane;p[U]+=x as i32;p[V]+=y as i32;
        corners[i]=PackedVertex{data:[p[0] as u8,p[1] as u8,p[2] as u8,code]};
    }
    // Match the original face-specific corner order (and hence CCW winding)
    // for a unit square, extended over a greedy rectangle.
    const ORDER:[[usize;4];6]=[[0,1,2,3],[3,2,1,0],[3,2,1,0],[0,1,2,3],[1,2,3,0],[0,3,2,1]];
    let [a,b,c,d]=ORDER[(code%6)as usize];
    out.extend_from_slice(&[corners[a],corners[b],corners[c],corners[a],corners[c],corners[d]]);
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::collections::HashSet;
    const DIRS:[[i32;3];6]=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
    type Unit=([i32;3],u8);
    fn oracle(world:&World,chunk:usize)->HashSet<Unit>{
        let x0=(chunk%2)as i32*16;let z0=(chunk/2)as i32*16;
        let mut set=HashSet::new();
        for y in 0..HEIGHT{for z in z0..z0+16{for x in x0..x0+16{
            let b=world.get(x,y,z);
            if b!=0{for (f,[dx,dy,dz]) in DIRS.iter().copied().enumerate(){
                if world.get(x+dx,y+dy,z+dz)==0{set.insert(([x,y,z],b*6+f as u8));}
            }}
        }}}
        set
    }
    fn unpack(out:&[PackedVertex])->HashSet<Unit>{
        assert_eq!(out.len()%6,0);
        let mut set=HashSet::new();
        for quad in out.chunks_exact(6){
            let code=quad[0].data[3];assert!((6..42).contains(&code));assert!(quad.iter().all(|v|v.data[3]==code));
            let axis=(code%6/2)as usize;let positive=code%2==0;
            let point=|v:PackedVertex|[v.data[0]as i32,v.data[1]as i32,v.data[2]as i32];
            let p:Vec<_>=quad.iter().copied().map(point).collect();
            let normal=DIRS[(code%6)as usize];
            let e0=p[axis.min(2)][axis]; // constant axis coordinate regardless of triangle order
            assert!(p.iter().all(|v|v[axis]==e0));
            assert_eq!(p[0],p[3]);assert_eq!(p[2],p[4]);
            for tri in p.chunks_exact(3){
                let a=std::array::from_fn::<_,3,_>(|k|tri[1][k]-tri[0][k]);
                let b=std::array::from_fn::<_,3,_>(|k|tri[2][k]-tri[0][k]);
                let cross=[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
                assert!(cross[axis]*normal[axis]>0);for k in 0..3{if k!=axis{assert_eq!(cross[k],0);}}
            }
            let lo=std::array::from_fn::<_,3,_>(|k|p.iter().map(|q|q[k]).min().unwrap());
            let hi=std::array::from_fn::<_,3,_>(|k|p.iter().map(|q|q[k]).max().unwrap());
            let tangents:Vec<_>=(0..3).filter(|&a|a!=axis).collect();
            let (u,v)=(tangents[0],tangents[1]);assert!(hi[u]>lo[u]&&hi[v]>lo[v]);
            for j in lo[v]..hi[v]{for i in lo[u]..hi[u]{
                let mut cell=lo;cell[axis]-=i32::from(positive);cell[u]=i;cell[v]=j;
                assert!(set.insert((cell,code)),"duplicate unit face");
            }}
        }
        set
    }
    fn verify(w:&World){let mut m=Vec::new();for c in 0..CHUNK_COUNT{build_chunk(w,c,&mut m);assert_eq!(unpack(&m),oracle(w,c));}
        build_chunk(w,CHUNK_COUNT,&mut m);assert!(m.is_empty());}
    fn fill(w:&mut World,f:impl Fn(i32,i32,i32)->u8){
        for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{w.set(x,y,z,f(x,y,z));}}}
    }
    #[test] fn directed_and_random_coverage(){
        let mut w=World::new(1);verify(&w);
        fill(&mut w,|_,_,_|0);verify(&w);
        w.set(15,3,15,1);w.set(16,3,15,2);w.set(15,3,16,3);w.set(16,3,16,4);verify(&w);
        fill(&mut w,|_,_,_|3);verify(&w);let mut m=Vec::new();
        for c in 0..CHUNK_COUNT{build_chunk(&w,c,&mut m);assert_eq!(m.len(),24,"full world has four boundary rectangles per corner chunk");}
        fill(&mut w,|x,y,z|if (x+y+z)%2==0{1}else{0});verify(&w);
        for seed in 0..6u32{
            let mut state=seed+1;for _ in 0..3000{state^=state<<13;state^=state>>17;state^=state<<5;
                let x=(state%WIDTH as u32)as i32;let y=((state>>5)%HEIGHT as u32)as i32;let z=((state>>12)%DEPTH as u32)as i32;
                w.set(x,y,z,((state>>17)%7)as u8);
            }verify(&w);
        }
    }
    #[test]fn palette_matches_original_face_order(){
        let mut w=World::new(0);fill(&mut w,|_,_,_|0);let mut old=Vec::new();let mut packed=Vec::new();let colors=palette();
        for b in 1..=6u8{
            w.set(5,7,9,b);w.mesh(&mut old);assert_eq!(old.len(),36);
            build_chunk(&w,0,&mut packed);assert_eq!(packed.len(),36);
            // One exposed single block, each face code distinct. Match all
            // six original triangle vertices and colors exactly (not epsilon).
            for (f,quad) in old.chunks_exact(6).enumerate(){
                let code=b*6+f as u8;
                let p=packed.chunks_exact(6).find(|q|q[0].data[3]==code).unwrap();
                for (v,r) in quad.iter().zip(p){assert_eq!(v.position,[r.data[0]as f32,r.data[1]as f32,r.data[2]as f32]);assert_eq!(v.color,colors[code as usize]);}
            }
        }
    }
}
