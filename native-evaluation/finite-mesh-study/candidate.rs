// SPDX-License-Identifier: Apache-2.0
//! Isolated generic bounded 8/9 material FaceTable for same float renderer.
//! Mechanically adapted from existing original typed-mesh-fast candidate;
//! no production source changes.
//! Only reads validated PlayableTypedWorld, never writes cells or raw IDs.
use crate::{slots::{PlayableTypedWorld,Error,manifest::registry::EXTENSION_START,CELLS},world::{Vertex,WIDTH,HEIGHT,DEPTH}};
include!("../unified-slot-game/faces.rs");
const W:usize=WIDTH as usize;
const H:usize=HEIGHT as usize;
const D:usize=DEPTH as usize;
const PLANE:usize=W*D;
const _:()=assert!(W*H*D==CELLS);

pub struct FaceTable<const MAX:usize=8>{
    policy:[u8;32],
    air:u16,
    count:u16,
    colors:[[[f32;3];6];MAX],
}
impl<const MAX:usize> FaceTable<MAX>{
    const CHECK:()=assert!(MAX==8||MAX==9);
    /// Build once from the immutable same-world material policy. Any future
    /// catalog exceeding the chosen 8/9-entry bound takes the reference path.
    /// Every accepted raw index has an exact validated color and solidity.
    pub fn new(w:&PlayableTypedWorld)->Result<Option<Self>,Error>{
        let ()=Self::CHECK;
        let catalog=w.catalog();let count=catalog.material_count();
        if count>MAX{return Ok(None)}
        if count==0{return Err(Error::UnsupportedMaterial)}
        let policy=catalog.policy_fingerprint();let air=w.air_raw();
        if air.checked_sub(EXTENSION_START).is_none_or(|v|usize::from(v)>=count){return Err(Error::UnknownCode)}
        let mut colors=[[[0.;3];6];MAX];
        for (i,slot) in colors[..count].iter_mut().enumerate(){
            let raw=EXTENSION_START+i as u16;
            let bound=catalog.bind_raw(raw,policy)?;
            let material=catalog.material(bound)?;
            if material.solid!=(raw!=air)||!material.rgb.iter().all(|v|v.is_finite()){
                return Err(Error::UnsupportedMaterial)
            }
            for (f,face) in FACES.iter().enumerate(){
                slot[f]=material.rgb.map(|v|v*face.brightness);
            }
        }
        Ok(Some(Self{policy,air,count:count as u16,colors}))
    }
    pub fn backing_bytes(&self)->usize{size_of::<Self>()}
    /// True: produced complete fast mesh. False: caller must run the exact
    /// existing reference (unusual preallocated capacity); out untouched.
    /// Error: no mesh/cache may be published, output cleared. Policy identity,
    /// air ID, table extent and cell shape checked before reading the array.
    pub fn build(&self,w:&PlayableTypedWorld,out:&mut Vec<Vertex>)->Result<bool,Error>{
        if self.policy!=w.catalog().policy_fingerprint()||self.air!=w.air_raw()||
            usize::from(self.count)!=w.catalog().material_count(){
            out.clear();return Err(Error::PolicyMismatch)
        }
        let cap=out.capacity();
        if cap!=0&&(cap<4||!cap.is_power_of_two()){return Ok(false)}
        let cells:&[u16;CELLS]=match w.cells().try_into(){
            Ok(v)=>v,Err(_)=>{out.clear();return Err(Error::Length)}
        };
        out.clear();
        if cells.iter().all(|&raw|raw==self.air){return Ok(true)}
        let color_range=&self.colors[..usize::from(self.count)];
        for y in 0..H{for z in 0..D{
            let base=(y*D+z)*W;
            for x in 0..W{
                let i=base+x;let raw=cells[i];
                if raw==self.air{continue}
                let Some(color)=raw.checked_sub(EXTENSION_START).and_then(|id|color_range.get(usize::from(id)))else{
                    out.clear();return Err(Error::UnknownCode)
                };
                // Guards precede each index. Outside finite world remains air.
                let mut faces=0u8;
                if x==W-1||cells[i+1]==self.air{faces|=1}
                if x==0||cells[i-1]==self.air{faces|=2}
                if y==H-1||cells[i+PLANE]==self.air{faces|=4}
                if y==0||cells[i-PLANE]==self.air{faces|=8}
                if z==D-1||cells[i+W]==self.air{faces|=16}
                if z==0||cells[i-W]==self.air{faces|=32}
                while faces!=0{
                    let f=faces.trailing_zeros()as usize;faces&=faces-1;
                    let face=&FACES[f];let rgb=color[f];
                    // Same capacity seed as six original pushes. With pow2
                    // capacity≥4, bulk append grows by same doubling rule.
                    if out.capacity()==0{out.reserve(4)}
                    let quad=[0,1,2,0,2,3].map(|c|{
                        let [u,v,w]=face.corners[c];
                        Vertex{position:[x as f32+u,y as f32+v,z as f32+w],color:rgb}
                    });
                    out.extend_from_slice(&quad);
                }
            }
        }}
        Ok(true)
    }
}
