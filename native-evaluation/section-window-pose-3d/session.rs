// SPDX-License-Identifier: Apache-2.0
//! Validated original 3D pose/window transition over exact budgeted owner.
//! No public mutable owner, pose, or staged cells. One controller; player
//! input intentionally frozen while any explicit pending transition exists.
use super::*;
use crate::owner::{BodyError,BudgetError,BudgetStats,BudgetedOwner,EncodedJob,Entry,Key,OwnedView,OwnerMemory,Ticket};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum TransitionError{Policy,Pose,Precision,Pending,Stale,Blocked,Incomplete,Invariant,Budget(BudgetError)}
impl From<BudgetError> for TransitionError{fn from(e:BudgetError)->Self{Self::Budget(e)}}
impl From<BodyError> for TransitionError{fn from(e:BodyError)->Self{match e{
    BodyError::Budget(v)=>Self::Budget(v),BodyError::Policy=>Self::Policy,BodyError::Outside=>Self::Pose,
    BodyError::Blocked=>Self::Blocked,BodyError::Incomplete=>Self::Incomplete,BodyError::Target|BodyError::Invariant=>Self::Invariant,
}}}
type TR<T>=Result<T,TransitionError>;
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum MoveMode{KeepPose,Teleport(Vec3)}
#[derive(Clone,Copy)]
struct MovePlan{ticket:Ticket,target:Frame,frame:LocalFrame,pose:Vec3,teleport:bool}
/// Exact local numeric displacement, never global f32. Forward and reverse
/// tests are necessary: even f64 addition can lose a subnormal fraction
/// next to a large integer anchor delta. Zero-delta axes preserve f32 bits.
fn rebase(old:LocalFrame,p:Vec3,target:LocalFrame)->TR<Vec3>{
    if !p.iter().all(|v|v.is_finite()){return Err(TransitionError::Pose)}
    let a=old.anchor();let b=target.anchor();let mut out=p;
    for i in 0..3{
        let delta=i64::from(a[i])-i64::from(b[i]);
        if delta==0{continue}
        let d=delta as f64;let exact=f64::from(p[i])+d;let next=exact as f32;
        if !next.is_finite()||f64::from(next)!=exact||f64::from(next)-d!=f64::from(p[i]){
            return Err(TransitionError::Precision)
        }
        out[i]=next;
    }
    Ok(out)
}
struct OwnedWorld<'r>{owner:BudgetedOwner<'r>,frame:LocalFrame,policy:Policy}
impl OwnedWorld<'_>{
    #[inline]fn cell(&self,c:Cell)->CellKind{
        let Some([x,y,z])=self.frame.global_cell(c)else{return CellKind::Barrier};
        match self.owner.committed_block_for_pose(x,y,z){Some(v)=>self.policy.classify(v),None=>CellKind::Barrier}
    }
}
impl PlayWorld for OwnedWorld<'_>{
    type Material=();type Error=Fault;
    #[inline]fn occupied(&self,x:i32,y:i32,z:i32)->bool{self.cell([x,y,z])!=CellKind::KnownAir}
    #[inline]fn collision_solid(&self,c:Cell)->bool{self.cell(c)!=CellKind::KnownAir}
    #[inline]fn ray_cell(&self,c:Cell)->CellKind{self.cell(c)}
    #[inline]fn collision_wall(&self,p:Vec3)->bool{self.frame.wall(p)}
    fn remove_block(&mut self,_:i32,_:i32,_:i32)->Result<bool,Fault>{Err(Fault::ReadOnly)}
    fn place_block(&mut self,_:i32,_:i32,_:i32,_:())->Result<bool,Fault>{Err(Fault::ReadOnly)}
}
/// Exact shared controller owns its world. Failed/stale/canceled transition
/// never changes committed anchor/body pose/angles/velocity. Public callers
/// may read only committed cells and request exact bounded worker jobs.
pub struct WindowSession<'r>{game:Game<OwnedWorld<'r>>,pending:Option<MovePlan>}
impl<'r> WindowSession<'r>{
    pub fn new(owner:BudgetedOwner<'r>,local:Vec3)->TR<Self>{
        // Existing pending owner cannot be attached without matching plan
        // and precise target pose; refuse rather than adopt unknown state.
        if owner.pending_ticket().is_some(){return Err(TransitionError::Pending)}
        let frame=LocalFrame::from_frame(owner.frame());
        let policy=Policy::new(owner.registry_for_pose()).map_err(|_|TransitionError::Policy)?;
        let game=Game::from_validated_pose(OwnedWorld{owner,frame,policy},(),local).ok_or(TransitionError::Pose)?;
        Ok(Self{game,pending:None})
    }
    pub fn frame(&self)->Frame{self.game.world.owner.frame()}
    pub fn local_frame(&self)->LocalFrame{self.game.world.frame}
    pub fn pose(&self)->[f32;6]{let[x,y,z]=self.game.position;[x,y,z,self.game.yaw,self.game.pitch,self.game.vertical_velocity()]}
    pub fn global_position(&self)->[f64;3]{self.local_frame().global_position(self.game.position).expect("validated pose")}
    pub fn view_projection(&self,aspect:f32)->[f32;16]{self.game.view_projection(aspect)}
    pub fn clear_body(&self)->bool{!controller::collides(&self.game.world,self.game.position)}
    pub fn cell(&self,c:Cell)->CellKind{self.game.world.cell(c)}
    pub fn entry(&self,k:Key)->Option<Entry>{self.game.world.owner.entry(k)}
    pub fn view(&self,k:Key)->Option<OwnedView<'_>>{self.game.world.owner.view(k)}
    pub fn budget(&self)->BudgetStats{self.game.world.owner.budget()}
    pub fn owner_memory(&self)->OwnerMemory{self.game.world.owner.owner_memory()}
    pub fn epoch(&self)->u64{self.game.world.owner.epoch()}
    pub fn pending_ticket(&self)->Option<Ticket>{self.pending.map(|x|x.ticket)}
    pub fn step(&mut self,dt:f32,s:f32,f:f32,lx:f32,ly:f32,jump:bool)->TR<()>{
        if self.pending.is_some(){return Err(TransitionError::Pending)}
        self.game.step_shared(dt,s,f,lx,ly,if jump{4}else{0}).map_err(|_|TransitionError::Invariant)?;
        Ok(())
    }
    /// Explicit current-window teleport without owner mutation, only if
    /// no pending transaction, checked against committed actual cells.
    pub fn teleport_current(&mut self,local:Vec3)->TR<()>{
        if self.pending.is_some(){return Err(TransitionError::Pending)}
        if self.local_frame().wall(local){return Err(TransitionError::Pose)}
        if controller::collides(&self.game.world,local){return Err(TransitionError::Blocked)}
        self.game.commit_validated_pose(local,true);Ok(())
    }
    /// Compute candidate only; body occupancy of target requires exact
    /// staged data at commit. Successful begin may supersede prior plan
    /// via actual budget gate; failed begin leaves old plan/pose untouched.
    pub fn begin(&mut self,target:Frame,mode:MoveMode)->TR<Ticket>{
        let local=LocalFrame::from_frame(target);
        let (pose,teleport)=match mode{
            MoveMode::KeepPose=>(rebase(self.local_frame(),self.game.position,local)?,false),
            MoveMode::Teleport(p)=>(p,true),
        };
        if local.wall(pose){return Err(TransitionError::Pose)}
        // Exact integer min/max body cells and target bounds checked now
        // and again at commit; no staged cell visibility.
        let (lo,hi)=controller::body_cells(pose);
        if local.global_cell(lo).is_none()||local.global_cell(hi).is_none(){return Err(TransitionError::Pose)}
        let t=self.game.world.owner.begin(target)?;
        self.pending=Some(MovePlan{ticket:t,target,frame:local,pose,teleport});Ok(t)
    }
    fn plan(&self,t:Ticket)->TR<MovePlan>{self.pending.filter(|p|p.ticket==t).ok_or(TransitionError::Stale)}
    pub fn incoming(&self,t:Ticket)->TR<&[Key]>{
        self.plan(t)?;Ok(self.game.world.owner.incoming(t)?)
    }
    pub fn reserve_job(&self,t:Ticket,k:Key)->TR<EncodedJob>{
        self.plan(t)?;Ok(self.game.world.owner.reserve_job(t,k)?)
    }
    pub fn stage(&mut self,job:&EncodedJob)->TR<()>{
        self.plan(job.ticket())?;self.game.world.owner.stage(job)?;Ok(())
    }
    pub fn cancel(&mut self,t:Ticket)->TR<()>{
        self.plan(t)?;self.game.world.owner.cancel(t)?;self.pending=None;Ok(())
    }
    pub fn commit(&mut self,t:Ticket)->TR<()>{
        let p=self.plan(t)?;
        // Since ordinary movement and current teleport are frozen pending,
        // the exact earlier overlap pose remains valid; recompute proof to
        // guard even internal candidate inconsistency.
        if !p.teleport&&rebase(self.local_frame(),self.game.position,p.frame)?.map(f32::to_bits)!=p.pose.map(f32::to_bits){
            return Err(TransitionError::Invariant)
        }
        if p.frame.wall(p.pose){return Err(TransitionError::Pose)}
        let air=self.game.world.owner.bound_line(ORIGINAL[0])?;
        if air.raw!=self.game.world.policy.air{return Err(TransitionError::Policy)}
        self.game.world.owner.commit_clear_pose(t,p.target,p.pose,air)?;
        // No further fallible work: exact actual owner just published body-
        // safe target; update anchor and shared controller pose infallibly.
        self.game.world.frame=p.frame;
        self.game.commit_validated_pose(p.pose,p.teleport);
        self.pending=None;Ok(())
    }
}
#[cfg(test)]mod rebase_tests{
    use super::*;
    #[test]fn subnormal_both_directions_and_zero_delta_bits(){
        let s=crate::owner::Shape::new(1,2).unwrap();
        let a=LocalFrame::from_frame(Frame::new(s,0,0,0).unwrap());
        let b=LocalFrame::from_frame(Frame::new(s,0,0,-1).unwrap());
        assert_eq!(rebase(a,[3.5,f32::from_bits(1),8.5],b),Err(TransitionError::Precision));
        let p=[3.5,f32::from_bits(1),-0.0];
        assert_eq!(rebase(a,p,a).unwrap().map(f32::to_bits),p.map(f32::to_bits));
        let q=rebase(a,[3.5,16.125,8.5],b).unwrap();
        assert_eq!(q,[3.5,32.125,8.5]);assert_eq!(rebase(b,q,a).unwrap(),[3.5,16.125,8.5]);
        assert_eq!(rebase(a,[3.5,f32::NAN,8.5],a),Err(TransitionError::Pose));
    }
    #[test]fn independent_integer_fraction_oracle_all_axes_near_float_boundaries(){
        let shape=crate::owner::Shape::new(3,8).unwrap();
        let old=LocalFrame::from_frame(Frame::new(shape,0,0,0).unwrap());
        let mut vals=vec![0.0,f32::from_bits(1),f32::MIN_POSITIVE,0.29,0.5,0.99999994,1.0,16.0,32.0,64.0,112.0,127.5];
        for x in [0.29f32,1.,16.,32.,64.,112.,128.]{
            vals.extend([f32::from_bits(x.to_bits()-1),x,f32::from_bits(x.to_bits()+1)]);
        }
        let mut seed=0x32109u32;
        for _ in 0..4096{
            seed^=seed<<13;seed^=seed>>17;seed^=seed<<5;
            vals.push((seed as f32)/((u32::MAX as f32)/128.));
        }
        // Independent split integer/fraction comparison: local magnitudes
        // small; subtract each floor independently, never add tiny source
        // fraction to large integer in f64 before deciding correctness.
        for axis in 0..3{for shift in [-4,-2,-1,0,1,2,4]{
            let (x,y,z)=match axis{0=>(shift,0,0),1=>(0,shift,0),_=>(0,0,shift)};
            let target=LocalFrame::from_frame(Frame::new(shape,x,z,y).unwrap());
            let delta=-(shift as i64)*16;
            for &v in &vals{
                let mut p=[8.5,8.5,8.5];p[axis]=v;
                let q=v+(delta as f32);
                let exact=(q.floor()as i64)==(v.floor()as i64+delta)&&
                    (f64::from(q)-f64::from(q.floor()))==(f64::from(v)-f64::from(v.floor()));
                match rebase(old,p,target){
                    Ok(actual)=>{assert!(exact,"axis {axis} shift {shift}");assert_eq!(actual[axis].to_bits(),q.to_bits());}
                    Err(TransitionError::Precision)=>assert!(!exact,"axis {axis} shift {shift}"),
                    Err(other)=>panic!("unexpected {other:?}"),
                }
            }
        }}
    }

}
