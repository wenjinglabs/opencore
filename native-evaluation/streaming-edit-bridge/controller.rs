// Mechanically extracted exact ray-only gate from frozen signed controller by generate.py.
// Mechanically adapted from immutable game.rs at 88aafcaf662e1ccb3415d703f2184704fa6e6bd0 by generate.py.
// SPDX-License-Identifier: Apache-2.0
// Native first-person controller. All positions are voxel units; dt and angles are seconds/radians.
use crate::world::{World, WIDTH, HEIGHT, DEPTH, MAX_BLOCK};
pub(crate) const RADIUS: f32 = 0.29;
pub(crate) const BODY: f32 = 1.78;
const EYE: f32 = 1.62;
const SPEED: f32 = 4.5;
const GRAVITY: f32 = 24.0;
const JUMP_SPEED: f32 = 7.6;
const REACH: f32 = 5.0;
pub(crate) const EPS: f32 = 0.0001;
pub(crate) type Vec3 = [f32; 3];
pub(crate) type Cell = [i32; 3];

/// Static storage interface: legacy u8 and explicitly approved typed u16
/// worlds compile the SAME controller, without per-cell virtual dispatch.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum CellKind { KnownAir, KnownSolid, Outside, Barrier }
pub trait PlayWorld {
    type Material:Copy;
    type Error;
    fn occupied(&self,x:i32,y:i32,z:i32)->bool;
    // Exact original finite defaults, monomorphized for legacy/finite typed.
    #[inline]fn collision_solid(&self,c:Cell)->bool{inside(c)&&self.occupied(c[0],c[1],c[2])}
    #[inline]fn ray_cell(&self,c:Cell)->CellKind{
        if !inside(c){CellKind::Outside}else if self.occupied(c[0],c[1],c[2]){CellKind::KnownSolid}else{CellKind::KnownAir}
    }
    #[inline]fn collision_wall(&self,p:Vec3)->bool{fixed_contact_wall(p)}
    fn remove_block(&mut self,x:i32,y:i32,z:i32)->Result<bool,Self::Error>;
    fn place_block(&mut self,x:i32,y:i32,z:i32,material:Self::Material)->Result<bool,Self::Error>;
}
impl PlayWorld for World {
    type Material=u8;
    type Error=std::convert::Infallible;
    #[inline] fn occupied(&self,x:i32,y:i32,z:i32)->bool{self.get(x,y,z)!=0}
    #[inline] fn remove_block(&mut self,x:i32,y:i32,z:i32)->Result<bool,Self::Error>{Ok(self.set(x,y,z,0))}
    #[inline] fn place_block(&mut self,x:i32,y:i32,z:i32,material:u8)->Result<bool,Self::Error>{Ok(self.set(x,y,z,material))}
}

pub struct Game<W:PlayWorld=World> {
    pub world: W,
    pub position: Vec3, // feet, center of player's horizontal collision box
    pub yaw: f32,
    pub pitch: f32,
    vertical: f32,
    // Process-only creative control, not part of any VXL save.
    material: W::Material,
}

fn inside(c: Cell) -> bool {
    c[0] >= 0 && c[0] < WIDTH && c[1] >= 0 && c[1] < HEIGHT && c[2] >= 0 && c[2] < DEPTH
}

fn solid(w: &impl PlayWorld, c: Cell) -> bool {
    w.collision_solid(c)
}

