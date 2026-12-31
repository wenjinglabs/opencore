// SPDX-License-Identifier: Apache-2.0
//! Original deterministic generated multi-Y CPU scene, read-only gameplay.
//! No files, Minecraft/Java mods, external block mappings or mutation APIs.
use crate::{owner::{Registry,Frame,Shape,Key,Ticket,BudgetedOwner,BudgetLimits,Entry,HOT_CELLS},
    adapter::{WindowSession,MoveMode,TransitionError,LocalFrame,ORIGINAL},controller::CellKind};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Center{pub x:i32,pub layer:i32,pub z:i32}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Shift{pub dx:i32,pub dy:i32,pub dz:i32}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum SessionError{Center,Delta,Pending,Stale,Incomplete,Revision,Transition(TransitionError)}
impl From<TransitionError>for SessionError{fn from(e:TransitionError)->Self{Self::Transition(e)}}
type R<T>=Result<T,SessionError>;
impl Center{
    fn frame(self)->R<Frame>{Frame::new(Shape::new(1,2).expect("fixed"),self.x,self.z,self.layer).map_err(|_|SessionError::Center)}
    fn shifted(self,d:Shift)->R<Self>{
        if [d.dx,d.dy,d.dz].iter().any(|x|!(-1..=1).contains(x))||d== (Shift{dx:0,dy:0,dz:0}){return Err(SessionError::Delta)}
        Ok(Self{x:self.x.checked_add(d.dx).ok_or(SessionError::Center)?,
            layer:self.layer.checked_add(d.dy).ok_or(SessionError::Center)?,
            z:self.z.checked_add(d.dz).ok_or(SessionError::Center)?})
    }
}
/// Global signed, integer-only authored terrain; repeated vertical bands
/// include stairs with exact one-block rise in a clear corridor. Seed
/// affects surrounding surfaces/decor, no official map or assets.
#[derive(Clone,Copy)]pub struct Terrain{seed:u32,ids:[u16;8]}
impl Terrain{
    pub fn new(r:&Registry,seed:u32)->R<Self>{
        let mut ids=[0;8];
        for(i,line)in ORIGINAL.iter().enumerate(){
            let v=r.parse_line(line).map_err(|_|SessionError::Transition(TransitionError::Policy))?;
            if r.canonical(v)!=Some(*line)||ids[..i].contains(&v.raw()){return Err(SessionError::Transition(TransitionError::Policy))}
            ids[i]=v.raw();
        }
        Ok(Self{seed,ids})
    }
    pub fn raw(self,x:i32,y:i32,z:i32)->u16{
        let bx=x.rem_euclid(16);let bz=z.rem_euclid(32);let ly=y.rem_euclid(32);
        let h=(x as u32).wrapping_mul(0x9e3779b1)^(z as u32).wrapping_mul(0x85ebca77)^self.seed;
        let corridor=(10..=14).contains(&bz);
        let height=if corridor{13+bx/4}else{12+(h%3)as i32};
        let id=if ly<height-2{3}else if ly<height{2}else if ly==height{if corridor{4}else{1}}
            else if !corridor&&bx==10&&(bz%8)==2&&ly<=height+4{7}
            else if !corridor&&bx==5&&bz==25&&ly<=height+3{5}
            else{0};
        self.ids[id]
    }
    fn cells(self,k:Key,out:&mut [u16;HOT_CELLS]){
        for(i,v)in out.iter_mut().enumerate(){*v=self.raw(k.x*16+(i%16)as i32,k.y*16+(i/256)as i32,k.z*16+((i/16)%16)as i32)}
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct MoveToken{ticket:Ticket}
#[derive(Clone,Copy)]struct Pending{token:MoveToken,target:Center,next:usize,total:usize}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct Counters{
    pub steps:u64,pub look_requests:u64,pub jump_requests:u64,pub begin_requests:u64,pub begun:u64,
    pub staged:u64,pub commits:u64,pub cancels:u64,pub local_teleports:u64,pub refusals:u64,
}
fn count(v:&mut u64){*v=v.saturating_add(1)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Phase{Ready,Pending{staged:usize,total:usize}}
pub struct OriginalSession<'r>{
    session:WindowSession<'r>,registry:&'r Registry,terrain:Terrain,center:Center,pending:Option<Pending>,
    revision:u64,counters:Counters,
}
impl<'r> OriginalSession<'r>{
    pub fn new(registry:&'r Registry,seed:u32,center:Center,feet:[f32;3],limits:BudgetLimits)->R<Self>{
        let f=center.frame()?;let terrain=Terrain::new(registry,seed)?;
        let o=BudgetedOwner::new_original(registry,f,limits,|k,c|terrain.cells(k,c))
            .map_err(|e|SessionError::Transition(TransitionError::Budget(e)))?;
        let session=WindowSession::new(o,feet)?;
        Ok(Self{session,registry,terrain,center,pending:None,revision:1,counters:Counters::default()})
    }
    pub fn center(&self)->Center{self.center}
    pub fn frame(&self)->Frame{self.session.frame()}
    pub fn local_frame(&self)->LocalFrame{self.session.local_frame()}
    pub fn phase(&self)->Phase{self.pending.map_or(Phase::Ready,|p|Phase::Pending{staged:p.next,total:p.total})}
    pub fn pose(&self)->[f32;6]{self.session.pose()}
    pub fn global_position(&self)->[f64;3]{self.session.global_position()}
    pub fn revision(&self)->u64{self.revision}
    pub fn epoch(&self)->u64{self.session.epoch()}
    pub fn owner_id(&self)->u64{self.session.entry(self.frame().keys().next().expect("nonempty")).expect("committed").owner_id}
    pub fn counters(&self)->Counters{self.counters}
    pub fn budget(&self)->crate::owner::BudgetStats{self.session.budget()}
    pub fn owner_memory(&self)->crate::owner::OwnerMemory{self.session.owner_memory()}
    pub fn cell(&self,c:[i32;3])->CellKind{self.session.cell(c)}
    pub fn entry(&self,k:Key)->Option<Entry>{self.session.entry(k)}
    pub fn view(&self,k:Key)->Option<crate::owner::OwnedView<'_>>{self.session.view(k)}
    pub(crate) fn window(&self)->&WindowSession<'r>{&self.session}
    fn fresh_revision(&self)->R<u64>{self.revision.checked_add(1).ok_or(SessionError::Revision)}
    fn refused<T>(&mut self,e:SessionError)->R<T>{count(&mut self.counters.refusals);Err(e)}
    fn advance(&mut self,dt:f32,s:f32,f:f32,lx:f32,ly:f32,jump:bool,kind:u8)->R<()>{
        if self.pending.is_some(){return self.refused(SessionError::Pending)}
        let next=match self.fresh_revision(){Ok(v)=>v,Err(e)=>return self.refused(e)};
        if let Err(e)=self.session.step(dt,s,f,lx,ly,jump){return self.refused(e.into())}
        self.revision=next;count(&mut self.counters.steps);
        if kind==1{count(&mut self.counters.look_requests)}if jump{count(&mut self.counters.jump_requests)}
        Ok(())
    }
    pub fn step(&mut self,dt:f32,strafe:f32,forward:f32)->R<()>{self.advance(dt,strafe,forward,0.,0.,false,0)}
    pub fn look(&mut self,yaw_delta:f32,pitch_delta:f32)->R<()>{self.advance(0.,0.,0.,yaw_delta,pitch_delta,false,1)}
    pub fn jump(&mut self,dt:f32,strafe:f32,forward:f32)->R<()>{self.advance(dt,strafe,forward,0.,0.,true,2)}
    fn begin(&mut self,target:Center,mode:MoveMode)->R<MoveToken>{
        count(&mut self.counters.begin_requests);
        if self.pending.is_some(){return self.refused(SessionError::Pending)}
        if let Err(e)=self.fresh_revision(){return self.refused(e)}
        let f=match target.frame(){Ok(v)=>v,Err(e)=>return self.refused(e)};
        let ticket=match self.session.begin(f,mode){Ok(v)=>v,Err(e)=>return self.refused(e.into())};
        // Exact owner created same ticket and immutable incoming set.
        let total=self.session.incoming(ticket).expect("just created plan").len();
        let token=MoveToken{ticket};self.pending=Some(Pending{token,target,next:0,total});count(&mut self.counters.begun);Ok(token)
    }
    pub fn begin_shift(&mut self,d:Shift)->R<MoveToken>{
        let c=match self.center.shifted(d){Ok(v)=>v,Err(e)=>{count(&mut self.counters.begin_requests);return self.refused(e)}};
        self.begin(c,MoveMode::KeepPose)
    }
    pub fn begin_teleport(&mut self,c:Center,feet:[f32;3])->R<MoveToken>{self.begin(c,MoveMode::Teleport(feet))}
    fn pending_for(&self,t:MoveToken)->R<Pending>{self.pending.filter(|p|p.token==t).ok_or(SessionError::Stale)}
    pub fn stage_next(&mut self,t:MoveToken)->R<bool>{
        let p=match self.pending_for(t){Ok(v)=>v,Err(e)=>return self.refused(e)};
        if p.next==p.total{return Ok(false)}
        let result=(||->Result<(),TransitionError>{
            let key=self.session.incoming(t.ticket)?[p.next];
            let mut j=self.session.reserve_job(t.ticket,key)?;
            let mut cells=[0;HOT_CELLS];self.terrain.cells(key,&mut cells);
            j.encode(self.registry,&cells)?;self.session.stage(&j)?;Ok(())
        })();
        if let Err(e)=result{return self.refused(e.into())}
        self.pending.as_mut().expect("same plan").next+=1;count(&mut self.counters.staged);Ok(true)
    }
    pub fn commit(&mut self,t:MoveToken)->R<()>{
        let p=match self.pending_for(t){Ok(v)=>v,Err(e)=>return self.refused(e)};
        if p.next!=p.total{return self.refused(SessionError::Incomplete)}
        let revision=match self.fresh_revision(){Ok(v)=>v,Err(e)=>return self.refused(e)};
        if let Err(e)=self.session.commit(t.ticket){return self.refused(e.into())}
        self.center=p.target;self.revision=revision;self.pending=None;count(&mut self.counters.commits);Ok(())
    }
    pub fn cancel(&mut self,t:MoveToken)->R<()>{
        if let Err(e)=self.pending_for(t){return self.refused(e)}
        if let Err(e)=self.session.cancel(t.ticket){return self.refused(e.into())}
        self.pending=None;count(&mut self.counters.cancels);Ok(())
    }
    pub fn teleport_current(&mut self,feet:[f32;3])->R<()>{
        if self.pending.is_some(){return self.refused(SessionError::Pending)}
        let revision=match self.fresh_revision(){Ok(v)=>v,Err(e)=>return self.refused(e)};
        if let Err(e)=self.session.teleport_current(feet){return self.refused(e.into())}
        self.revision=revision;count(&mut self.counters.local_teleports);Ok(())
    }
    #[cfg(service_fault)]pub(crate) fn corrupt_stage_for_test(&mut self,t:MoveToken)->R<()>{
        let p=match self.pending_for(t){Ok(v)=>v,Err(e)=>return self.refused(e)};
        if p.next==p.total{return self.refused(SessionError::Incomplete)}
        let result=(||->Result<(),TransitionError>{
            let key=self.session.incoming(t.ticket)?[p.next];
            let mut j=self.session.reserve_job(t.ticket,key)?;
            let mut cells=[0;HOT_CELLS];self.terrain.cells(key,&mut cells);
            let exact=crate::owner::codec::ColdSection::encode(self.registry,self.registry.fingerprint(),[key.x*16,key.y*16,key.z*16],&cells)
                .map_err(|e|TransitionError::Budget(crate::owner::BudgetError::Owner(crate::owner::OwnerError::Codec(e))))?;
            // Synthetic test-owned raw copy; actual job still reserved.
            let mut bad=exact.bytes().to_vec();*bad.last_mut().unwrap()^=1;j.fill_bytes(&bad)?;
            self.session.stage(&j)?;Ok(())
        })();
        match result{Err(e)=>self.refused(e.into()),Ok(())=>panic!("corrupt test input accepted")}
    }
}
