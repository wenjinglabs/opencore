//! Read-only signed window experiment for exact ATIS section identities.
//! Reuse original Frame, residency planner and generic Game controller.
//! Never translate unknown canonical identities into registry IDs or air.
//! No engine/APK/world mutation, rendering, Java/mod or actual gameplay.
#![deny(unsafe_code)]
// Existing source include for planner/Frame compatibility. Its inherited
// cold-codec ARM CRC hardware intrinsics have a separately guarded unsafe
// implementation. This host does not call dense Owner/cold-codec paths.
// New window/import/fixtures code remains under deny(unsafe_code).
#[allow(dead_code,unsafe_code)]
#[path="../../section-payload-owner/owner.rs"]mod owner;
#[allow(dead_code)]
#[path="../../voxel-opt/native/world.rs"]mod world;
#[allow(dead_code)]
#[path="../../signed-section-game/controller.rs"]mod controller;
#[allow(dead_code)]
#[path="../../signed-section-game/section_play.rs"]mod section_play;
use anvil_typed_import::{Builtins,ImportedSection,State,Mapping,CELLS};
use anvil_typed_import::codec::{self,MAX_ENCODED_BYTES};
use controller::{Game,PlayWorld,CellKind,Cell,Vec3};
pub use owner::residency::{Key,Stamp};
use owner::residency::{Window,LoadAck};
pub use section_play::Frame;
use section_play::ORIGINAL;

