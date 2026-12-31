// SPDX-License-Identifier: Apache-2.0
//! Explicit source-only volatile abandonment for unresolved recovery.
//! No store write/delete/retry/fallback. Host renderer ownership gate;
//! future Android JNI must preserve this exact generation/lease contract.
use super::*;
use crate::{mesh,renderer};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Unresolved{
    NotReady(Status),ReadFailure,UnexpectedReady,
}
/// Sealed exact world/lease/current operation and GL generation token.
/// Created only for a blocked, currently unresolved disk state.
pub struct RecoveryToken{identity:Identity,info:Info,reason:Unresolved,generation:u64}
impl RecoveryToken{
    pub fn lease(&self)->u64{self.info.lease}
    pub fn operation(&self)->u64{self.info.operation}
    pub fn live_revision(&self)->u64{self.info.live_revision}
    pub fn generation(&self)->u64{self.generation}
    pub fn reason(&self)->Unresolved{self.reason}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct AbandonReceipt{
    pub lease:u64,pub operation:u64,pub live_revision:u64,pub last_verified_revision:u64,
    pub discarded_unacknowledged_edits:bool,pub reason:Unresolved,
}
struct Gl{generation:u64,renderer:renderer::SectionRenderer,cleanup_failed:bool}
/// One CPU durable session and at most one host GL renderer. No mutable
/// CPU escape. Android production must use its owner-thread/generation
/// lifecycle and explicit context-loss retirement; this host proof only
/// marks retirement on successful owning-context destroy.
pub struct Runtime<'r>{
    cpu:DurableSession<'r>,palette:mesh::Palette,
    gl:Option<Gl>,last_generation:u64,retired_generation:u64,
}
impl<'r> Runtime<'r>{
    pub fn new(cpu:DurableSession<'r>)->Result<Self,(DurableSession<'r>,Error)>{
        let reg=cpu.game.game.world.registry;
        match mesh::Palette::new(reg){
            Ok(palette)=>Ok(Self{cpu,palette,gl:None,last_generation:0,retired_generation:0}),
            Err(_)=>Err((cpu,Error::Invariant)),
        }
    }
    pub fn info(&self)->Info{self.cpu.info()}
    pub fn game(&self)->&Session<'r,true>{self.cpu.game()}
    pub fn disk_status(&self)->R<Status>{self.cpu.disk_status()}
    pub fn active_generation(&self)->Option<u64>{self.gl.as_ref().map(|g|g.generation)}
    pub fn generation(&self)->u64{self.last_generation}
    pub fn movement(&mut self,dt:f32,s:f32,f:f32,yaw:f32,pitch:f32,jump:bool)->R<()>{self.cpu.movement(dt,s,f,yaw,pitch,jump)}
    pub fn select(&mut self,id:i32)->R<()>{self.cpu.select(id)}
    pub fn edit_ray(&mut self,expected:u64,action:u32)->R<Option<EditReceipt>>{self.cpu.edit_ray(expected,action)}
    pub fn save(&mut self,rev:u64,digest:[u8;32])->R<SaveReceipt>{self.cpu.save(rev,digest)}
    pub fn reconcile(&mut self,rev:u64,op:u64)->R<Reconcile>{self.cpu.reconcile(rev,op)}
    pub fn move_window(&mut self,c:Key,m:MoveMode)->R<()>{self.cpu.move_window(c,m)}
    pub fn discard_reopen(&mut self,ok:bool,rev:u64,op:u64,c:Key,pose:[f32;3])->R<()>{self.cpu.discard_reopen(ok,rev,op,c,pose)}
    pub fn attach(&mut self,generation:u64)->R<()>{
        if generation==0||generation<=self.last_generation||self.gl.is_some()||self.retired_generation!=self.last_generation{return Err(Error::GlContext)}
        let r=usize::from(self.cpu.game().frame().radius());let area=(2*r+1).pow(2);
        let limits=renderer::Limits{max_sections:area,max_cache_entries:area,max_cached_bytes:2*1024*1024,max_scratch_vertices:mesh::MAX_SECTION_VERTICES};
        let gl=renderer::SectionRenderer::new(limits).map_err(|_|Error::GlContext)?;
        self.gl=Some(Gl{generation,renderer:gl,cleanup_failed:false});self.last_generation=generation;Ok(())
    }
    pub fn draw(&mut self,generation:u64,w:i32,h:i32)->R<renderer::Work>{
        let gl=self.gl.as_mut().filter(|g|g.generation==generation&&!g.cleanup_failed).ok_or(Error::GlContext)?;
        gl.renderer.draw(self.cpu.game(),&self.palette,w,h).map_err(|_|Error::GlContext)
    }
    pub fn release(&mut self,generation:u64)->R<()>{
        let gl=self.gl.as_mut().filter(|g|g.generation==generation&&!g.cleanup_failed).ok_or(Error::GlContext)?;
        // Exact current owner context verified by the frozen SectionRenderer.
        // Wrong context returns before GL work, so exact owner restoration
        // can retry. Other GL cleanup errors may have cleared local names;
        // latch failure, never retry a no-op deletion as proof of retirement.
        // Future Android trusted context-loss retirement is separate.
        match gl.renderer.destroy(){
            Ok(())=>{},
            Err("wrong GL context")=>return Err(Error::GlContext),
            Err(_)=>{gl.cleanup_failed=true;return Err(Error::GlContext)}
        }
        self.gl=None;self.retired_generation=generation;Ok(())
    }
    fn unresolved(&self)->R<Unresolved>{
        if self.cpu.blocked.is_none(){return Err(Error::Invariant)}
        match self.cpu.store.load(){
            Err(StoreError::NotReady(s))=>Ok(Unresolved::NotReady(s)),
            Err(_)=>Ok(Unresolved::ReadFailure),
            Ok(l)=>{
                let valid=l.info.identity==self.cpu.game.delta_identity()&&bounded_readback(&l);
                let old=valid&&l.info.revision==self.cpu.expected_revision&&l.bytes==self.cpu.expected&&sha256(&l.bytes)==self.cpu.expected_digest;
                let candidate=valid&&self.cpu.pending.as_ref().is_some_and(|p|l.info.revision==p.plan.revision()&&l.bytes==p.plan.bytes()&&sha256(&l.bytes)==p.digest);
                if old||candidate{return Err(Error::RecoveryResolved)}
                Ok(Unresolved::UnexpectedReady)
            }
        }
    }
    /// Read-only check before showing user's explicit discard warning.
    /// A Ready exact old/candidate must be explicitly reconciled instead.
    pub fn prepare_recovery_abandon(&self)->R<RecoveryToken>{
        let reason=self.unresolved()?;
        Ok(RecoveryToken{identity:self.cpu.game.delta_identity(),info:self.cpu.info(),reason,generation:self.last_generation})
    }
    /// Explicit confirmed volatile discard, no disk write or clean ack.
    /// Requires same exact world/lease/live/op/pending token and successful
    /// retirement of that GL generation; rechecks unresolved read-only.
    /// Returns ownership unchanged on refusal.
    pub fn abandon_for_recovery(self,token:RecoveryToken,confirmed:bool)->Result<AbandonReceipt,(Self,Error)>{
        if !confirmed{return Err((self,Error::ConfirmRequired))}
        if token.identity!=self.cpu.game.delta_identity()||token.info!=self.cpu.info()||token.generation!=self.last_generation{return Err((self,Error::Stale))}
        if self.gl.is_some()||self.retired_generation!=self.last_generation{return Err((self,Error::GlActive))}
        let reason=match self.unresolved(){Ok(v)=>v,Err(e)=>return Err((self,e))};
        if reason!=token.reason{return Err((self,Error::Stale))}
        let info=self.cpu.info();
        // Return receipt and DROP CPU/session/lease. No save/recovery/rename/
        // staging discard, no new authoritative state inferred.
        Ok(AbandonReceipt{lease:info.lease,operation:info.operation,live_revision:info.live_revision,
            last_verified_revision:info.last_verified_revision,discarded_unacknowledged_edits:info.live_revision!=info.saved_revision,reason})
    }
    /// Strict ordinary close additionally requires renderer retirement.
    pub fn try_close(self)->Result<(),(Self,Error)>{
        if self.gl.is_some()||self.retired_generation!=self.last_generation{return Err((self,Error::GlActive))}
        let Self{cpu,palette,gl,last_generation,retired_generation}=self;
        match cpu.try_close(){
            Ok(())=>Ok(()),
            Err((cpu,e))=>Err((Self{cpu,palette,gl,last_generation,retired_generation},e)),
        }
    }
}
