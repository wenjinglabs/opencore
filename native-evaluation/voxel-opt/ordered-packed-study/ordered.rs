// SPDX-License-Identifier: Apache-2.0
//! Exact original ordered unit-face packed mesh experiment, no greedy merge.
use crate::{mesh::PackedVertex,world::{World,WIDTH,HEIGHT,DEPTH}};
const W:usize=WIDTH as usize;
const H:usize=HEIGHT as usize;
const D:usize=DEPTH as usize;
const PLANE:usize=W*D;
const CORNERS:[[[u8;3];4];6]=[
 [[1,0,0],[1,1,0],[1,1,1],[1,0,1]],
 [[0,0,1],[0,1,1],[0,1,0],[0,0,0]],
 [[0,1,1],[1,1,1],[1,1,0],[0,1,0]],
 [[0,0,0],[1,0,0],[1,0,1],[0,0,1]],
 [[1,0,1],[1,1,1],[0,1,1],[0,0,1]],
 [[0,0,0],[0,1,0],[1,1,0],[1,0,0]],
];
pub fn build(world:&World,out:&mut Vec<PackedVertex>){
    out.clear();let blocks=world.mesh_blocks();
    if blocks.iter().all(|&b|b==0){return}
    for y in 0..H{for z in 0..D{let base=(y*D+z)*W;for x in 0..W{
        let i=base+x;let b=blocks[i];if b==0{continue}
        let mut faces=0u8;
        if x==W-1||blocks[i+1]==0{faces|=1}
        if x==0||blocks[i-1]==0{faces|=2}
        if y==H-1||blocks[i+PLANE]==0{faces|=4}
        if y==0||blocks[i-PLANE]==0{faces|=8}
        if z==D-1||blocks[i+W]==0{faces|=16}
        if z==0||blocks[i-W]==0{faces|=32}
        while faces!=0{
            let f=faces.trailing_zeros()as usize;faces&=faces-1;
            let code=b*6+f as u8;
            // Same first-push minimum allocation for 4-byte packed vertices
            // (8 entries), and no geometry merge or order change.
            if out.capacity()==0{out.reserve(8)}
            let quad=[0,1,2,0,2,3].map(|c|{
                let [u,v,w]=CORNERS[f][c];
                PackedVertex{data:[x as u8+u,y as u8+v,z as u8+w,code]}
            });
            out.extend_from_slice(&quad);
        }
    }}}
}
