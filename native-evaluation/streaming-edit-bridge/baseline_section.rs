// Benchmark-only exact original world adapter + ray-only forwarding method.
// SPDX-License-Identifier: Apache-2.0
//! One bounded signed-section world adapter; same generic Game controller.
//! No raw mutable payload, hidden loading/edit/teleport or external I/O.
use std::cell::Cell as LocalCell;
use crate::{controller::{self,Game,PlayWorld,CellKind,Cell,Vec3,RADIUS,BODY},owner::{self,Owner,Registry,Key,Stamp,Entry,Limits,Format,Section,CELLS,HOT_BYTES,codec::{ColdSection,DecodePath,MAX_BYTES,registry::EXTENSION_START},residency::{MAX_COORD,MAX_RADIUS}}};
pub const ORIGINAL:[&str;8]=[
    "opencore:air","opencore:green_surface","opencore:brown_fill","opencore:gray_rock",
    "opencore:pale_grit","opencore:brown_column","opencore:green_canopy","native_demo:amber_tile\tfinish=matte",
];
pub const UNSUPPORTED:&str="opencore:unsupported_shape"; // synthetic known storage, not playable
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Access{Air,Solid,Missing,Unsupported,Outside}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{
    Coordinate,Precision,BlockedPose,Dirty,Inputs,Budget,Material,NotAir,NotSolid,Missing,Invariant,
    Owner(owner::Error),Registry(owner::codec::registry::Error),Codec(owner::codec::Error),
}
impl From<owner::Error> for Error{fn from(v:owner::Error)->Self{Self::Owner(v)}}
impl From<owner::codec::registry::Error> for Error{fn from(v:owner::codec::registry::Error)->Self{Self::Registry(v)}}
impl From<owner::codec::Error> for Error{fn from(v:owner::codec::Error)->Self{Self::Codec(v)}}
type R<T>=Result<T,Error>;

