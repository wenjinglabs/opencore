// SPDX-License-Identifier: Apache-2.0
//! Deterministic original low hill/path terrain. One world Y layer 0 only.
//! No Minecraft generation, mods, assets, world I/O, or implicit loading.
use crate::{owner::{Registry,Key,codec::{self,ColdSection,CELLS,HEADER,registry::{EXTENSION_START,REGISTRY_VERSION}},residency::MAX_COORD},section_play::ORIGINAL};
const TILE:i32=32;
const SIDE:usize=16;
const _:()=assert!(TILE%SIDE as i32==0);
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Coordinate,Layer,Policy,Codec(codec::Error)}
impl From<codec::Error> for Error{fn from(e:codec::Error)->Self{Self::Codec(e)}}
type R<T>=Result<T,Error>;
// Logical original indices: 0 air, 1 green, 2 fill, 3 rock, 4 path.
// Other approved materials intentionally absent from procedural terrain.
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Column{top:u8,surface:u8}
impl Column{
    #[inline]fn id(self,y:u8)->usize{
        if y>self.top{0}
        else if y==self.top{self.surface as usize}
        else if y+2>=self.top{2}
        else{3}
    }
}
fn lattice(seed:u32,x:i32,z:i32)->u32{
    // Fixed wrapping integer mixer, not platform RNG, no global float.
    let mut h=(seed as u64).wrapping_add(0x9e3779b97f4a7c15)
        ^(x as u32 as u64).wrapping_mul(0xbf58476d1ce4e5b9)
        ^(z as u32 as u64).wrapping_mul(0x94d049bb133111eb);
    h=(h^(h>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
    h=(h^(h>>27)).wrapping_mul(0x94d049bb133111eb);
    ((h^(h>>31))%6) as u32
}
#[inline]fn top(v:[u32;4],fx:u32,fz:u32)->u8{
    const T:u32=TILE as u32;
    let a=v[0]*(T-fx)+v[1]*fx;
    let b=v[2]*(T-fx)+v[3]*fx;
    2+((a*(T-fz)+b*fz)/(T*T)) as u8
}
fn corners(seed:u32,gx:i32,gz:i32)->[u32;4]{
    [lattice(seed,gx,gz),lattice(seed,gx+1,gz),lattice(seed,gx,gz+1),lattice(seed,gx+1,gz+1)]
}
// Original three-wide deterministic path family, period64 along global Z.
// Winding center changes at most one block per adjacent X, so consecutive
// path strips overlap. No height changes relative to the traversable hills.
#[inline]fn path_center(seed:u32,x:i32)->i32{
    let p=(i64::from(x)+i64::from(seed&63)).rem_euclid(64)as i32;
    p.min(64-p)/4+((seed>>6)&63) as i32
}
#[inline]fn on_path(center:i32,z:i32)->bool{
    let lane=(i64::from(z)-i64::from(center)).rem_euclid(64);
    lane<=1||lane==63
}
pub struct Terrain{seed:u32,policy:[u8;32],ids:[u16;8]}
impl Terrain{
    /// Bind exact approved original state lines, not assumed numeric codes.
    pub fn new(reg:&Registry,seed:u32)->R<Self>{
        let mut ids=[0u16;8];
        for(i,line)in ORIGINAL.iter().enumerate(){
            let id=reg.parse_line(line).map_err(|_|Error::Policy)?;
            let raw=id.raw();
            if reg.canonical(id)!=Some(*line)||raw.checked_sub(EXTENSION_START).is_none_or(|v|v>=64)||ids[..i].contains(&raw){return Err(Error::Policy)}
            ids[i]=raw;
        }
        Ok(Self{seed,policy:reg.fingerprint(),ids})
    }
    fn origin(&self,reg:&Registry,k:Key,layer:i32)->R<[i32;3]>{
        if self.policy!=reg.fingerprint(){return Err(Error::Policy)}
        // This experiment is one layer. Explicitly reject other layers
        // rather than inventing unbounded sky/bedrock or a new world scope.
        if layer!=0{return Err(Error::Layer)}
        if !(-MAX_COORD..=MAX_COORD).contains(&k.x)||!(-MAX_COORD..=MAX_COORD).contains(&k.z){return Err(Error::Coordinate)}
        Ok([k.x.checked_mul(16).ok_or(Error::Coordinate)?,0,k.z.checked_mul(16).ok_or(Error::Coordinate)?])
    }
    fn column(&self,x:i32,z:i32)->Column{
        let gx=x.div_euclid(TILE);let gz=z.div_euclid(TILE);
        let fx=x.rem_euclid(TILE)as u32;let fz=z.rem_euclid(TILE)as u32;
        Column{top:top(corners(self.seed,gx,gz),fx,fz),surface:if on_path(path_center(self.seed,x),z){4}else{1}}
    }
    pub fn height_at(&self,x:i32,z:i32)->u8{self.column(x,z).top}
    pub fn path_at(&self,x:i32,z:i32)->bool{on_path(path_center(self.seed,x),z)}
    pub fn raw_at(&self,reg:&Registry,x:i32,y:u8,z:i32)->R<u16>{
        if reg.fingerprint()!=self.policy{return Err(Error::Policy)}
        if y>=16{return Err(Error::Coordinate)}
        Ok(self.ids[self.column(x,z).id(y)])
    }
    /// Exact but deliberately simple per-cell reference. Each cell calculates
    /// global integer column/material independently (no cached columns).
    pub fn fill_ref(&self,reg:&Registry,k:Key,layer:i32,out:&mut[u16;CELLS])->R<()>{
        let o=self.origin(reg,k,layer)?;
        for(i,raw)in out.iter_mut().enumerate(){
            let x=o[0]+(i%16)as i32;let y=(i/256)as u8;let z=o[2]+((i/16)%16)as i32;
            *raw=self.ids[self.column(x,z).id(y)];
        }Ok(())
    }
    /// Per-column reuse; writes 16 strided lanes, no added scratch.
    pub fn fill_columns(&self,reg:&Registry,k:Key,layer:i32,out:&mut[u16;CELLS])->R<()>{
        let o=self.origin(reg,k,layer)?;
        for z in 0..16{for x in 0..16{
            let c=self.column(o[0]+x as i32,o[2]+z as i32);
            for y in 0..16{out[y*256+z*16+x]=self.ids[c.id(y as u8)];}
        }}Ok(())
    }
    /// Reuse a section's four exact lattice values and each X path center
    /// without descriptor backing. Retain the faster strided column stores.
    pub fn fill_tile_columns(&self,reg:&Registry,k:Key,layer:i32,out:&mut[u16;CELLS])->R<()>{
        let o=self.origin(reg,k,layer)?;
        let v=corners(self.seed,o[0].div_euclid(TILE),o[2].div_euclid(TILE));
        let fx=o[0].rem_euclid(TILE)as u32;let fz=o[2].rem_euclid(TILE)as u32;
        for x in 0..16{
            let road=path_center(self.seed,o[0]+x as i32);
            for z in 0..16{
                let c=Column{top:top(v,fx+x as u32,fz+z as u32),surface:if on_path(road,o[2]+z as i32){4}else{1}};
                for y in 0..16{out[y*256+z*16+x]=self.ids[c.id(y as u8)];}
            }
        }Ok(())
    }
    fn descriptors(&self,o:[i32;3])->[Column;256]{
        // Section-aligned 16x16 never crosses a 32x32 lattice tile, even
        // negative origins. Exact same integer interpolation as reference.
        let gx=o[0].div_euclid(TILE);let gz=o[2].div_euclid(TILE);
        let fx=o[0].rem_euclid(TILE)as u32;let fz=o[2].rem_euclid(TILE)as u32;
        let v=corners(self.seed,gx,gz);
        let road:[i32;16]=std::array::from_fn(|x|path_center(self.seed,o[0]+x as i32));
        std::array::from_fn(|i|{let x=i%16;let z=i/16;
            Column{top:top(v,fx+x as u32,fz+z as u32),surface:if on_path(road[x],o[2]+z as i32){4}else{1}}
        })
    }
    /// Four lattice values per section rather than per column/cell;
    /// bounded 512 B column descriptors then contiguous output planes.
    pub fn fill_rows(&self,reg:&Registry,k:Key,layer:i32,out:&mut[u16;CELLS])->R<()>{
        let o=self.origin(reg,k,layer)?;
        let cols=self.descriptors(o);
        for (y,plane) in out.chunks_exact_mut(256).enumerate(){
            for(dst,&c)in plane.iter_mut().zip(&cols){*dst=self.ids[c.id(y as u8)];}
        }Ok(())
    }
    /// Generate canonical compact bytes directly: only original five possible
    /// states, used-only sorted palette, minimal width, validated same
    /// registry/CRC/layout. Final existing checked parse (copies encoded bytes)
    /// deliberately retained; no new unchecked constructor/format.
    pub fn encode_direct(&self,reg:&Registry,k:Key,layer:i32)->R<ColdSection>{
        let o=self.origin(reg,k,layer)?;let cols=self.descriptors(o);
        // Air and brown fill always used. Rock present iff any top>=3.
        // Surface materials present iff at least one matching column.
        let mut used=[true,false,true,false,false];let mut max_top=0u8;
        for c in &cols{used[c.surface as usize]=true;used[3]|=c.top>=3;max_top=max_top.max(c.top);}
        let n=used.iter().filter(|&&v|v).count();
        debug_assert!((3..=5).contains(&n));
        let width=if n<=4{2usize}else{4usize};
        let mut palette=[(u16::MAX,0usize);5];let mut at=0;
        for (id,&yes) in used.iter().enumerate(){if yes{palette[at]=(self.ids[id],id);at+=1;}}
        palette[..n].sort_unstable_by_key(|&(raw,_)|raw);
        let mut local=[0u8;5];
        let bytes=HEADER+2*n+CELLS*width/8+4;
        let mut b=Vec::with_capacity(bytes);
        b.extend_from_slice(b"MCC1");b.extend_from_slice(&[1,REGISTRY_VERSION,width as u8,0]);
        b.extend_from_slice(&self.policy);for x in o{b.extend_from_slice(&x.to_le_bytes());}
        b.extend_from_slice(&(n as u16).to_le_bytes());b.extend_from_slice(&[0,0]);
        for(i,&(raw,id))in palette[..n].iter().enumerate(){local[id]=i as u8;b.extend_from_slice(&raw.to_le_bytes());}
        let lanes=8/width;
        for y in 0..=max_top{
            for group in cols.chunks_exact(lanes){
                let mut byte=0u8;
                for(i,&c)in group.iter().enumerate(){byte|=local[c.id(y)]<<(i*width);}
                b.push(byte);
            }
        }
        // Every plane above maximum top is exactly known original air.
        // This is a generated-value proof, not sparse decoding/unknown air.
        let mut air_byte=0u8;for i in 0..lanes{air_byte|=local[0]<<(i*width);}
        b.resize(bytes-4,air_byte);
        let crc=codec::crc32(&b);b.extend_from_slice(&crc.to_le_bytes());
        debug_assert_eq!(b.len(),bytes);
        Ok(ColdSection::parse(reg,&b)?)
    }
}
const _:()=assert!(size_of::<Column>()==2);
