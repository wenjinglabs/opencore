#!/usr/bin/env python3
"""Reproduce minimal source adapter from frozen original signed world + generator."""
from pathlib import Path
import hashlib
here=Path(__file__).resolve().parent
world=(here/'../signed-section-game/section_play.rs').read_bytes()
runtime=(here/'../streaming-android-preview/native/lib.rs').read_bytes()
controller=(here/'../signed-section-game/controller.rs').read_bytes()
assert hashlib.sha256(world).hexdigest()=='5ed2ab260df498c01cc22e74385e2984cffd5efcc28ce44c9cfcf2186a274432'
assert hashlib.sha256(runtime).hexdigest()=='dadeb04f8f73f4e30bc5a32c028097041b343b90cd18188e35263af06a36abfb'
assert hashlib.sha256(controller).hexdigest()=='0bc0a874be335467216507da23de2d498571165ba14ede04a6179f7f7dc0636c'
# Keep the complete existing step path unchanged semantically; extract
# its exact ray/placement block into a helper so deliberate edit has no
# incidental yaw/pitch normalization or movement.
c=controller.decode()
a=c.index('        if action&3!=0 {')
b=c.index('    }\n\n    pub fn view_projection',a)
action=c[a:b]
assert action.endswith('        Ok(false)\n')
c=c[:a]+'''        self.apply_action(action)
    }

    // Exact original ray/action gate; movement/angle processing remains in
    // step_shared. Caller may invoke one deliberate action on current pose.
    #[inline]pub(crate) fn apply_action(&mut self,action:u32)->Result<bool,W::Error>{
'''+action+c[b:]
(here/'controller.rs').write_text('// Mechanically extracted exact ray-only gate from frozen signed controller by generate.py.\n'+c)
baseline=world.decode()
needle='    pub fn select(&mut self,id:i32)->R<()>{'
assert baseline.count(needle)==1
baseline=baseline.replace(needle,'''    // Host benchmark only: same isolated exact ray-only controller gate,
    // original dense owner (no SWD1). Not a production behavior change.
    pub fn ray_only_for_bench(&mut self,action:u32)->R<bool>{self.game.apply_action(action)}
'''+needle,1)
(here/'baseline_section.rs').write_text('// Benchmark-only exact original world adapter + ray-only forwarding method.\n'+baseline)
s=world.decode()
def once(a,b):
    global s
    assert s.count(a)==1,(a[:80],s.count(a))
    s=s.replace(a,b,1)
once('use std::cell::Cell as LocalCell;', 'use std::cell::Cell as LocalCell;\nuse crate::{delta, generator};')
once('Owner(owner::Error),Registry(owner::codec::registry::Error),Codec(owner::codec::Error),','Owner(owner::Error),Registry(owner::codec::registry::Error),Codec(owner::codec::Error),\n    Delta(delta::Error),SaveReceipt,Action,')
once('type R<T>=Result<T,Error>;', 'impl From<delta::Error> for Error{fn from(v:delta::Error)->Self{Self::Delta(v)}}\ntype R<T>=Result<T,Error>;')
once("pub struct SectionWorld<'r,const STRIPS:bool,C:LookupCache=NoCache>{",'''#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct EditReceipt{
    pub key:delta::Key,pub before:u8,pub after:u8,pub delta_revision:u64,
    pub owner_stamp:Stamp,
}
/// Exact sealed candidate; caller must persist/read back authoritative SWD1.
/// Process owner ID prevents accepting a candidate from another session.
pub const MAX_SAVE_WIRE:usize=108+delta::MAX_ENTRIES*12;
pub const MAX_ACK_EXTERNAL_LOGICAL:usize=2*MAX_SAVE_WIRE+2*MAX_BYTES;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct SaveAckMemory{
    pub owner_payload:usize,pub owner_metadata:usize,pub delta_backing:usize,
    pub plan_capacity:usize,pub readback_logical_bytes:usize,pub two_section_snapshot_bound:usize,
    pub external_logical_bound:usize,pub total_logical_bound:usize,
}
pub struct SavePlan{identity:delta::Identity,revision:u64,window:u64,bytes:Vec<u8>}
impl SavePlan{
    pub fn identity(&self)->delta::Identity{self.identity}
    pub fn revision(&self)->u64{self.revision}
    pub fn bytes(&self)->&[u8]{&self.bytes}
    pub fn capacity(&self)->usize{self.bytes.capacity()}
}
pub struct SectionWorld<'r,const STRIPS:bool,C:LookupCache=NoCache>{''')
once('    cache:C,\n    // External','''    cache:C,
    delta:delta::Delta,saved_revision:u64,
    edit_revision:Option<u64>,last_edit:Option<EditReceipt>,
    // External''')