pub const MAX_RADIUS:u8=4; // host read-only milestone, ≤81 committed payloads
const MAX_LAYER_INDEX:i32=1_874_999; // full extent, not origin only
const MIN_LAYER_INDEX:i32=-1_875_000;
pub const MAX_PAYLOAD_CAPACITY:usize=64*1024*1024;
pub const MAX_INPUT_BYTES:usize=64*1024*1024;
const UNSUPPORTED:u8=255;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Access{Air,Solid(u8),Unsupported,Missing,Outside}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{
    Bounds,Precision,Inputs,Budget,Allocation,BlockedPose,ReadOnly,Invariant,
    Codec(codec::Error),Planner(owner::residency::Error),
}
impl From<codec::Error> for Error{fn from(v:codec::Error)->Self{Self::Codec(v)}}
impl From<owner::residency::Error> for Error{fn from(v:owner::residency::Error)->Self{Self::Planner(v)}}
impl std::fmt::Display for Error{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{write!(f,"{self:?}")}}
impl std::error::Error for Error{}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Limits{
    pub max_owned_sections:usize,
    pub max_owned_payload_capacity:usize,
    pub max_input_bytes:usize,
}
impl Limits{
    pub fn bounded(radius:u8)->Result<Self,Error>{
        if radius>MAX_RADIUS{return Err(Error::Bounds)}
        let area=(2*radius as usize+1).pow(2);
        Ok(Self{max_owned_sections:2*area,max_owned_payload_capacity:MAX_PAYLOAD_CAPACITY,max_input_bytes:MAX_INPUT_BYTES})
    }
    fn validate(self,radius:u8)->Result<(),Error>{
        let area=(2*radius as usize+1).pow(2);
        if self.max_owned_sections<area||self.max_owned_sections>2*area||self.max_owned_payload_capacity==0||self.max_owned_payload_capacity>MAX_PAYLOAD_CAPACITY||self.max_input_bytes==0||self.max_input_bytes>MAX_INPUT_BYTES{return Err(Error::Budget)}
        Ok(())
    }
}
fn frame(center:Key,radius:u8,layer:i32)->Result<Frame,Error>{
    if radius>MAX_RADIUS||!(MIN_LAYER_INDEX..=MAX_LAYER_INDEX).contains(&layer){return Err(Error::Bounds)}
    let r=i32::from(radius);
    if !((MIN_LAYER_INDEX+r)..=(MAX_LAYER_INDEX-r)).contains(&center.x)||!((MIN_LAYER_INDEX+r)..=(MAX_LAYER_INDEX-r)).contains(&center.z){return Err(Error::Bounds)}
    Frame::new(center,radius,layer).map_err(|_|Error::Bounds)
}
fn origin(frame:Frame,k:Key)->[i32;3]{[k.x*16,frame.layer()*16,k.z*16]}
/// Same EXACT approved original material lines as signed-section-game,
/// but compares separate canonical resource+property fields from ATIS.
/// Storage builtin IDs (including Minecraft's own air) grant no policy.
/// Untrusted text is never joined into a TSV or extension declaration.
pub fn classify(s:State<'_>)->Access{
    for(i,line)in ORIGINAL.iter().enumerate(){
        let mut rows=line.split('\t');let name=rows.next().expect("known policy row");
        if s.name()!=name{continue}
        let props=rows.map(|p|p.split_once('=').expect("known policy property"));
        if s.properties().eq(props){return if i==0{Access::Air}else{Access::Solid(i as u8)}}
    }
    Access::Unsupported
}
fn code(s:State<'_>)->u8{match classify(s){Access::Air=>0,Access::Solid(v)=>v,_=>UNSUPPORTED}}
fn from_code(v:u8)->Access{match v{0=>Access::Air,1..=7=>Access::Solid(v),_=>Access::Unsupported}}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Classification{
    pub exact_builtin_cells:usize,
    pub unsupported_storage_cells:usize,
    pub approved_air_cells:usize,
    pub approved_solid_cells:usize,
    pub policy_barrier_cells:usize,
}
impl Classification{
    pub fn add(&mut self,x:Self){
        self.exact_builtin_cells+=x.exact_builtin_cells;
        self.unsupported_storage_cells+=x.unsupported_storage_cells;
        self.approved_air_cells+=x.approved_air_cells;
        self.approved_solid_cells+=x.approved_solid_cells;
        self.policy_barrier_cells+=x.policy_barrier_cells;
    }
}
/// Separate read-only aggregate inspection; no cell data, state strings or
/// gameplay inference returned. Storage identity and game policy disjoint.
pub fn inspect(s:&ImportedSection)->Classification{
    let mut out=Classification::default();
    for i in 0..CELLS{
        let cell=s.at(i).expect("validated section index");
        match cell.mapping(){Mapping::ExactBuiltin(_)=>out.exact_builtin_cells+=1,Mapping::Unsupported=>out.unsupported_storage_cells+=1}
        match classify(cell){Access::Air=>out.approved_air_cells+=1,Access::Solid(_)=>out.approved_solid_cells+=1,_=>out.policy_barrier_cells+=1}
    }
    out
}
struct Loaded{key:Key,section:ImportedSection,classes:Vec<u8>}
impl Loaded{
    fn new(k:Key,section:ImportedSection)->Result<Self,Error>{
        let mut classes=Vec::new();classes.try_reserve_exact(section.palette_len()).map_err(|_|Error::Allocation)?;
        for i in 0..section.palette_len(){classes.push(code(section.state(i as u16).ok_or(Error::Invariant)?));}
        Ok(Self{key:k,section,classes})
    }
    fn capacity(&self)->usize{self.section.memory().retained_capacity_bytes()+self.classes.capacity()}
    fn access(&self,i:usize)->Access{
        let Some(local)=self.section.local_index(i)else{return Access::Missing};
        self.classes.get(local as usize).copied().map(from_code).unwrap_or(Access::Missing)
    }
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Memory{
    pub resident_sections:usize,
    /// Canonical arena+descriptors+packed indices+one policy byte/local entry.
    pub resident_payload_capacity:usize,
    pub resident_metadata_capacity:usize,
    /// Historical peak conservative requested bound for successful old+incoming transaction.
    pub max_success_reserved_payload:usize,
    /// Measured logical actual retained capacity of old+staged payloads.
    pub max_success_staged_payload:usize,
    pub max_success_input_bytes:usize,
    pub max_success_metadata_capacity:usize,
}
fn find(list:&[Loaded],key:Key)->Option<&Loaded>{
    list.binary_search_by_key(&key,|v|v.key).ok().map(|i|&list[i])
}
fn upper_for(bytes:&[u8])->Result<usize,Error>{
    // Conservative precharge from the bounded ATIS byte envelope plus 32
    // bytes/local entry for exact owned descriptor+class capacity. This is a
    // sizing hint only; actual decoder independently verifies every byte,
    // CRC, identity, mapping and index before allocation. Never trust field
    // claims as content or reserve unchecked large lengths.
    if !(codec::HEADER_BYTES+8..=MAX_ENCODED_BYTES).contains(&bytes.len()){return Err(Error::Codec(codec::Error::Length))}
    let n=u16::from_be_bytes([bytes[52],bytes[53]])as usize;
    if !(1..=CELLS).contains(&n){return Err(Error::Codec(codec::Error::Length))}
    bytes.len().checked_add(32*n).ok_or(Error::Budget)
}
struct ImportWorld<'a>{
    builtins:&'a Builtins,planner:Window<true>,frame:Frame,radius:u8,
    resident:Vec<Loaded>,limits:Limits,memory:Memory,
}
impl<'a> ImportWorld<'a>{
    fn new(builtins:&'a Builtins,target:Frame,radius:u8,limits:Limits)->Result<Self,Error>{
        limits.validate(radius)?;
        Ok(Self{builtins,planner:Window::new(radius,target.layer())?,frame:target,radius,resident:Vec::new(),limits,memory:Memory::default()})
    }
    fn access(&self,c:Cell)->Access{
        let Some((k,i))=self.frame.locate(c)else{return Access::Outside};
        find(&self.resident,k).map(|v|v.access(i)).unwrap_or(Access::Missing)
    }
    fn prospective(&self,target:Frame,staged:&[Loaded],c:Cell)->Access{
        let Some((k,i))=target.locate(c)else{return Access::Outside};
        find(&self.resident,k).or_else(||find(staged,k)).map(|v|v.access(i)).unwrap_or(Access::Missing)
    }
    fn body_clear(&self,target:Frame,staged:&[Loaded],p:Vec3)->bool{
        if target.wall(p){return false}
        let(min,max)=controller::body_cells(p);
        for x in min[0]..=max[0]{for y in min[1]..=max[1]{for z in min[2]..=max[2]{
            if self.prospective(target,staged,[x,y,z])!=Access::Air{return false}
        }}}
        true
    }
    fn activate(&mut self,target:Frame,inputs:&[(Key,&[u8])],p:Vec3)->Result<(),Error>{
        if target.layer()!=self.frame.layer(){return Err(Error::Bounds)}
        let area=(2*self.radius as usize+1).pow(2);
        let plan=self.planner.prepare(target.center())?;
        // Exact ordered delta, no overlap replacement, duplicate, missing,
        // foreign layer/coordinate or extra payload accepted.
        if inputs.len()!=plan.enter().len()||inputs.len()>area||!inputs.iter().zip(plan.enter()).all(|(a,b)|a.0==*b){return Err(Error::Inputs)}
        if self.resident.len()+inputs.len()>self.limits.max_owned_sections{return Err(Error::Budget)}
        let old_payload=self.resident.iter().map(Loaded::capacity).sum::<usize>();
        let mut reserved=old_payload;let mut input_bytes=0usize;
        for(_,bytes)in inputs{
            input_bytes=input_bytes.checked_add(bytes.len()).ok_or(Error::Budget)?;
            reserved=reserved.checked_add(upper_for(bytes)?).ok_or(Error::Budget)?;
            if input_bytes>self.limits.max_input_bytes||reserved>self.limits.max_owned_payload_capacity{return Err(Error::Budget)}
        }
        let mut staged=Vec::new();staged.try_reserve_exact(inputs.len()).map_err(|_|Error::Allocation)?;
        let mut acks=Vec::new();acks.try_reserve_exact(inputs.len()).map_err(|_|Error::Allocation)?;
        let mut actual=old_payload;
        for &(key,bytes) in inputs{
            let decoded=codec::decode(bytes,self.builtins)?.into_section();
            if decoded.origin()!=origin(target,key){return Err(Error::Inputs)}
            let loaded=Loaded::new(key,decoded)?;
            let cap=loaded.capacity();if cap>upper_for(bytes)?{return Err(Error::Budget)}
            actual=actual.checked_add(cap).ok_or(Error::Budget)?;
            if actual>self.limits.max_owned_payload_capacity{return Err(Error::Budget)}
            staged.push(loaded);acks.push(LoadAck{window:plan.window(),request:plan.request(),key});
        }
        // Every incoming payload staged and validated, including non-body
        // far corners. No active payload changes before target body gate.
        let retained=self.resident.iter().filter(|x|target.contains(x.key)).count();
        if retained+staged.len()!=area{return Err(Error::Invariant)}
        if !self.body_clear(target,&staged,p){return Err(Error::BlockedPose)}
        let mut next=Vec::new();next.try_reserve_exact(area).map_err(|_|Error::Allocation)?;
        let metadata_peak=self.planner.capacity_bytes()+plan.capacity_bytes()+
            (self.resident.capacity()+staged.capacity()+next.capacity())*size_of::<Loaded>()+
            acks.capacity()*size_of::<LoadAck>();
        // Existing metadata planner commit is itself atomic on failure.
        // Every subsequent operation has preallocated capacity and no
        // fallible semantic check. Drop outgoing, move retained and staged.
        self.planner.commit(plan,&acks)?;
        for e in std::mem::take(&mut self.resident){if target.contains(e.key){next.push(e)}}
        next.extend(staged);
        next.sort_unstable_by_key(|e|e.key);
        self.resident=next;self.frame=target;
        self.memory.resident_sections=self.resident.len();
        self.memory.resident_payload_capacity=self.resident.iter().map(Loaded::capacity).sum();
        self.memory.resident_metadata_capacity=self.planner.capacity_bytes()+self.resident.capacity()*size_of::<Loaded>();
        self.memory.max_success_reserved_payload=self.memory.max_success_reserved_payload.max(reserved);
        self.memory.max_success_staged_payload=self.memory.max_success_staged_payload.max(actual);
        self.memory.max_success_input_bytes=self.memory.max_success_input_bytes.max(input_bytes);
        self.memory.max_success_metadata_capacity=self.memory.max_success_metadata_capacity.max(metadata_peak);
        Ok(())
    }
}
impl PlayWorld for ImportWorld<'_>{
    type Material=();type Error=Error;
    fn occupied(&self,x:i32,y:i32,z:i32)->bool{self.access([x,y,z])!=Access::Air}
    fn collision_solid(&self,c:Cell)->bool{self.access(c)!=Access::Air}
    fn collision_wall(&self,p:Vec3)->bool{self.frame.wall(p)}
    fn ray_cell(&self,c:Cell)->CellKind{
        match self.access(c){Access::Air=>CellKind::KnownAir,Access::Solid(_)=>CellKind::KnownSolid,_=>CellKind::Barrier}
    }
    fn remove_block(&mut self,_:i32,_:i32,_:i32)->Result<bool,Error>{Err(Error::ReadOnly)}
    fn place_block(&mut self,_:i32,_:i32,_:i32,_:())->Result<bool,Error>{Err(Error::ReadOnly)}
}
#[derive(Clone,Copy,Debug)]
pub enum Move{KeepPose,Teleport(Vec3)}
pub struct Session<'a>{game:Game<ImportWorld<'a>>}
impl<'a> Session<'a>{
    pub fn load(builtins:&'a Builtins,center:Key,radius:u8,layer:i32,limits:Limits,inputs:&[(Key,&[u8])],p:Vec3)->Result<Self,Error>{
        let target=frame(center,radius,layer)?;let mut w=ImportWorld::new(builtins,target,radius,limits)?;
        w.activate(target,inputs,p)?;
        let game=Game::from_validated_pose(w,(),p).ok_or(Error::Invariant)?;
        Ok(Self{game})
    }
    pub fn move_window(&mut self,center:Key,mode:Move,inputs:&[(Key,&[u8])])->Result<(),Error>{
        let old=self.game.world.frame;let target=frame(center,self.game.world.radius,old.layer())?;
        let(p,teleport)=match mode{Move::KeepPose=>(old.rebase(self.game.position,target).map_err(|_|Error::Precision)?,false),Move::Teleport(p)=>(p,true)};
        self.game.world.activate(target,inputs,p)?;
        self.game.commit_validated_pose(p,teleport);Ok(())
    }
    /// Read-only user control. Only jump pulse (4) authorized; edit/unknown
    /// pulses reject before controller movement, camera change or state access.
    pub fn step(&mut self,dt:f32,strafe:f32,forward:f32,lx:f32,ly:f32,action:u32)->Result<(),Error>{
        if action&!4!=0{return Err(Error::ReadOnly)}
        self.game.step_shared(dt,strafe,forward,lx,ly,action).map(|_|())
    }
    pub fn frame(&self)->Frame{self.game.world.frame}
    pub fn pose(&self)->(Vec3,f32,f32,f32){(self.game.position,self.game.yaw,self.game.pitch,self.game.vertical_velocity())}
    pub fn global_position(&self)->[f64;3]{self.frame().global(self.game.position)}
    pub fn access(&self,c:Cell)->Access{self.game.world.access(c)}
    pub fn clear_body(&self)->bool{!controller::collides(&self.game.world,self.game.position)}
    pub fn view_projection(&self,aspect:f32)->[f32;16]{self.game.view_projection(aspect)}
    pub fn epoch(&self)->u64{self.game.world.planner.epoch()}
    pub fn memory(&self)->Memory{self.game.world.memory}
    pub fn view(&self,k:Key)->Option<(Stamp,&ImportedSection)>{
        let stamp=self.game.world.planner.entry(k)?.stamp;
        let v=find(&self.game.world.resident,k)?;Some((stamp,&v.section))
    }
}

