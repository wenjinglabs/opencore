#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Generalize the exact current single Game controller mechanically."""
from pathlib import Path
import subprocess
here=Path(__file__).resolve().parent
repo=Path(subprocess.check_output(["git","-C",str(here),"rev-parse","--show-toplevel"],text=True).strip())
pin="88aafcaf662e1ccb3415d703f2184704fa6e6bd0"
s=subprocess.check_output(["git","-C",str(repo),"show",f"{pin}:native-evaluation/voxel-opt/native/game.rs"],text=True)
def once(old,new):
    global s
    assert s.count(old)==1,old
    s=s.replace(old,new,1)
for c in ["RADIUS","BODY","EPS"]:
    once(f"const {c}:",f"pub(crate) const {c}:")
once("type Vec3 = [f32; 3];\ntype Cell = [i32; 3];","pub(crate) type Vec3 = [f32; 3];\npub(crate) type Cell = [i32; 3];")
once("pub trait PlayWorld {","""#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum CellKind { KnownAir, KnownSolid, Outside, Barrier }
pub trait PlayWorld {""")
once("    fn occupied(&self,x:i32,y:i32,z:i32)->bool;","""    fn occupied(&self,x:i32,y:i32,z:i32)->bool;
    // Exact original finite defaults, monomorphized for legacy/finite typed.
    #[inline]fn collision_solid(&self,c:Cell)->bool{inside(c)&&self.occupied(c[0],c[1],c[2])}
    #[inline]fn ray_cell(&self,c:Cell)->CellKind{
        if !inside(c){CellKind::Outside}else if self.occupied(c[0],c[1],c[2]){CellKind::KnownSolid}else{CellKind::KnownAir}
    }
    #[inline]fn collision_wall(&self,p:Vec3)->bool{fixed_contact_wall(p)}""")
once("    inside(c) && w.occupied(c[0], c[1], c[2])","    w.collision_solid(c)")
old="""    // Walls and bottom keep the player within the finite sandbox. The sky is traversable.
    if p[0] < RADIUS || p[0] > WIDTH as f32 - RADIUS
        || p[2] < RADIUS || p[2] > DEPTH as f32 - RADIUS
        || p[1] < 0.0 || p[1] > HEIGHT as f32 + 4.0
    { return true; }
    let min = [(p[0] - RADIUS + EPS).floor() as i32, (p[1] + EPS).floor() as i32,
               (p[2] - RADIUS + EPS).floor() as i32];
    let max = [(p[0] + RADIUS - EPS).floor() as i32, (p[1] + BODY - EPS).floor() as i32,
               (p[2] + RADIUS - EPS).floor() as i32];"""
once(old,"""    if w.collision_wall(p){return true;}
    let (min,max)=body_cells(p);""")
once("fn collides(w: &impl PlayWorld, p: Vec3) -> bool {","""// The exact original interval math is shared with pre-commit pose preflight.
#[inline]pub(crate) fn body_cells(p:Vec3)->(Cell,Cell){
    let min = [(p[0] - RADIUS + EPS).floor() as i32, (p[1] + EPS).floor() as i32,
               (p[2] - RADIUS + EPS).floor() as i32];
    let max = [(p[0] + RADIUS - EPS).floor() as i32, (p[1] + BODY - EPS).floor() as i32,
               (p[2] + RADIUS - EPS).floor() as i32];
    (min,max)
}
pub(crate) fn collides(w: &impl PlayWorld, p: Vec3) -> bool {""")
once("fn contact_wall(p:Vec3)->bool{","fn fixed_contact_wall(p:Vec3)->bool{")
once("let mut blocked=if contact_wall(target)","let mut blocked=if world.collision_wall(target)")
once("let hit=if contact_wall(target)","let hit=if world.collision_wall(target)")
once("""        if solid(w,c) {return Some(RayHit {block:c,before});}
        before=if inside(c) {Some(c)} else {None};""","""        match w.ray_cell(c){
            CellKind::KnownSolid=>return Some(RayHit{block:c,before}),
            CellKind::KnownAir=>before=Some(c),
            CellKind::Outside=>before=None, // original finite exterior only
            CellKind::Barrier=>return None, // unloaded or unsupported: no ray through/edit
        }""")
once("    pub(crate) fn selected(&self)->W::Material{self.material}","""    /// Explicit initial pose for a validated section window, no implicit
    /// spawn in unloaded/unsupported data.
    pub(crate) fn from_validated_pose(world:W,material:W::Material,p:Vec3)->Option<Self>{
        if !p.iter().all(|v|v.is_finite())||collides(&world,p){return None;}
        Some(Self{world,position:p,yaw:0.0,pitch:-0.24,vertical:0.0,material})
    }
    /// Called after a successful owner commit and preflight; no new fallible
    /// operation or unchecked relocation. Exact overlap shift keeps velocity;
    /// explicit teleport resets vertical velocity but not camera angles.
    pub(crate) fn commit_validated_pose(&mut self,p:Vec3,teleport:bool){
        self.position=p;if teleport{self.vertical=0.0;}
    }
    pub(crate) fn vertical_velocity(&self)->f32{self.vertical}
    pub(crate) fn selected(&self)->W::Material{self.material}""")
(here/"controller.rs").write_text(f"// Mechanically adapted from immutable game.rs at {pin} by generate.py.\n"+s)