once("    fn new(registry:&'r Registry,frame:Frame,limits:Limits)->R<Self>{\n        let policy=CubePolicy::new(registry)?;\n        let owner=Owner::new(registry,frame.radius,frame.layer,limits)?;\n        Ok(Self{registry,owner,policy,frame,cache:C::new(),peak_preflight_bytes:0})\n    }",'''    fn new(registry:&'r Registry,frame:Frame,limits:Limits,delta:delta::Delta)->R<Self>{
        generator::check_identity(registry,delta.identity())?;
        if frame.layer!=0||frame.radius>3{return Err(Error::Coordinate)}
        let policy=CubePolicy::new(registry)?;
        let owner=Owner::new(registry,frame.radius,frame.layer,limits)?;
        let saved_revision=delta.revision();
        Ok(Self{registry,owner,policy,frame,cache:C::new(),delta,saved_revision,edit_revision:None,last_edit:None,peak_preflight_bytes:0})
    }''')
once('''    fn set(&mut self,c:Cell,expected:Access,line:&str)->R<bool>{
        let Some((key,index))=self.frame.locate(c)else{return Err(Error::Missing)};
        let Some(v)=self.owner.view(key)else{return Err(Error::Missing)};
        let actual=self.policy.classify(v.cells[index]);
        if actual!=expected{return Err(if expected==Access::Air{Error::NotAir}else{Error::NotSolid})}
        let stamp=v.stamp;
        let after=self.owner.edit_line(stamp,index,line)?;
        if stamp!=after{self.cache.invalidate();}
        Ok(stamp!=after)
    }''','''    fn set(&mut self,c:Cell,expected:Access,line:&str)->R<bool>{
        let Some((key,index))=self.frame.locate(c)else{return Err(Error::Missing)};
        let Some(v)=self.owner.view(key)else{return Err(Error::Missing)};
        let actual=self.policy.classify(v.cells[index]);
        if actual!=expected{return Err(if expected==Access::Air{Error::NotAir}else{Error::NotSolid})}
        let stamp=v.stamp;
        let before=self.policy.ids.iter().position(|&r|r==v.cells[index]).ok_or(Error::Material)? as u8;
        let after=ORIGINAL.iter().position(|&n|n==line).ok_or(Error::Material)? as u8;
        let rev=self.edit_revision.ok_or(Error::Action)?;
        self.apply_checked(stamp,key,index,before,after,rev)
    }
    // Private bridge only. Exclusive borrow of prepared delta; no fallible
    // operation between changed owner mutation and delta commit.
    fn apply_checked(&mut self,stamp:Stamp,key:Key,index:usize,before:u8,after:u8,rev:u64)->R<bool>{
        if stamp.key!=key||index>=CELLS{return Err(Error::Coordinate)}
        let line=*ORIGINAL.get(after as usize).ok_or(Error::Material)?;
        let raw=*self.policy.ids.get(before as usize).ok_or(Error::Material)?;
        let cells=self.owner.view_cells(key).ok_or(Error::Missing)?;
        if cells[index]!=raw{return Err(Error::Invariant)}
        let delta_key=delta::Key{x:key.x,z:key.z,cell:index as u16};
        let plan=self.delta.prepare_edit(rev,delta_key,before,after,&generator::base)?;
        if !plan.changed(){return Ok(false)}
        // Failure drops plan, including any staged growth, and owner has not
        // changed. The Owner validates stamp/registry/revision first.
        let new_stamp=self.owner.edit_line(stamp,index,line)?;
        if new_stamp==stamp{return Err(Error::Invariant)}
        // Infallible commit immediately after successful actual owner edit.
        let changed=plan.commit();debug_assert!(changed);
        self.cache.invalidate();
        self.last_edit=Some(EditReceipt{key:delta_key,before,after,delta_revision:self.delta.revision(),owner_stamp:new_stamp});
        Ok(true)
    }''')