/// Explicit approved original policy, not a Minecraft state mapping, and
/// never assume numeric raw ID zero means air. Unsupported known registry
/// data remains present but is a blocking/non-editable cell.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Material{policy:[u8;32],raw:u16,id:u8}
struct CubePolicy{fingerprint:[u8;32],ids:[u16;8],solid_mask:u64}
impl CubePolicy{
    fn new(reg:&Registry)->R<Self>{
        let mut ids=[0;8];let mut solid_mask=0;
        for(i,line)in ORIGINAL.iter().enumerate(){
            let id=reg.parse_line(line)?;let raw=id.raw();
            if raw<EXTENSION_START||reg.canonical(id)!=Some(*line){return Err(Error::Material)}
            let bit=usize::from(raw-EXTENSION_START);
            if bit>=64||ids[..i].contains(&raw){return Err(Error::Material)}
            ids[i]=raw;if i>0{solid_mask|=1u64<<bit;}
        }
        Ok(Self{fingerprint:reg.fingerprint(),ids,solid_mask})
    }
    #[inline]fn classify(&self,raw:u16)->Access{
        if raw==self.ids[0]{return Access::Air}
        if let Some(bit)=raw.checked_sub(EXTENSION_START){
            if bit<64&&self.solid_mask&(1u64<<bit)!=0{return Access::Solid}
        }
        Access::Unsupported
    }
    fn select(&self,id:i32)->R<Material>{
        if !(1..=7).contains(&id){return Err(Error::Material)}
        Ok(Material{policy:self.fingerprint,raw:self.ids[id as usize],id:id as u8})
    }
    fn line(&self,material:Material)->R<&'static str>{
        if material.policy!=self.fingerprint||!(1..=7).contains(&material.id)||
           self.ids[material.id as usize]!=material.raw{return Err(Error::Material)}
        Ok(ORIGINAL[material.id as usize])
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Frame{
    center:Key,radius:u8,layer:i32,anchor:[i32;3],
}
impl Frame{
    pub fn new(center:Key,radius:u8,layer:i32)->R<Self>{
        if radius>MAX_RADIUS||!(-MAX_COORD..=MAX_COORD).contains(&layer){return Err(Error::Coordinate)}
        let bound=MAX_COORD-i32::from(radius);
        if !(-bound..=bound).contains(&center.x)||!(-bound..=bound).contains(&center.z){return Err(Error::Coordinate)}
        Ok(Self{center,radius,layer,anchor:[center.x.checked_mul(16).ok_or(Error::Coordinate)?,layer.checked_mul(16).ok_or(Error::Coordinate)?,center.z.checked_mul(16).ok_or(Error::Coordinate)?]})
    }
    pub fn anchor(self)->[i32;3]{self.anchor}
    pub fn center(self)->Key{self.center}
    pub fn layer(self)->i32{self.layer}
    fn min(self)->i32{-16*i32::from(self.radius)}
    fn max(self)->i32{16*(i32::from(self.radius)+1)}
    fn area(self)->usize{(usize::from(self.radius)*2+1).pow(2)}
    pub fn contains(self,key:Key)->bool{
        let r=i32::from(self.radius);
        (self.center.x-r..=self.center.x+r).contains(&key.x)&&(self.center.z-r..=self.center.z+r).contains(&key.z)
    }
    /// Local signed integer cell → exact global section key and y,z,x
    /// index. Euclidean floor division is essential west/north of zero.
    #[inline]pub fn locate(self,c:Cell)->Option<(Key,usize)>{
        let (min,max)=(self.min(),self.max());
        if c[0]<min||c[0]>=max||c[2]<min||c[2]>=max||!(0..16).contains(&c[1]){return None}
        let x=self.anchor[0].checked_add(c[0])?;let z=self.anchor[2].checked_add(c[2])?;
        let key=Key{x:x.div_euclid(16),z:z.div_euclid(16)};
        let index=(x.rem_euclid(16)+16*z.rem_euclid(16)+256*c[1])as usize;
        Some((key,index))
    }
    #[inline]pub fn wall(self,p:Vec3)->bool{
        // The current owner has exactly ONE loaded Y layer. No imaginary
        // sky above or air below it: body stays within known layer. Keep
        // local coordinates short to retain subvoxel f32 precision.
        if !p.iter().all(|v|v.is_finite()){return true}
        let min=self.min()as f32+RADIUS;let max=self.max()as f32-RADIUS;
        p[0]<min||p[0]>max||p[2]<min||p[2]>max||p[1]<0.||p[1]>16.-BODY
    }
    pub fn global(self,p:Vec3)->[f64;3]{
        std::array::from_fn(|i|f64::from(self.anchor[i])+f64::from(p[i]))
    }
    /// No hidden position drift. If translating to a new local f32 anchor
    /// would lose even one fraction bit, refuse before staging/commit.
    pub fn rebase(self,p:Vec3,target:Frame)->R<Vec3>{
        if self.layer!=target.layer||!p.iter().all(|x|x.is_finite()){return Err(Error::Coordinate)}
        let mut out=p;
        for i in [0,2]{
            let delta=(i64::from(self.anchor[i])-i64::from(target.anchor[i]))as f64;
            let exact=f64::from(p[i])+delta;
            out[i]=exact as f32;
            // Reverse equality also catches tiny source fractions lost even
            // in the intermediate f64 sum (e.g. subnormal near zero).
            if f64::from(out[i])!=exact||f64::from(out[i])-delta!=f64::from(p[i]){return Err(Error::Precision)}

        }
        Ok(out)
    }
}
// Optional isolated experiment. Direct path is a zero-sized specialization.
// Entry keys are complete signed local integer cells, never raw pointers.
pub trait LookupCache {
    fn new()->Self;
    fn lookup(&self,epoch:u64,c:Cell,miss:impl FnOnce()->Access)->Access;
    fn invalidate(&self);
}
pub struct NoCache;
impl LookupCache for NoCache{
    #[inline]fn new()->Self{Self}
    #[inline]fn lookup(&self,_:u64,_:Cell,miss:impl FnOnce()->Access)->Access{miss()}
    #[inline]fn invalidate(&self){}
}
#[derive(Clone,Copy)]struct CacheEntry{key:Cell,value:Access,valid:bool}
const INVALID:CacheEntry=CacheEntry{key:[0;3],value:Access::Missing,valid:false};
pub struct CellCache16{epoch:LocalCell<Option<u64>>,entries:[LocalCell<CacheEntry>;16]}
impl LookupCache for CellCache16{
    fn new()->Self{Self{epoch:LocalCell::new(None),entries:std::array::from_fn(|_|LocalCell::new(INVALID))}}
    #[inline]fn lookup(&self,epoch:u64,c:Cell,miss:impl FnOnce()->Access)->Access{
        if self.epoch.get()!=Some(epoch){
            for e in &self.entries{e.set(INVALID);}
            self.epoch.set(Some(epoch));
        }
        let h=(c[0]as u32).wrapping_mul(0x9e37_79b1)^(c[1]as u32).wrapping_mul(0x85eb_ca6b)^(c[2]as u32).wrapping_mul(0xc2b2_ae35);
        let slot=&self.entries[((h^(h>>16))&15)as usize];
        let e=slot.get();
        if e.valid&&e.key==c{return e.value}
        let value=miss();slot.set(CacheEntry{key:c,value,valid:true});value
    }
    #[inline]fn invalidate(&self){self.epoch.set(None);}
}
pub struct SectionWorld<'r,const STRIPS:bool,C:LookupCache=NoCache>{
    registry:&'r Registry,
    owner:Owner<'r,STRIPS>,
    policy:CubePolicy,
    frame:Frame,
    cache:C,
    // External transient pose-preflight scratch (owner itself meters codec
    // staging). Track its conservative bytes separately, not double-count
    // simultaneous allocation when no scratch is present.
    peak_preflight_bytes:usize,
}
impl<'r,const STRIPS:bool,C:LookupCache> SectionWorld<'r,STRIPS,C>{
    fn new(registry:&'r Registry,frame:Frame,limits:Limits)->R<Self>{
        let policy=CubePolicy::new(registry)?;
        let owner=Owner::new(registry,frame.radius,frame.layer,limits)?;
        Ok(Self{registry,owner,policy,frame,cache:C::new(),peak_preflight_bytes:0})
    }
    #[inline]pub fn access(&self,c:Cell)->Access{
        self.cache.lookup(self.owner.epoch(),c,||self.access_direct(c))
    }
    #[inline]fn access_direct(&self,c:Cell)->Access{
        let Some((key,index))=self.frame.locate(c)else{return Access::Outside};
        let Some(cells)=self.owner.view_cells(key)else{return Access::Missing};
        // Registry+owner+policy constructed together, immutable fingerprint.
        // Owner fast read still checks exact signed hot key. Stamped mutation
        // is unchanged. Never infer air from raw0.
        self.policy.classify(cells[index])
    }
    fn set(&mut self,c:Cell,expected:Access,line:&str)->R<bool>{
        let Some((key,index))=self.frame.locate(c)else{return Err(Error::Missing)};
        let Some(v)=self.owner.view(key)else{return Err(Error::Missing)};
        let actual=self.policy.classify(v.cells[index]);
        if actual!=expected{return Err(if expected==Access::Air{Error::NotAir}else{Error::NotSolid})}
        let stamp=v.stamp;
        let after=self.owner.edit_line(stamp,index,line)?;
        if stamp!=after{self.cache.invalidate();}
        Ok(stamp!=after)
    }
    fn all_clean(&self)->R<()>{
        if self.owner.center().is_none(){return Ok(())}
        let c=self.frame.center;let r=i32::from(self.frame.radius);
        for x in c.x-r..=c.x+r{for z in c.z-r..=c.z+r{
            let e=self.owner.entry(Key{x,z}).ok_or(Error::Invariant)?;
            if e.dirty{return Err(Error::Dirty)}
        }}
        Ok(())
    }
    fn pose_budget(&mut self,format:Format)->R<()>{
        let m=self.owner.memory();
        let (extra_n,extra)=match format{Format::Mcs2=>(1,HOT_BYTES),Format::Mcc1=>(2,HOT_BYTES+MAX_BYTES)};
        let bytes=m.resident_payload_bytes.checked_add(m.staged_payload_bytes).and_then(|v|v.checked_add(extra)).ok_or(Error::Budget)?;
        let count=m.resident_count.checked_add(m.staged_count).and_then(|v|v.checked_add(extra_n)).ok_or(Error::Budget)?;
        if count>m.limits.max_owned_payloads||bytes>m.limits.max_owned_payload_bytes{return Err(Error::Budget)}
        self.peak_preflight_bytes=self.peak_preflight_bytes.max(bytes);Ok(())
    }
    fn prospective_raw(&mut self,target:Frame,key:Key,index:usize,format:Format,inputs:&[(Key,&[u8])])->R<u16>{
        if !target.contains(key)||index>=CELLS{return Err(Error::Coordinate)}
        if let Some(v)=self.owner.view(key){return Ok(v.cells[index])}
        let i=inputs.binary_search_by_key(&key,|p|p.0).map_err(|_|Error::Inputs)?;
        let bytes=inputs[i].1;
        let expected=[key.x*16,target.anchor[1],key.z*16];
        self.pose_budget(format)?;
        let raw=match format{
            Format::Mcs2=>{
                let s=Section::load(bytes,self.registry)?;
                if s.origin()!=expected||s.backing_bytes()!=HOT_BYTES{return Err(Error::Inputs)}
                s.cells()[index].raw()
            }
            Format::Mcc1=>{
                let cold=ColdSection::parse(self.registry,bytes)?;
                if cold.origin()!=expected{return Err(Error::Inputs)}
                let mut scratch=[0u16;CELLS];cold.decode_into(self.registry,&mut scratch,DecodePath::Adaptive)?;
                scratch[index]
            }
        };
        Ok(raw)
    }
    fn validate_inputs(target:Frame,format:Format,inputs:&[(Key,&[u8])])->R<()>{
        if inputs.len()>target.area()||inputs.windows(2).any(|w|w[0].0>=w[1].0){return Err(Error::Inputs)}
        for(k,b)in inputs{
            if !target.contains(*k){return Err(Error::Inputs)}
            match format{
                Format::Mcs2 if b.len()!=owner::codec::registry::SECTION_BYTES=>return Err(Error::Inputs),
                Format::Mcc1 if b.len()<owner::codec::HEADER+4||b.len()>MAX_BYTES=>return Err(Error::Inputs),
                _=>{}
            }
        }Ok(())
    }
    /// Same exact body interval math as Game::collides; classify the body in
    /// the prospective target. Incoming data is borrowed immutable and
    /// revalidated by Owner::stage before commit. At most 12 small-cell
    /// probes; one temporary codec representation at a time.
    fn preflight_pose(&mut self,target:Frame,p:Vec3,format:Format,inputs:&[(Key,&[u8])])->R<()>{
        if target.wall(p){return Err(Error::BlockedPose)}
        let(min,max)=controller::body_cells(p);
        for x in min[0]..=max[0]{for y in min[1]..=max[1]{for z in min[2]..=max[2]{
            let(key,index)=target.locate([x,y,z]).ok_or(Error::BlockedPose)?;
            let raw=self.prospective_raw(target,key,index,format,inputs)?;
            if self.policy.classify(raw)!=Access::Air{return Err(Error::BlockedPose)}
        }}}
        Ok(())
    }
    fn commit_window(&mut self,target:Frame,format:Format,inputs:&[(Key,&[u8])])->R<()>{
        let req=self.owner.begin_move(target.center,format)?;
        let actual=self.owner.incoming(req)?;
        if actual.len()!=inputs.len()||!actual.iter().zip(inputs).all(|(a,b)|*a==b.0){
            self.owner.cancel(req)?;return Err(Error::Inputs)
        }
        for &(key,bytes)in inputs{
            if let Err(e)=self.owner.stage(req,key,bytes){let _=self.owner.cancel(req);return Err(e.into())}
        }
        if let Err(e)=self.owner.commit(req){
            if self.owner.pending_request()==Some(req){let _=self.owner.cancel(req);}
            return Err(e.into())
        }
        self.frame=target;self.cache.invalidate();Ok(())
    }
}
impl<const STRIPS:bool,C:LookupCache> PlayWorld for SectionWorld<'_,STRIPS,C>{
    type Material=Material;type Error=Error;
    #[inline]fn occupied(&self,x:i32,y:i32,z:i32)->bool{self.access([x,y,z])!=Access::Air}
    #[inline]fn collision_solid(&self,c:Cell)->bool{self.access(c)!=Access::Air}
    #[inline]fn collision_wall(&self,p:Vec3)->bool{self.frame.wall(p)}
    #[inline]fn ray_cell(&self,c:Cell)->CellKind{
        match self.access(c){
            Access::Air=>CellKind::KnownAir,Access::Solid=>CellKind::KnownSolid,
            Access::Missing|Access::Unsupported|Access::Outside=>CellKind::Barrier,
        }
    }
    fn remove_block(&mut self,x:i32,y:i32,z:i32)->R<bool>{self.set([x,y,z],Access::Solid,ORIGINAL[0])}
    fn place_block(&mut self,x:i32,y:i32,z:i32,m:Material)->R<bool>{
        let line=self.policy.line(m)?;
        self.set([x,y,z],Access::Air,line)
    }
}
#[derive(Clone,Copy,Debug)]pub enum MoveMode{KeepPose,Teleport(Vec3)}
/// Single active controller and owner. No publicly mutable owner/pose; caller
/// chooses inputs and explicit validated switch, never an automatic move.
pub struct Session<'r,const STRIPS:bool,C:LookupCache=NoCache>{game:Game<SectionWorld<'r,STRIPS,C>>}
impl<'r,const STRIPS:bool,C:LookupCache> Session<'r,STRIPS,C>{
    pub fn load(registry:&'r Registry,target:Frame,limits:Limits,format:Format,inputs:&[(Key,&[u8])],p:Vec3)->R<Self>{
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
    }
    // Host benchmark only: same isolated exact ray-only controller gate,
    // original dense owner (no SWD1). Not a production behavior change.
    pub fn ray_only_for_bench(&mut self,action:u32)->R<bool>{self.game.apply_action(action)}
    pub fn select(&mut self,id:i32)->R<()>{
        let material=self.game.world.policy.select(id)?;
        self.game.set_validated_selection(material);Ok(())
    }
    pub fn move_window(&mut self,center:Key,mode:MoveMode,format:Format,inputs:&[(Key,&[u8])])->R<()>{
        let old=self.game.world.frame;
        let target=Frame::new(center,old.radius,old.layer)?;
        let (p,teleport)=match mode{MoveMode::KeepPose=>(old.rebase(self.game.position,target)?,false),MoveMode::Teleport(p)=>(p,true)};
        // Conservative first milestone: no dirty committed section even in
        // overlap when moving windows; explicit verified save ack required.
        self.game.world.all_clean()?;
        SectionWorld::<STRIPS,C>::validate_inputs(target,format,inputs)?;
        self.game.world.preflight_pose(target,p,format,inputs)?;
        self.game.world.commit_window(target,format,inputs)?;
        // No fallible operation after successful owner commit.
        self.game.commit_validated_pose(p,teleport);Ok(())
    }
    pub fn frame(&self)->Frame{self.game.world.frame}
    pub fn pose(&self)->(Vec3,f32,f32,f32){(self.game.position,self.game.yaw,self.game.pitch,self.game.vertical_velocity())}
    pub fn global_position(&self)->[f64;3]{self.frame().global(self.game.position)}
    pub fn view_projection(&self,aspect:f32)->[f32;16]{self.game.view_projection(aspect)}
    pub fn access(&self,c:Cell)->Access{self.game.world.access(c)}
    pub fn clear_body(&self)->bool{!controller::collides(&self.game.world,self.game.position)}
    pub fn entry(&self,key:Key)->Option<Entry>{self.game.world.owner.entry(key)}
    pub fn view(&self,key:Key)->Option<owner::View<'_>>{self.game.world.owner.view(key)}
    pub fn memory(&self)->owner::Memory{self.game.world.owner.memory()}
    pub fn preflight_peak_bytes(&self)->usize{self.game.world.peak_preflight_bytes}
    pub fn pin(&mut self,s:Stamp,pinned:bool)->R<()>{self.game.world.owner.set_pinned(s,pinned)?;self.game.world.cache.invalidate();Ok(())}
    pub fn snapshot(&mut self,s:Stamp)->R<ColdSection>{Ok(self.game.world.owner.snapshot(s)?)}
    /// External caller must actually persist and verify; this only checks
    /// exact readback. Test in-memory readback is not proof of file durability.
    pub fn acknowledge_verified(&mut self,s:Stamp,bytes:&[u8])->R<()>{self.game.world.owner.acknowledge_saved(s,bytes)?;self.game.world.cache.invalidate();Ok(())}
}
