#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Extract the exact frozen controller and face constants mechanically.
No second hand-written physics implementation. Fails on unexpected source."""
from pathlib import Path
import subprocess
HERE=Path(__file__).resolve().parent
REPO=Path(subprocess.check_output(["git","-C",str(HERE),"rev-parse","--show-toplevel"],text=True).strip())
PIN="5500eef3f7d2c639d5ecf10d1899c0ead33d00a6"
def read(name):
    return subprocess.check_output(["git","-C",str(REPO),"show",f"{PIN}:native-evaluation/voxel-opt/native/{name}"],text=True)
def replace_once(s,old,new):
    assert s.count(old)==1,old
    return s.replace(old,new,1)
g=read("game.rs")
g=g[:g.index("#[cfg(test)]")]
g=replace_once(g,"use crate::world::{World, WIDTH, HEIGHT, DEPTH, MAX_BLOCK};",'''use crate::world::{World, WIDTH, HEIGHT, DEPTH};
use crate::slots::TypedWorld;
pub trait SolidWorld {
    fn occupied(&self, x:i32, y:i32, z:i32)->bool;
}
impl SolidWorld for World {
    #[inline] fn occupied(&self,x:i32,y:i32,z:i32)->bool{self.get(x,y,z)!=0}
}
impl SolidWorld for TypedWorld {
    #[inline] fn occupied(&self,x:i32,y:i32,z:i32)->bool{self.solid(x,y,z)}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Edit { Remove([i32;3]), Place([i32;3]) }''')
start=g.index("pub struct Game {")
end=g.index("\nfn inside",start)
g=g[:start]+'''pub struct Controller {
    pub position:Vec3,
    pub yaw:f32,
    pub pitch:f32,
    vertical:f32,
}
'''+g[end:]
g=g.replace(": &World",": &impl SolidWorld").replace(":&World",":&impl SolidWorld")
g=replace_once(g,"inside(c) && w.get(c[0], c[1], c[2]) != 0","inside(c) && w.occupied(c[0], c[1], c[2])")
start=g.index("impl Game {")
end=g.index("    fn direction",start)
g=g[:start]+'''impl Controller {
    pub fn new(world:&impl SolidWorld)->Self {
        Self{position:spawn(world),yaw:0.0,pitch:-0.24,vertical:0.0}
    }
    pub fn reset(&mut self,world:&impl SolidWorld){*self=Self::new(world);}
    pub fn vertical(&self)->f32{self.vertical}

'''+g[end:]
g=replace_once(g,"fn move_axis(&mut self,i:usize,amount:f32)","fn move_axis(&mut self,world:&impl SolidWorld,i:usize,amount:f32)")
g=replace_once(g,"pub fn step(&mut self,dt:f32,strafe:f32,forward:f32,look_x:f32,look_y:f32,action:u32) {","pub fn plan_step(&mut self,world:&impl SolidWorld,dt:f32,strafe:f32,forward:f32,look_x:f32,look_y:f32,action:u32)->Option<Edit> {")
g=g.replace("&self.world","world").replace("self.move_axis(","self.move_axis(world,")
g=replace_once(g,"let _=self.world.set(hit.block[0],hit.block[1],hit.block[2],0);","return Some(Edit::Remove(hit.block));")
g=replace_once(g,"let _=self.world.set(c[0],c[1],c[2],self.material);","return Some(Edit::Place(c));")
g=replace_once(g,"    }\n\n    pub fn view_projection","        None\n    }\n\n    pub fn view_projection")
assert "self.world" not in g and "self.material" not in g and "Game" not in g
header=f"// Generated from immutable game.rs at {PIN} by generate.py.\n"
(HERE/"controller.rs").write_text(header+g)
w=read("world.rs")
begin=w.index("const PALETTE:")
end=w.index("\nfn crc32",begin) if "\nfn crc32" in w[begin:] else w.index("\n#[cfg(test)]",begin)
# source contains only palette + face table between here and tests
block=w[begin:end]
assert "const FACES:[Face;6]" in block
(HERE/"faces.rs").write_text(f"// SPDX-License-Identifier: Apache-2.0\n// Generated from immutable world.rs at {PIN} by generate.py.\n"+block)