once('    pub fn layer(self)->i32{self.layer}', '    pub fn layer(self)->i32{self.layer}\n    pub fn radius(self)->u8{self.radius}')
once('    fn all_clean(&self)->R<()>{\n        if self.owner.center().is_none()', '    fn all_clean(&self)->R<()>{\n        if self.delta.revision()!=self.saved_revision{return Err(Error::Dirty)}\n        if self.owner.center().is_none()')
once('''    pub fn load(registry:&'r Registry,target:Frame,limits:Limits,format:Format,inputs:&[(Key,&[u8])],p:Vec3)->R<Self>{
        let mut world=SectionWorld::<STRIPS,C>::new(registry,target,limits)?;
        SectionWorld::<STRIPS,C>::validate_inputs(target,format,inputs)?;
        world.preflight_pose(target,p,format,inputs)?;
        world.commit_window(target,format,inputs)?;
        let selected=world.policy.select(1)?;
        let game=Game::from_validated_pose(world,selected,p).ok_or(Error::Invariant)?;
        Ok(Self{game})
    }
    pub fn step(&mut self,dt:f32,s:f32,f:f32,lx:f32,ly:f32,actions:u32)->R<bool>{
        self.game.step_shared(dt,s,f,lx,ly,actions)
    }''','''    pub fn create(registry:&'r Registry,target:Frame,limits:Limits,delta_limits:delta::Limits,seed:i32,world_id:[u8;16],p:Vec3)->R<Self>{
        generator::check_limits(delta_limits)?;
        let id=generator::identity(registry,seed,world_id)?;
        let d=delta::Delta::new(id,delta_limits)?;
        Self::load_materialized(registry,target,limits,d,p)
    }
    /// Caller is responsible for trusted authoritative readback provenance.
    /// This isolated constructor checks exact SWD1 only, not physical disk.
    pub fn open_checked_readback(registry:&'r Registry,target:Frame,limits:Limits,delta_limits:delta::Limits,id:delta::Identity,bytes:&[u8],p:Vec3)->R<Self>{
        generator::check_limits(delta_limits)?;generator::check_identity(registry,id)?;
        let d=delta::Delta::decode(bytes,id,delta_limits,&generator::base)?;
        Self::load_materialized(registry,target,limits,d,p)
    }
    fn load_materialized(registry:&'r Registry,target:Frame,limits:Limits,d:delta::Delta,p:Vec3)->R<Self>{
        let mut world=SectionWorld::<STRIPS,C>::new(registry,target,limits,d)?;
        let prepared=generator::prepare(registry,&world.delta,None,target,target.radius)?;
        let inputs=prepared.refs();let format=Format::Mcc1;
        SectionWorld::<STRIPS,C>::validate_inputs(target,format,&inputs)?;
        world.preflight_pose(target,p,format,&inputs)?;
        world.commit_window(target,format,&inputs)?;
        let selected=world.policy.select(1)?;
        let game=Game::from_validated_pose(world,selected,p).ok_or(Error::Invariant)?;
        Ok(Self{game})
    }
    /// Movement/look/jump separate from deliberate edit action. No caller
    /// can combine a movement pulse and an edit/refusal in this adapter.
    pub fn movement(&mut self,dt:f32,s:f32,f:f32,lx:f32,ly:f32,jump:bool)->R<()> {
        let changed=self.game.step_shared(dt,s,f,lx,ly,if jump{4}else{0})?;
        if changed{return Err(Error::Invariant)}Ok(())
    }
    /// One actual original ray edit: remove=1/place=2, dt=0 and no look/move.
    /// Stale revision/invalid action rejected before entering controller.
    pub fn edit_ray(&mut self,expected_rev:u64,action:u32)->R<Option<EditReceipt>>{
        self.game.world.last_edit=None;
        if action!=1&&action!=2{return Err(Error::Action)}
        if self.game.world.delta.revision()!=expected_rev{return Err(Error::Delta(delta::Error::Stale))}
        self.game.world.edit_revision=Some(expected_rev);
        let result=self.game.apply_action(action);
        self.game.world.edit_revision=None;
        let changed=result?;
        let receipt=self.game.world.last_edit.take();
        debug_assert_eq!(changed,receipt.is_some());
        Ok(receipt)
    }''')