/// Authored synthetic host fixtures only, no official world material.
pub mod fixtures;

#[cfg(test)]
mod window_tests{
    use super::*;
    use fixtures::{Scenario,inputs,refs,section,expected_access,expected_name};
    fn k(x:i32,z:i32)->Key{Key{x,z}}
    #[derive(Debug,PartialEq)]
    struct Snapshot{
        frame:Frame,pose:(Vec3,f32,f32,f32),epoch:u64,memory:Memory,
        cells:Vec<(Stamp,[u8;32],Vec<Vec<u8>>,Vec<u16>)>,
    }
    fn snap(s:&Session<'_>,r:i32)->Snapshot{
        let mut cells=Vec::new();let c=s.frame().center();
        for x in c.x-r..=c.x+r{for z in c.z-r..=c.z+r{
            let(stamp,p)=s.view(k(x,z)).unwrap();let keys=(0..p.palette_len()).map(|i|p.state(i as u16).unwrap().identity_key().to_vec()).collect();
            let packed=(0..CELLS).map(|i|p.local_index(i).unwrap()).collect();
            cells.push((stamp,p.section_fingerprint(),keys,packed));
        }}
        Snapshot{frame:s.frame(),pose:s.pose(),epoch:s.epoch(),memory:s.memory(),cells}
    }
    fn check_all(s:&Session<'_>,r:i32,scenario:Scenario){
        let center=s.frame().center();let anchor=s.frame().anchor();
        for x in center.x-r..=center.x+r{for z in center.z-r..=center.z+r{
            let(_,v)=s.view(k(x,z)).unwrap();
            for i in 0..CELLS{
                let gx=x*16+(i%16)as i32;let y=(i/256)as i32;let gz=z*16+((i/16)%16)as i32;
                let(name,props)=expected_name(gx,y,gz,scenario);
                let state=v.at(i).unwrap();
                assert_eq!(state.name(),name);assert!(state.properties().eq(props.iter().copied()));
                assert_eq!(s.access([gx-anchor[0],y,gz-anchor[2]]),expected_access(gx,y,gz,scenario));
            }
        }}
    }
    fn initial(b:&Builtins,limits:Limits)->Session<'_>{
        let center=k(-1,0);let data=inputs(b,None,center,1,0,Scenario::Route,false).unwrap();
        Session::load(b,center,1,0,limits,&refs(&data),[15.5,1.01,0.5]).unwrap()
    }

    #[test]fn signed_seam_exact_identity_and_original_barriers(){
        let b=Builtins::new().unwrap();let mut s=initial(&b,Limits::bounded(1).unwrap());
        check_all(&s,1,Scenario::Route);let start=s.global_position();assert_eq!(start[0],-0.5);
        for _ in 0..4{s.step(0.1,1.,0.,0.,0.,0).unwrap();assert!(s.clear_body());}
        assert!(s.global_position()[0]>0.5);
        let before=s.global_position();let overlap=s.view(k(0,0)).unwrap().0;
        let d=inputs(&b,Some(k(-1,0)),k(0,0),1,0,Scenario::Route,true).unwrap();assert_eq!(d.len(),3);
        s.move_window(k(0,0),Move::KeepPose,&refs(&d)).unwrap();assert_eq!(s.global_position(),before);assert_eq!(s.view(k(0,0)).unwrap().0,overlap);assert!(s.view(k(-2,0)).is_none());
        check_all(&s,1,Scenario::Route);
        // All five unsupported variants are canonical retained identities,
        // not air or an approved cube (including builtin minecraft:air).
        assert_eq!(s.access([3,2,0]),Access::Unsupported);
        assert_eq!(s.access([6,2,2]),Access::Solid(7));
        for x in 7..=10{assert_eq!(s.access([x,2,2]),Access::Unsupported);}
        let v=s.view(k(0,0)).unwrap().1;
        assert!(matches!(v.at(2*256+3).unwrap().mapping(),Mapping::ExactBuiltin(id)if id.raw()==0));
        for _ in 0..30{s.step(0.1,1.,0.,0.,0.,0).unwrap();assert!(s.clear_body());}
        assert!(s.global_position()[0]<2.711&&s.global_position()[0]>2.6);
        assert_eq!(s.access([0,-1,0]),Access::Outside);
        assert_eq!(s.game.world.ray_cell([3,2,0]),CellKind::Barrier);
        assert_eq!(s.game.world.ray_cell([0,16,0]),CellKind::Barrier);
        assert!(s.view_projection(1.7).iter().all(|x|x.is_finite()));
        // Actual original DDA: a known solid behind unknown cannot be hit.
        // Direct internal controller pulse is read-only; public pulse gates
        // earlier. Camera eye y≈2.63, x≈2.71, +X toward barrier x3.
        assert_eq!(s.game.step_shared(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,1),Ok(false));
        s.move_window(k(0,0),Move::Teleport([2.5,1.01,1.5]),&[]).unwrap();
        assert_eq!(s.game.step_shared(0.,0.,0.,0.,0.,1),Err(Error::ReadOnly)); // known solid, no barrier in z1 lane
        let immutable=snap(&s,1);assert_eq!(s.step(0.1,1.,0.,1.,0.,1),Err(Error::ReadOnly));
        assert_eq!(s.step(0.1,1.,0.,1.,0.,8),Err(Error::ReadOnly));assert_eq!(snap(&s,1),immutable);
    }

    #[test]fn late_stage_failures_and_blocked_pose_are_atomic(){
        let b=Builtins::new().unwrap();let mut s=initial(&b,Limits::bounded(1).unwrap());
        let old=snap(&s,1);let target=k(8,-9);
        let valid=inputs(&b,Some(k(-1,0)),target,1,0,Scenario::Floor,true).unwrap();assert_eq!(valid.len(),9);
        let p=[8.,1.01,8.];
        // Final non-body far payload after eight successful decoded stages.
        let mut bad=valid.clone();let last=bad.last_mut().unwrap();let end=last.1.len()-1;last.1[end]^=1;
        assert_eq!(s.move_window(target,Move::Teleport(p),&refs(&bad)),Err(Error::Codec(codec::Error::Checksum)));assert_eq!(snap(&s,1),old);
        let mut wrong=valid.clone();let last=wrong.last_mut().unwrap();last.1=section(&b,k(99,99),0,Scenario::Floor,true).unwrap();
        assert_eq!(s.move_window(target,Move::Teleport(p),&refs(&wrong)),Err(Error::Inputs));assert_eq!(snap(&s,1),old);
        let mut repeated=valid.clone();repeated[8].0=repeated[7].0;
        assert_eq!(s.move_window(target,Move::Teleport(p),&refs(&repeated)),Err(Error::Inputs));assert_eq!(snap(&s,1),old);
        assert_eq!(s.move_window(target,Move::Teleport(p),&refs(&valid[..8])),Err(Error::Inputs));assert_eq!(snap(&s,1),old);
        let mut extra=valid.clone();extra.push((k(10,-9),section(&b,k(10,-9),0,Scenario::Floor,false).unwrap()));
        assert_eq!(s.move_window(target,Move::Teleport(p),&refs(&extra)),Err(Error::Inputs));assert_eq!(snap(&s,1),old);
        let mut foreign=valid.clone();foreign[8].1=section(&b,foreign[8].0,1,Scenario::Floor,false).unwrap();
        assert_eq!(s.move_window(target,Move::Teleport(p),&refs(&foreign)),Err(Error::Inputs));assert_eq!(snap(&s,1),old);
        let mut blocked=valid.clone();let at=blocked.iter().position(|v|v.0==target).unwrap();blocked[at].1=section(&b,target,0,Scenario::AllBarrier,false).unwrap();
        assert_eq!(s.move_window(target,Move::Teleport(p),&refs(&blocked)),Err(Error::BlockedPose));assert_eq!(snap(&s,1),old);
        assert_eq!(s.move_window(target,Move::Teleport([f32::NAN,1.,8.]),&refs(&valid)),Err(Error::BlockedPose));assert_eq!(snap(&s,1),old);
        assert!(s.move_window(target,Move::KeepPose,&refs(&valid)).is_err());assert_eq!(snap(&s,1),old);
        // Fresh valid retry proves no stale pending stage survived.
        s.move_window(target,Move::Teleport(p),&refs(&valid)).unwrap();assert!(s.clear_body());assert_eq!(s.frame().center(),target);assert_eq!(s.memory().resident_sections,9);
        assert!(s.view(k(-1,0)).is_none());check_all(&s,1,Scenario::Floor);
        // Exact full extent near global 30m boundaries with local short pose.
        let far=k(-1_874_999,1_874_998);let d=inputs(&b,Some(target),far,1,0,Scenario::Floor,false).unwrap();
        s.move_window(far,Move::Teleport(p),&refs(&d)).unwrap();assert!(s.clear_body());check_all(&s,1,Scenario::Floor);
        let previous=snap(&s,1);assert_eq!(s.move_window(k(1_874_999,0),Move::Teleport(p),&[]),Err(Error::Bounds));assert_eq!(snap(&s,1),previous);
        assert_eq!(s.move_window(k(i32::MIN,0),Move::Teleport(p),&[]),Err(Error::Bounds));assert_eq!(snap(&s,1),previous);
    }
    #[test]fn budget_bounds_and_original_identity_is_not_builtin_mapping(){
        let b=Builtins::new().unwrap();let c=k(-1,0);
        let allow=Limits::bounded(1).unwrap();let d=inputs(&b,None,c,1,0,Scenario::Route,false).unwrap();let p=[15.5,1.01,0.5];
        assert!(matches!(Session::load(&b,c,1,0,Limits{max_input_bytes:1,..allow},&refs(&d),p),Err(Error::Budget)));
        let bound=d.iter().map(|(_,v)|upper_for(v).unwrap()).sum::<usize>();
        let limits=Limits{max_owned_sections:9,max_owned_payload_capacity:bound,..allow};
        let mut s=Session::load(&b,c,1,0,limits,&refs(&d),p).unwrap();
        let before=snap(&s,1);let target=k(6,6);let d2=inputs(&b,Some(c),target,1,0,Scenario::Floor,false).unwrap();
        assert_eq!(s.move_window(target,Move::Teleport([8.,1.01,8.]),&refs(&d2)),Err(Error::Budget));assert_eq!(snap(&s,1),before);
        let mut s=Session::load(&b,c,1,0,Limits{max_owned_payload_capacity:bound,..allow},&refs(&d),p).unwrap();
        let before=snap(&s,1);assert_eq!(s.move_window(target,Move::Teleport([8.,1.01,8.]),&refs(&d2)),Err(Error::Budget));assert_eq!(snap(&s,1),before);
        let mut counts=Classification::default();
        for x in -2..=0{for z in -1..=1{counts.add(inspect(s.view(k(x,z)).unwrap().1));}}
        assert_eq!(counts.approved_air_cells+counts.approved_solid_cells+counts.policy_barrier_cells,9*CELLS);
        assert!(counts.exact_builtin_cells>0);
        // Original demo approved air is not a registry-v2 builtin. Exact
        // policy acceptance is independent of storage mapping metadata.
        let section=s.view(k(-1,0)).unwrap().1;let air=section.at(256).unwrap();
        assert_eq!(air.mapping(),Mapping::Unsupported);assert_eq!(classify(air),Access::Air);
        let invalid=inputs(&b,None,c,1,0,Scenario::AllBarrier,false).unwrap();
        assert!(matches!(Session::load(&b,c,1,0,allow,&refs(&invalid),p),Err(Error::BlockedPose)));
    }
}
