// SPDX-License-Identifier: Apache-2.0
//! Read-only local first-person controller over the committed actual 3D owner.
//! No global f32, no game/owner mutation, no automatic window transactions.
use crate::{controller::{self,Cell,Vec3,CellKind,Game,PlayWorld},owner::{Frame,PayloadOwner,Registry}};
pub const ORIGINAL:[&str;8]=[
    "opencore:air","opencore:green_surface","opencore:brown_fill","opencore:gray_rock",
    "opencore:pale_grit","opencore:brown_column","opencore:green_canopy","native_demo:amber_tile\tfinish=matte",
];
#[derive(Clone,Copy,Debug,PartialEq,Eq)] pub enum Fault{Policy,Pose,ReadOnly}
#[derive(Clone,Copy,Debug,PartialEq,Eq)] pub struct LocalFrame{anchor:[i32;3],extent:[i32;3]}
impl LocalFrame{
    pub fn from_frame(f:Frame)->Self{
        let mut keys=f.keys();
        let k=keys.next().expect("validated nonempty frame");
        let (mut lo,mut hi)=([k.x,k.y,k.z],[k.x,k.y,k.z]);
        for k in keys {for (i,v) in [k.x,k.y,k.z].into_iter().enumerate(){lo[i]=lo[i].min(v);hi[i]=hi[i].max(v);}}
        Self{anchor:lo.map(|v|v.checked_mul(16).expect("bounded section origin")),
             extent:std::array::from_fn(|i|(hi[i]-lo[i]+1)*16)}
    }
    pub fn anchor(self)->[i32;3]{self.anchor}
    pub fn extent(self)->[i32;3]{self.extent}
    #[inline]pub fn global_cell(self,c:Cell)->Option<Cell>{
        if (0..3).any(|i|c[i]<0||c[i]>=self.extent[i]) {return None;}
        Some(std::array::from_fn(|i|self.anchor[i]+c[i]))
    }
    #[inline]pub fn wall(self,p:Vec3)->bool{
        !p.iter().all(|v|v.is_finite())||p[0]<controller::RADIUS||p[2]<controller::RADIUS||
        p[0]>self.extent[0] as f32-controller::RADIUS||p[2]>self.extent[2] as f32-controller::RADIUS||
        p[1]<0.||p[1]>self.extent[1] as f32-controller::BODY
    }
    pub fn global_position(self,p:Vec3)->Option<[f64;3]>{
        if self.wall(p){return None;}Some(std::array::from_fn(|i|f64::from(self.anchor[i])+f64::from(p[i])))
    }
}
struct Policy{air:u16,solid:[u16;7]}
impl Policy{
    fn new(r:&Registry)->Result<Self,Fault>{
        let mut ids=[0;8];
        for(i,line)in ORIGINAL.iter().enumerate(){
            let code=r.parse_line(line).map_err(|_|Fault::Policy)?;
            if r.canonical(code)!=Some(*line)||ids[..i].contains(&code.raw()){return Err(Fault::Policy);}
            ids[i]=code.raw();
        }
        Ok(Self{air:ids[0],solid:ids[1..].try_into().unwrap()})
    }
    #[inline]fn classify(&self,v:u16)->CellKind{
        if v==self.air {CellKind::KnownAir}else if self.solid.contains(&v){CellKind::KnownSolid}else{CellKind::Barrier}
    }
}
pub struct ReadWorld<'o,'r>{owner:&'o PayloadOwner<'r>,frame:LocalFrame,policy:Policy}
impl<'o,'r> ReadWorld<'o,'r>{
    pub fn new(owner:&'o PayloadOwner<'r>)->Result<Self,Fault>{
        Ok(Self{owner,frame:LocalFrame::from_frame(owner.frame()),policy:Policy::new(owner.registry())?})
    }
    pub fn frame(&self)->LocalFrame{self.frame}
    #[inline]pub fn cell(&self,c:Cell)->CellKind{
        if let Some([x,y,z])=self.frame.global_cell(c){
            if let Some(code)=self.owner.block_cell(x,y,z){return self.policy.classify(code);}
        }
        CellKind::Barrier
    }
}
impl PlayWorld for ReadWorld<'_,'_>{
    type Material=();type Error=Fault;
    fn occupied(&self,x:i32,y:i32,z:i32)->bool{self.cell([x,y,z])!=CellKind::KnownAir}
    fn collision_solid(&self,c:Cell)->bool{self.cell(c)!=CellKind::KnownAir}
    fn ray_cell(&self,c:Cell)->CellKind{self.cell(c)}
    fn collision_wall(&self,p:Vec3)->bool{self.frame.wall(p)}
    fn remove_block(&mut self,_:i32,_:i32,_:i32)->Result<bool,Fault>{Err(Fault::ReadOnly)}
    fn place_block(&mut self,_:i32,_:i32,_:i32,_:())->Result<bool,Fault>{Err(Fault::ReadOnly)}
}
pub struct Walker<'o,'r>{game:Game<ReadWorld<'o,'r>>}
impl<'o,'r> Walker<'o,'r>{
    pub fn new(owner:&'o PayloadOwner<'r>,local:Vec3)->Result<Self,Fault>{
        let world=ReadWorld::new(owner)?;
        let game=Game::from_validated_pose(world,(),local).ok_or(Fault::Pose)?;
        Ok(Self{game})
    }
    pub fn step(&mut self,dt:f32,s:f32,f:f32,lx:f32,ly:f32,jump:bool){
        // Deliberately no remove/place action bits. Native original movement only.
        self.game.step_shared(dt,s,f,lx,ly,if jump{4}else{0}).expect("no edit action");
    }
    pub fn pose(&self)->[f32;6]{let [x,y,z]=self.game.position;[x,y,z,self.game.yaw,self.game.pitch,self.game.vertical_velocity()]}
    pub fn global(&self)->[f64;3]{self.game.world.frame.global_position(self.game.position).expect("validated local controller")}
    pub fn view_projection(&self,aspect:f32)->[f32;16]{self.game.view_projection(aspect)}
    pub fn cell(&self,c:Cell)->CellKind{self.game.world.cell(c)}
}