once('''    pub fn move_window(&mut self,center:Key,mode:MoveMode,format:Format,inputs:&[(Key,&[u8])])->R<()>{
        let old=self.game.world.frame;
        let target=Frame::new(center,old.radius,old.layer)?;
        let (p,teleport)=match mode{MoveMode::KeepPose=>(old.rebase(self.game.position,target)?,false),MoveMode::Teleport(p)=>(p,true)};
        // Conservative first milestone: no dirty committed section even in
        // overlap when moving windows; explicit verified save ack required.
        self.game.world.all_clean()?;
        SectionWorld::<STRIPS,C>::validate_inputs(target,format,inputs)?;
        self.game.world.preflight_pose(target,p,format,inputs)?;
        self.game.world.commit_window(target,format,inputs)?;''','''    pub fn move_window(&mut self,center:Key,mode:MoveMode)->R<()>{
        let old=self.game.world.frame;
        let target=Frame::new(center,old.radius,old.layer)?;
        // Global authoritative saved revision and every owner dirty flag
        // must be clean before any incoming section preparation.
        self.game.world.all_clean()?;
        let (p,teleport)=match mode{MoveMode::KeepPose=>(old.rebase(self.game.position,target)?,false),MoveMode::Teleport(p)=>(p,true)};
        let prepared=generator::prepare(self.game.world.registry,&self.game.world.delta,Some(old),target,target.radius)?;
        let inputs=prepared.refs();let format=Format::Mcc1;
        SectionWorld::<STRIPS,C>::validate_inputs(target,format,&inputs)?;
        self.game.world.preflight_pose(target,p,format,&inputs)?;
        self.game.world.commit_window(target,format,&inputs)?;''')
