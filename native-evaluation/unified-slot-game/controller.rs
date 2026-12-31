// Generated from immutable game.rs at 5500eef3f7d2c639d5ecf10d1899c0ead33d00a6 by generate.py.
// SPDX-License-Identifier: Apache-2.0
// Native first-person controller. All positions are voxel units; dt and angles are seconds/radians.
use crate::world::{World, WIDTH, HEIGHT, DEPTH};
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
pub enum Edit { Remove([i32;3]), Place([i32;3]) }
const RADIUS: f32 = 0.29;
const BODY: f32 = 1.78;
const EYE: f32 = 1.62;
const SPEED: f32 = 4.5;
const GRAVITY: f32 = 24.0;
const JUMP_SPEED: f32 = 7.6;
const REACH: f32 = 5.0;
const EPS: f32 = 0.0001;
type Vec3 = [f32; 3];
type Cell = [i32; 3];

pub struct Controller {
    pub position:Vec3,
    pub yaw:f32,
    pub pitch:f32,
    vertical:f32,
}

fn inside(c: Cell) -> bool {
    c[0] >= 0 && c[0] < WIDTH && c[1] >= 0 && c[1] < HEIGHT && c[2] >= 0 && c[2] < DEPTH
}

fn solid(w: &impl SolidWorld, c: Cell) -> bool {
    inside(c) && w.occupied(c[0], c[1], c[2])
}