fn finite(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

// The exact original interval math is shared with pre-commit pose preflight.
#[inline]pub(crate) fn body_cells(p:Vec3)->(Cell,Cell){
    let min = [(p[0] - RADIUS + EPS).floor() as i32, (p[1] + EPS).floor() as i32,
               (p[2] - RADIUS + EPS).floor() as i32];
    let max = [(p[0] + RADIUS - EPS).floor() as i32, (p[1] + BODY - EPS).floor() as i32,
               (p[2] + RADIUS - EPS).floor() as i32];
    (min,max)
}
pub(crate) fn collides(w: &impl PlayWorld, p: Vec3) -> bool {
    if w.collision_wall(p){return true;}
    let (min,max)=body_cells(p);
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
fn fixed_contact_wall(p:Vec3)->bool{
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
fn contact_occupied(w:&impl PlayWorld,min:Cell,max:Cell)->bool{
    // Same original cell bounds/order and same solid() predicate.
    for x in min[0]..=max[0]{for y in min[1]..=max[1]{for z in min[2]..=max[2]{
        if solid(w,[x,y,z]){return true}
    }}}
    false
}
/// Keep the contact-only work out of the successful free-move fast path.
#[inline(never)]
fn contact_bisect(world:&impl PlayWorld,base:Vec3,mut target:Vec3,i:usize,amount:f32)->f32{
    let (mut lo,mut hi)=(0.0f32,1.0f32);
    let mut min=[0;3];let mut max=[0;3];
    for axis in 0..3{
        if axis!=i{let range=contact_interval(axis,base[axis]);min[axis]=range[0];max[axis]=range[1];}
    }
    // Initial target already collided. If this was an occupancy collision
    // (not a continuous wall bound), seed its exact integer key.
    let mut blocked=if world.collision_wall(target){None}else{Some(contact_interval(i,target[i]))};
    let mut free=None;
    for _ in 0..8 {
        let mid=(lo+hi)*0.5;
        target[i]=base[i]+amount*mid;
        let hit=if world.collision_wall(target){true}else{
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

fn standing(w: &impl PlayWorld, mut p: Vec3) -> bool {
    p[1] -= 0.04;
    collides(w, p)
}

fn spawn(w: &impl PlayWorld) -> Vec3 {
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
fn raycast(w: &impl PlayWorld, origin: Vec3, dir: Vec3, reach: f32) -> Option<RayHit> {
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
        match w.ray_cell(c){
            CellKind::KnownSolid=>return Some(RayHit{block:c,before}),
            CellKind::KnownAir=>before=Some(c),
            CellKind::Outside=>before=None, // original finite exterior only
            CellKind::Barrier=>return None, // unloaded or unsupported: no ray through/edit
        }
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

impl Game<World> {
    pub fn new(seed:u32)->Self {
        let world=World::new(seed);
        let position=spawn(&world);
        Self {world,position,yaw:0.0,pitch:-0.24,vertical:0.0,material:1}
    }

    /// Select one existing original opaque material. Invalid values are
    /// rejected before narrowing; no world write or cache revision change.
    /// Selection survives replace_world, but a new process/Game defaults to 1.
    pub fn select_material(&mut self,id:i32)->bool {
        if !(1..=i32::from(MAX_BLOCK)).contains(&id){return false;}
        self.material=id as u8; true
    }
    pub fn material(&self)->u8 {self.material}

    pub fn replace_world(&mut self,world:World) {
        self.position=spawn(&world);
        self.world=world;
        self.vertical=0.0;
        self.yaw=0.0;
        self.pitch=-0.24;
    }

    /// Preserve the legacy public action/return contract.
    #[inline]pub fn step(&mut self,dt:f32,strafe:f32,forward:f32,look_x:f32,look_y:f32,action:u32) {
        let _=self.step_shared(dt,strafe,forward,look_x,look_y,action);
    }
}
impl<W:PlayWorld> Game<W> {
    /// This constructor is used only after a typed world and its selected
    /// bound material have already been validated by the slot catalog.
    pub(crate) fn from_play_world(world:W,material:W::Material)->Self {
        let position=spawn(&world);
        Self{world,position,yaw:0.0,pitch:-0.24,vertical:0.0,material}
    }
    /// Explicit initial pose for a validated section window, no implicit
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
    pub(crate) fn selected(&self)->W::Material{self.material}
    /// Caller must validate against the immutable active world's policy.
    pub(crate) fn set_validated_selection(&mut self,material:W::Material){self.material=material;}
    fn direction(&self)->Vec3 {
        let (sy,cy)=self.yaw.sin_cos();
        let (sp,cp)=self.pitch.sin_cos();
        [sy*cp,sp,-cy*cp]
    }

    fn camera(&self)->Vec3 {
        [self.position[0],self.position[1]+EYE,self.position[2]]
    }

    // Resolve an axis independently (sliding), with substeps ensuring no voxel can be skipped.
    fn move_axis(&mut self,i:usize,amount:f32)->bool {
        if amount==0.0 {return false;}
        let base=self.position;
        let mut target=base; target[i]+=amount;
        if !collides(&self.world,target) {
            self.position=target;
            return false;
        }
        // Snap to contact without leaving visible per-step gaps or entering the voxel.
        self.position[i]=contact_bisect(&self.world,base,target,i,amount);
        true
    }

    // Forward and strafe are normalized controls, look delta positive right/down in radians.
    // Actions are pulses: remove=1, place=2 (one block), jump=4.
    pub fn step_shared(&mut self,dt:f32,strafe:f32,forward:f32,look_x:f32,look_y:f32,action:u32)->Result<bool,W::Error> {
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
        if action&4!=0 && standing(&self.world,self.position) {self.vertical=JUMP_SPEED;}
        // <= 1/120 second supports the terminal vertical speed: a substep moves at most 0.2 blocks.
        let n=(dt*120.0).ceil().max(1.0) as usize;
        let h=dt/n as f32;
        if h>0.0 {
            for _ in 0..n {
                self.move_axis(0,vx*h);
                self.move_axis(2,vz*h);
                // Ground contact normally needs a single nearby test, not eight rounds
                // of collision bisection on every idle frame. Still probe after walking.
                if self.vertical<=0.0 {
                    let mut probe=self.position;probe[1]-=0.001;
                    if collides(&self.world,probe) {self.vertical=0.0; continue;}
                }
                self.vertical=(self.vertical-GRAVITY*h).max(-22.0);
                if self.move_axis(1,self.vertical*h) {self.vertical=0.0;}
            }
        }
        self.apply_action(action)
    }

    // Exact original ray/action gate; movement/angle processing remains in
    // step_shared. Caller may invoke one deliberate action on current pose.
    #[inline]pub(crate) fn apply_action(&mut self,action:u32)->Result<bool,W::Error>{
        if action&3!=0 {
            if let Some(hit)=raycast(&self.world,self.camera(),self.direction(),REACH) {
                if action&1!=0 {
                    return self.world.remove_block(hit.block[0],hit.block[1],hit.block[2]);
                } else if let Some(c)=hit.before {
                    if !player_overlaps_cell(self.position,c) && !solid(&self.world,c) {
                        // Same deliberate placement gate; selected original opaque ID only.
                        return self.world.place_block(c[0],c[1],c[2],self.material);
                    }
                }
            }
        }
        Ok(false)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_world()->World {
        let mut w=World::new(7);
        for x in 0..WIDTH {for y in 0..HEIGHT {for z in 0..DEPTH {
            let _=w.set(x,y,z,if y==0 {1} else {0});
        }}}
        w
    }
    fn flat_game()->Game {
        let mut g=Game::new(7);g.replace_world(flat_world());g.pitch=0.0;g
    }
    #[test]
    fn finite_controls_matrix_and_fixed_seed() {
        let mut g=Game::new(8);
        let mut h=Game::new(8);
        assert_eq!(g.position,h.position);
        g.step(f32::NAN,f32::INFINITY,f32::NAN,f32::NEG_INFINITY,0.0,0);
        h.step(0.0,0.0,0.0,0.0,0.0,0);
        assert_eq!(g.position,h.position);
        assert_eq!(g.view_projection(f32::INFINITY),h.view_projection(1.0));
        assert!(g.view_projection(0.0).iter().all(|x|x.is_finite()));
        assert!(!collides(&g.world,g.position));
    }
    #[test]
    fn matrix_points_camera_forward_to_center() {
        let g=Game::new(3);
        let m=g.view_projection(1.777);
        let p=g.camera();let d=g.direction();
        let v=[p[0]+2.0*d[0],p[1]+2.0*d[1],p[2]+2.0*d[2],1.0];
        let mul=|r:usize|->f32 {(0..4).map(|i|m[i*4+r]*v[i]).sum()};
        assert!(mul(0).abs()<0.0001 && mul(1).abs()<0.0001);
        assert!(mul(3)>1.99 && mul(3)<2.01);
        assert!(mul(2)/mul(3)>-1.0 && mul(2)/mul(3)<1.0);
    }
    #[test]
    fn diagonal_speed_dt_clamp_and_wall_bounds() {
        let mut g=flat_game();
        let start=g.position;
        g.step(1000.0,1.0,1.0,0.0,0.0,0);
        let dx=g.position[0]-start[0];let dz=g.position[2]-start[2];
        assert!((dx*dx+dz*dz).sqrt()<=SPEED*0.1+0.0001);
        for _ in 0..80 {g.step(0.1,1.0,1.0,0.0,0.0,0);}
        assert!(g.position[0]<= WIDTH as f32-RADIUS && g.position[2]>=RADIUS);
        assert!(!collides(&g.world,g.position));
    }
    #[test]
    fn wall_and_fall_jump_collisions() {
        let mut g=flat_game();
        let (x,z)=(g.position[0].floor() as i32,g.position[2].floor() as i32);
        for y in 1..6 {let _=g.world.set(x,y,z-1,1);}
        for _ in 0..20 {g.step(0.1,0.0,1.0,0.0,0.0,0);}
        assert!(g.position[2] >= z as f32+RADIUS-0.001);
        assert!(!collides(&g.world,g.position));
        let feet=g.position[1];
        g.step(0.1,0.0,0.0,0.0,0.0,4);
        assert!(g.position[1]>feet+0.4);
        for _ in 0..30 {g.step(0.1,0.0,0.0,0.0,0.0,0);}
        assert!((g.position[1]-1.0).abs()<0.002);
        assert!(!collides(&g.world,g.position));
    }
    #[test]
    fn raycast_and_action_roundtrip() {
        let mut g=flat_game();
        let eye=g.camera();let x=eye[0].floor() as i32;let y=eye[1].floor() as i32;
        let z=eye[2].floor() as i32;
        let _=g.world.set(x,y,z-3,1);
        assert_eq!(raycast(&g.world,eye,[0.0,0.0,-1.0],REACH),
                   Some(RayHit{block:[x,y,z-3],before:Some([x,y,z-2])}));
        g.step(0.0,0.0,0.0,0.0,0.0,2);
        assert_eq!(g.world.get(x,y,z-2),1);
        g.step(0.0,0.0,0.0,0.0,0.0,1);
        assert_eq!(g.world.get(x,y,z-2),0);
        assert_eq!(raycast(&g.world,eye,[0.0,0.0,-1.0],0.1),None);
        assert_eq!(raycast(&g.world,[0.5,23.5,0.5],[-1.0,0.0,0.0],REACH),None);
        let _=g.world.set(x,y,z-1,1);
        g.step(0.0,0.0,0.0,0.0,0.0,2);
        assert_eq!(g.world.get(x,y,z),0);
    }
}