once('''    pub fn snapshot(&mut self,s:Stamp)->R<ColdSection>{Ok(self.game.world.owner.snapshot(s)?)}
    /// External caller must actually persist and verify; this only checks
    /// exact readback. Test in-memory readback is not proof of file durability.
    pub fn acknowledge_verified(&mut self,s:Stamp,bytes:&[u8])->R<()>{self.game.world.owner.acknowledge_saved(s,bytes)?;self.game.world.cache.invalidate();Ok(())}
}''','''    pub fn delta_identity(&self)->delta::Identity{self.game.world.delta.identity()}
    pub fn delta_revision(&self)->u64{self.game.world.delta.revision()}
    pub fn saved_revision(&self)->u64{self.game.world.saved_revision}
    pub fn delta_entries(&self)->&[delta::Entry]{self.game.world.delta.entries()}
    pub fn delta_backing(&self)->usize{self.game.world.delta.backing()}
    pub fn can_close(&self)->R<()>{self.game.world.all_clean()}
    pub fn materialize(&self,key:Key)->R<[u8;CELLS]>{Ok(self.game.world.delta.materialize(key.x,key.z,&generator::base)?)}
    /// Full exact verification of current resident hot payload against the
    /// authoritative sparse generator+delta (one section scratch).
    pub fn verify_resident(&self)->R<()>{
        let w=&self.game.world;let c=w.frame.center;let r=i32::from(w.frame.radius);
        for x in c.x-r..=c.x+r{for z in c.z-r..=c.z+r{
            let key=Key{x,z};let cells=w.owner.view_cells(key).ok_or(Error::Invariant)?;
            let decoded=w.delta.materialize(x,z,&generator::base)?;
            for i in 0..CELLS{if cells[i]!=w.policy.ids[decoded[i]as usize]{return Err(Error::Invariant)}}
        }}Ok(())
    }
    fn window_identity(&self)->R<u64>{Ok(self.entry(self.frame().center()).ok_or(Error::Invariant)?.stamp.window)}
    pub fn prepare_save(&self,expected_rev:u64)->R<SavePlan>{
        if expected_rev!=self.delta_revision(){return Err(Error::Delta(delta::Error::Stale))}
        self.verify_resident()?;
        let bytes=self.game.world.delta.encode(&generator::base)?;
        if bytes.capacity()>MAX_SAVE_WIRE{return Err(Error::Budget)}
        Ok(SavePlan{identity:self.delta_identity(),revision:expected_rev,window:self.window_identity()?,bytes})
    }
    pub fn save_ack_memory_bound(&self,plan:&SavePlan,readback_len:usize)->R<SaveAckMemory>{
        if readback_len!=plan.bytes.len()||plan.bytes.capacity()>MAX_SAVE_WIRE||readback_len>MAX_SAVE_WIRE{return Err(Error::Budget)}
        let snapshots=2*MAX_BYTES;let cap=plan.bytes.capacity();
        let external=cap.checked_add(readback_len).and_then(|v|v.checked_add(snapshots)).ok_or(Error::Budget)?;
        if external>MAX_ACK_EXTERNAL_LOGICAL{return Err(Error::Budget)}
        let m=self.memory();let delta=self.delta_backing();
        let total=m.resident_payload_bytes.checked_add(m.metadata_backing_bytes).and_then(|v|v.checked_add(delta)).and_then(|v|v.checked_add(external)).ok_or(Error::Budget)?;
        Ok(SaveAckMemory{owner_payload:m.resident_payload_bytes,owner_metadata:m.metadata_backing_bytes,delta_backing:delta,
            plan_capacity:cap,readback_logical_bytes:readback_len,two_section_snapshot_bound:snapshots,external_logical_bound:external,total_logical_bound:total})
    }
    /// ONLY invoke after the caller has exact authoritative SWD1 readback
    /// from its trusted store. This method proves identity/bytes/current
    /// cells/stamps, not disk provenance. No public per-section clean bypass.
    fn acknowledge_exact_readback(&mut self,plan:&SavePlan,readback:&[u8])->R<()>{
        if plan.identity!=self.delta_identity()||plan.window!=self.window_identity()?||plan.revision!=self.delta_revision()||plan.bytes!=readback{return Err(Error::SaveReceipt)}
        let _=self.save_ack_memory_bound(plan,readback.len())?;
        self.verify_resident()?;
        let w=&mut self.game.world;let c=w.frame.center;let r=i32::from(w.frame.radius);
        // Owner verifies its exact stamped canonical materialized section.
        // The authoritative store contains SWD1 generator+delta, not MCC1
        // files: this deterministic snapshot is a section-equivalence proof.
        // A later internal ack error may leave some clean flags, but global
        // saved_revision stays old and still refuses all moves/close.
        for x in c.x-r..=c.x+r{for z in c.z-r..=c.z+r{
            let e=w.owner.entry(Key{x,z}).ok_or(Error::Invariant)?;
            if e.dirty{let bytes=w.owner.snapshot(e.stamp)?;w.owner.acknowledge_saved(e.stamp,bytes.bytes())?;w.cache.invalidate();}
        }}
        w.saved_revision=plan.revision;Ok(())
    }
    /// Test-only caller-controlled memory readback -- NEVER physical save.
    #[cfg(any(test,synthetic_receipts))]
    pub fn acknowledge_synthetic_readback(&mut self,plan:&SavePlan,readback:&[u8])->R<()>{self.acknowledge_exact_readback(plan,readback)}
}
#[cfg(test)]#[path="bridge_tests.rs"]mod bridge_tests;''')
(here/'section_play.rs').write_text('// Mechanically adapted from exact signed-section-game/section_play.rs by generate.py.\n'+s)
r=runtime.decode();base=r[r.index('fn mix('):r.index('struct Prepared{')]
digest=hashlib.sha256(base.encode()).digest()
(here/'generator_exact.rs').write_text('// SPDX-License-Identifier: Apache-2.0\n// Exact original 0.17 generator functions, extracted by generate.py.\n'+base.replace('fn generated_id(', 'pub fn generated_id(',1)+'pub const GENERATOR_FINGERPRINT:[u8;32]=['+','.join(str(v) for v in digest)+'];\n')
print('generator_sha256',digest.hex())