fn finite(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn collides(w: &impl SolidWorld, p: Vec3) -> bool {
    // Walls and bottom keep the player within the finite sandbox. The sky is traversable.
    if p[0] < RADIUS || p[0] > WIDTH as f32 - RADIUS
        || p[2] < RADIUS || p[2] > DEPTH as f32 - RADIUS
        || p[1] < 0.0 || p[1] > HEIGHT as f32 + 4.0
    { return true; }
    let min = [(p[0] - RADIUS + EPS).floor() as i32, (p[1] + EPS).floor() as i32,
               (p[2] - RADIUS + EPS).floor() as i32];
    let max = [(p[0] + RADIUS - EPS).floor() as i32, (p[1] + BODY - EPS).floor() as i32,
               (p[2] + RADIUS - EPS).floor() as i32];
    for x in min[0]..=max[0] {
        for y in min[1]..=max[1] {
            for z in min[2]..=max[2] {
                if solid(w, [x,y,z]) {return true;}
            }
        }
    }
    false
}

// Collision contact probes move only one axis. The other two integer
// voxel intervals are invariant during the eight original bisection steps.
// A cached result is valid only for the SAME moving-axis integer interval;
// continuous world-wall/bottom/sky bounds are checked separately EVERY probe.
#[inline]
fn contact_wall(p:Vec3)->bool{
    p[0] < RADIUS || p[0] > WIDTH as f32 - RADIUS
        || p[2] < RADIUS || p[2] > DEPTH as f32 - RADIUS
        || p[1] < 0.0 || p[1] > HEIGHT as f32 + 4.0
}
#[inline]
fn contact_interval(axis:usize,p:f32)->[i32;2]{
    if axis==1{[(p+EPS).floor() as i32,(p+BODY-EPS).floor() as i32]}
    else{[(p-RADIUS+EPS).floor() as i32,(p+RADIUS-EPS).floor() as i32]}
}
#[inline]
fn contact_occupied(w:&impl SolidWorld,min:Cell,max:Cell)->bool{
    // Same original cell bounds/order and same solid() predicate.
    for x in min[0]..=max[0]{for y in min[1]..=max[1]{for z in min[2]..=max[2]{
        if solid(w,[x,y,z]){return true}
    }}}
    false
}
/// Keep the contact-only work out of the successful free-move fast path.
#[inline(never)]
fn contact_bisect(world:&impl SolidWorld,base:Vec3,mut target:Vec3,i:usize,amount:f32)->f32{
    let (mut lo,mut hi)=(0.0f32,1.0f32);
    let mut min=[0;3];let mut max=[0;3];
    for axis in 0..3{
        if axis!=i{let range=contact_interval(axis,base[axis]);min[axis]=range[0];max[axis]=range[1];}
    }
    // Initial target already collided. If this was an occupancy collision
    // (not a continuous wall bound), seed its exact integer key.
    let mut blocked=if contact_wall(target){None}else{Some(contact_interval(i,target[i]))};
    let mut free=None;
    for _ in 0..8 {
        let mid=(lo+hi)*0.5;
        target[i]=base[i]+amount*mid;
        let hit=if contact_wall(target){true}else{
            let key=contact_interval(i,target[i]);
            if blocked==Some(key){true}
            else if free==Some(key){false}
            else{
                min[i]=key[0];max[i]=key[1];
                let hit=contact_occupied(world,min,max);
                if hit{blocked=Some(key);}else{free=Some(key);}
                hit
            }
        };
        if hit {hi=mid;} else {lo=mid;}
    }
    base[i]+amount*lo
}

fn standing(w: &impl SolidWorld, mut p: Vec3) -> bool {
    p[1] -= 0.04;
    collides(w, p)
}

fn spawn(w: &impl SolidWorld) -> Vec3 {
    let (x,z)=(WIDTH / 2, DEPTH / 2);
    for y in (0..HEIGHT).rev() {
        if solid(w, [x,y,z]) { return [x as f32 + 0.5, y as f32 + 1.01, z as f32 + 0.5]; }
    }
    // Empty columns are legal. The finite-world floor is still collision-solid.
    [x as f32 + 0.5, 0.01, z as f32 + 0.5]
}

fn dot(a: Vec3, b: Vec3) -> f32 { a[0]*b[0]+a[1]*b[1]+a[2]*b[2] }
fn cross(a:Vec3,b:Vec3)->Vec3 {[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RayHit { block: Cell, before: Option<Cell> }

// Voxel DDA with stable axis order on exact ties. Entry into a solid inside the reach is a hit;
// the immediately previous cell is used for placement. No allocations or unbounded iteration.
fn raycast(w: &impl SolidWorld, origin: Vec3, dir: Vec3, reach: f32) -> Option<RayHit> {
    let mut c = [origin[0].floor() as i32,origin[1].floor() as i32,origin[2].floor() as i32];
    let mut step = [0i32; 3];
    let (mut edge,mut delta) = ([f32::INFINITY; 3],[f32::INFINITY;3]);
    for i in 0..3 {
        if dir[i] > 0.0 {
            step[i]=1;
            edge[i]=(c[i] as f32 + 1.0 - origin[i])/dir[i];
            delta[i]=1.0/dir[i];
        } else if dir[i] < 0.0 {
            step[i]=-1;
            edge[i]=(c[i] as f32 - origin[i])/dir[i];
            delta[i]=-1.0/dir[i];
        }
    }
    let mut before=None;
    for _ in 0..32 { // unit-length direction traverses <= 3*ceil(reach)+3 cells here
        if solid(w,c) {return Some(RayHit {block:c,before});}
        before=if inside(c) {Some(c)} else {None};
        let i=if edge[0]<=edge[1] && edge[0]<=edge[2] {0} else if edge[1]<=edge[2] {1} else {2};
        if !edge[i].is_finite() || edge[i] > reach {break;}
        c[i]+=step[i];
        edge[i]+=delta[i];
    }
    None
}

fn player_overlaps_cell(p: Vec3,c: Cell)->bool {
    p[0]+RADIUS > c[0] as f32 + EPS && p[0]-RADIUS < (c[0]+1) as f32-EPS
        && p[1]+BODY > c[1] as f32+EPS && p[1] < (c[1]+1) as f32-EPS
        && p[2]+RADIUS > c[2] as f32+EPS && p[2]-RADIUS < (c[2]+1) as f32-EPS
}

impl Controller {
    pub fn new(world:&impl SolidWorld)->Self {
        Self{position:spawn(world),yaw:0.0,pitch:-0.24,vertical:0.0}
    }
    pub fn reset(&mut self,world:&impl SolidWorld){*self=Self::new(world);}
    pub fn vertical(&self)->f32{self.vertical}

    fn direction(&self)->Vec3 {
        let (sy,cy)=self.yaw.sin_cos();
        let (sp,cp)=self.pitch.sin_cos();
        [sy*cp,sp,-cy*cp]
    }

    fn camera(&self)->Vec3 {
        [self.position[0],self.position[1]+EYE,self.position[2]]
    }

    // Resolve an axis independently (sliding), with substeps ensuring no voxel can be skipped.
    fn move_axis(&mut self,world:&impl SolidWorld,i:usize,amount:f32)->bool {
        if amount==0.0 {return false;}
        let base=self.position;
        let mut target=base; target[i]+=amount;
        if !collides(world,target) {
            self.position=target;
            return false;
        }
        // Snap to contact without leaving visible per-step gaps or entering the voxel.
        self.position[i]=contact_bisect(world,base,target,i,amount);
        true
    }

    // Forward and strafe are normalized controls, look delta positive right/down in radians.
    // Actions are pulses: remove=1, place=2 (one block), jump=4.
    pub fn plan_step(&mut self,world:&impl SolidWorld,dt:f32,strafe:f32,forward:f32,look_x:f32,look_y:f32,action:u32)->Option<Edit> {
        self.yaw=(self.yaw+finite(look_x).clamp(-3.142,3.142)).rem_euclid(std::f32::consts::TAU);
        self.pitch=(self.pitch-finite(look_y).clamp(-3.142,3.142)).clamp(-1.54,1.54);
        let dt=finite(dt).clamp(0.0,0.1);
        let mut s=finite(strafe).clamp(-1.0,1.0);
        let mut f=finite(forward).clamp(-1.0,1.0);
        let mag=(s*s+f*f).sqrt();
        if mag>1.0 {s/=mag; f/=mag;}
        let (sy,cy)=self.yaw.sin_cos();
        let vx=(cy*s+sy*f)*SPEED;
        let vz=(sy*s-cy*f)*SPEED;
        if action&4!=0 && standing(world,self.position) {self.vertical=JUMP_SPEED;}
        // <= 1/120 second supports the terminal vertical speed: a substep moves at most 0.2 blocks.
        let n=(dt*120.0).ceil().max(1.0) as usize;
        let h=dt/n as f32;
        if h>0.0 {
            for _ in 0..n {
                self.move_axis(world,0,vx*h);
                self.move_axis(world,2,vz*h);
                // Ground contact normally needs a single nearby test, not eight rounds
                // of collision bisection on every idle frame. Still probe after walking.
                if self.vertical<=0.0 {
                    let mut probe=self.position;probe[1]-=0.001;
                    if collides(world,probe) {self.vertical=0.0; continue;}
                }
                self.vertical=(self.vertical-GRAVITY*h).max(-22.0);
                if self.move_axis(world,1,self.vertical*h) {self.vertical=0.0;}
            }
        }
        if action&3!=0 {
            if let Some(hit)=raycast(world,self.camera(),self.direction(),REACH) {
                if action&1!=0 {
                    return Some(Edit::Remove(hit.block));
                } else if let Some(c)=hit.before {
                    if !player_overlaps_cell(self.position,c) && !solid(world,c) {
                        // Same deliberate placement gate; selected original opaque ID only.
                        return Some(Edit::Place(c));
                    }
                }
            }
        }
        None
    }

    pub fn view_projection(&self,aspect:f32)->[f32;16] {
        let aspect=if aspect.is_finite() && aspect>0.0 {aspect.clamp(0.1,10.0)} else {1.0};
        let eye=self.camera();
        let fwd=self.direction();
        let (s,c)=self.yaw.sin_cos();
        let right=[c,0.0,s];
        let up=cross(right,fwd);
        let view=[
            right[0],up[0],-fwd[0],0.0, right[1],up[1],-fwd[1],0.0,
            right[2],up[2],-fwd[2],0.0, -dot(right,eye),-dot(up,eye),dot(fwd,eye),1.0
        ];
        let n=0.08f32; let far=96.0f32;
        let t=1.0/(35.0f32.to_radians()).tan();
        let proj=[t/aspect,0.0,0.0,0.0, 0.0,t,0.0,0.0, 0.0,0.0,(far+n)/(n-far),-1.0,
                  0.0,0.0,2.0*far*n/(n-far),0.0];
        let mut m=[0.0;16];
        for col in 0..4 {for row in 0..4 {
            m[col*4+row]=(0..4).map(|k|proj[k*4+row]*view[col*4+k]).sum();
        }}
        m
    }
}

