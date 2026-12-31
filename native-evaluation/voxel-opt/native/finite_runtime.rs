// SPDX-License-Identifier: Apache-2.0
//! One opt-in finite original demo slot. No VXL/VXS conversion or arbitrary
//! package input; same Game and existing float renderer. Android path from
//! trusted Context.filesDir only, separate fixed 0700 parent.
use crate::{finite::{self,FiniteGame,Step,AMBER,SLATE},pair_store::{self,PairStore,Status},world::Vertex,typed_runtime};
use std::{ffi::{c_char,c_int,CStr},fs::{File,OpenOptions},io,os::{fd::{AsRawFd,FromRawFd},unix::{fs::{OpenOptionsExt,MetadataExt},ffi::OsStrExt}},path::{Path,PathBuf,Component}};
#[allow(dead_code)]#[path="../../finite-mesh-study/candidate.rs"]mod finite_mesh_fast;
pub const SLOT:i32=4;
const PAIR_SLOT:u8=1;
const PARENT:&CStr=c"finite-demo-private-v1";
#[cfg(target_arch="x86_64")]const DIR:c_int=0o200000;
#[cfg(target_arch="x86_64")]const NOFOLLOW:c_int=0o400000;
#[cfg(target_arch="aarch64")]const DIR:c_int=0o40000;
#[cfg(target_arch="aarch64")]const NOFOLLOW:c_int=0o100000;
const NONBLOCK:c_int=0o4000;const CLOEXEC:c_int=0o2000000;
unsafe extern "C"{
    fn mkdirat(fd:c_int,path:*const c_char,mode:u32)->c_int;
    fn openat(fd:c_int,path:*const c_char,flags:c_int,...)->c_int;
    fn geteuid()->u32;fn getegid()->u32;
}
pub const INCOMPATIBLE:i32=11;pub const INDETERMINATE:i32=12;pub const INSUFFICIENT:i32=13;pub const NEEDS_REOPEN:i32=14;
type R<T>=Result<T,i32>;
fn open_store(path:&Path)->R<PairStore>{
    use typed_runtime::{BAD_ARG,IO};
    if !path.is_absolute()||path.as_os_str().as_bytes().len()>4096||path.components().any(|c|matches!(c,Component::ParentDir)){return Err(BAD_ARG)}
    let root=OpenOptions::new().read(true).custom_flags(DIR|NOFOLLOW|NONBLOCK|CLOEXEC).open(path).map_err(|_|IO)?;
    let m=root.metadata().map_err(|_|IO)?;
    // Framework filesDir is commonly 0771; own uid/gid allowed, never
    // world-writable. Strict private child checked independently.
    if !m.is_dir()||m.uid()!=unsafe{geteuid()}||m.gid()!=unsafe{getegid()}||m.mode()&0o002!=0{return Err(IO)}
    if unsafe{mkdirat(root.as_raw_fd(),PARENT.as_ptr(),0o700)}!=0&&io::Error::last_os_error().kind()!=io::ErrorKind::AlreadyExists{return Err(IO)}
    let fd=unsafe{openat(root.as_raw_fd(),PARENT.as_ptr(),DIR|NOFOLLOW|NONBLOCK|CLOEXEC)};
    if fd<0{return Err(IO)}
    let parent=unsafe{File::from_raw_fd(fd)};
    let m=parent.metadata().map_err(|_|IO)?;
    if !m.is_dir()||m.uid()!=unsafe{geteuid()}||m.gid()!=unsafe{getegid()}||m.mode()&0o777!=0o700{return Err(IO)}
    root.sync_all().map_err(|_|IO)?;
    PairStore::open_parent(parent).map_err(store_error)
}
fn store_error(e:pair_store::Error)->i32{
    use typed_runtime::*;use pair_store::{Error as E,Invalid};
    match e{
        E::Slot=>BAD_ARG,E::Directory|E::Io(..)=>IO,E::Busy=>BUSY,E::Conflict=>DIRTY,E::Generation=>CORRUPT,
        E::NotReady(Status::Empty)=>MISSING,E::NotReady(Status::Ready)=>OCCUPIED,
        E::NotReady(Status::RecoveryRequired)=>RECOVERY,E::NotReady(Status::Unavailable)=>IO,
        E::NotReady(Status::Incompatible)=>INCOMPATIBLE,E::NotReady(Status::Corrupt)=>CORRUPT,
        E::InvalidBytes(_)=>CORRUPT,
        E::InvalidEntry(_,Invalid::Type|Invalid::Ownership|Invalid::Links|Invalid::Io(_))=>IO,
        E::InvalidEntry(_,_)=>CORRUPT,E::Indeterminate(..)=>INDETERMINATE,
    }
}
fn error(e:finite::Error)->i32{
    use typed_runtime::*;use finite::Error as E;
    match e{
        E::Store(s)=>store_error(s),E::Dirty=>DIRTY,E::NeedsReopen=>NEEDS_REOPEN,E::Selection=>BAD_ARG,
        E::InvalidDemoStock=>INCOMPATIBLE,
        E::Inventory(crate::crafting::Error::Insufficient)|E::Pair(crate::pair::Error::Inventory(crate::crafting::Error::Insufficient))=>INSUFFICIENT,
        E::Pair(crate::pair::Error::PackMismatch|crate::pair::Error::PolicyMismatch|crate::pair::Error::RegistryMismatch)=>INCOMPATIBLE,
        E::Pair(_)|E::World(_)|E::Inventory(_)=>CORRUPT,E::Manifest(_)=>INTERNAL,
    }
}
pub fn status(path:&Path)->i32{
    let Ok(p)=finite::demo_pack()else{return 4};let Ok(c)=finite::demo_catalog(&p)else{return 4};
    let store=match open_store(path){Ok(v)=>v,Err(typed_runtime::BUSY)=>return 7,Err(_)=>return 4};
    match store.status(PAIR_SLOT,&p,&c){
        Ok(Status::Empty)=>0,
        Ok(Status::Ready)=>match finite::validate_ready(&store,PAIR_SLOT){Ok(())=>1,Err(finite::Error::InvalidDemoStock)=>5,Err(e)=>match error(e){INCOMPATIBLE=>5,typed_runtime::IO=>4,_=>3}},
        Ok(Status::RecoveryRequired)=>2,Ok(Status::Corrupt)=>3,Ok(Status::Unavailable)|Err(_)=>4,Ok(Status::Incompatible)=>5,
    }
}
pub fn create(path:&Path,seed:u32)->R<()>{
    let store=open_store(path)?;
    FiniteGame::create_demo(store,PAIR_SLOT,seed).map(drop).map_err(error)
}
pub struct Active{
    game:FiniteGame,path:PathBuf,last:i32,
    // Only one table per explicitly active fixed finite policy. No extra mesh.
    face_table:Option<finite_mesh_fast::FaceTable<9>>,
}
impl Active{
    pub fn load(path:&Path)->R<Self>{
        let store=open_store(path)?;let game=FiniteGame::reopen_demo(store,PAIR_SLOT).map_err(error)?;
        let face_table=finite_mesh_fast::FaceTable::<9>::new(game.session().world()).map_err(|e|error(finite::Error::World(e)))?;
        Ok(Self{game,path:path.to_owned(),last:0,face_table})
    }
    pub fn same_path(&self,path:&Path)->bool{self.path==path}
    pub fn dirty(&self)->bool{self.game.dirty()}
    pub fn step(&mut self,dt:f32,s:f32,f:f32,x:f32,y:f32,actions:u32)->R<()>{
        // Gameplay action errors are nonfatal frames; mesh/GL errors remain
        // independently fatal. Expected no-stock or blocked reported by info.
        // Only an action pulse changes the sticky report marker.
        let pulse=actions&3!=0;
        match self.game.step(dt,s,f,x,y,actions&7){
            Ok(v)=>{if pulse{self.last=match v{Step::Unchanged=>0,Step::Changed=>1,Step::NoStock=>2}}Ok(())}
            Err(finite::Error::NeedsReopen)=>{if pulse{self.last=3}Ok(())}
            Err(_)=>{if pulse{self.last=3}Ok(())}
        }
    }
    pub fn info(&self)->R<[i32;6]>{
        let s=self.game.total(SLATE).map_err(error)? as i32;let a=self.game.total(AMBER).map_err(error)? as i32;
        Ok([s,a,i32::from(self.game.selection()),i32::from(self.game.dirty()),i32::from(self.game.needs_reopen()),self.last])
    }
    pub fn select(&mut self,id:i32)->R<()>{
        let name=match id{1=>SLATE,2=>AMBER,_=>return Err(typed_runtime::BAD_ARG)};
        self.game.select(name).map_err(error)?;self.last=0;Ok(())
    }
    pub fn craft(&mut self)->R<()>{
        match self.game.craft_amber(){Ok(_)=>{self.last=1;Ok(())},Err(e)=>{let r=error(e);self.last=if r==INSUFFICIENT{2}else{3};Err(r)}}
    }
    pub fn save(&mut self)->R<()>{self.game.save().map(drop).map_err(error)}
    pub fn reload(&mut self,confirmed:bool)->R<()>{
        // FiniteGame::reload validates the same immutable demo pack/catalog;
        // the existing table remains exact. Actual next mesh checks policy
        // identity again, and the caller invalidates the prior mesh revision.
        self.game.reload(confirmed).map_err(error)?;self.last=0;Ok(())
    }
    pub fn revision(&self)->u64{self.game.session().world().revision()}
    pub fn view_projection(&self,aspect:f32)->[f32;16]{self.game.view_projection(aspect)}
    pub fn mesh(&self,out:&mut Vec<Vertex>)->R<()>{
        let world=self.game.session().world();
        if let Some(table)=self.face_table.as_ref(){
            if table.build(world,out).map_err(|e|error(finite::Error::World(e)))?{return Ok(())}
        }
        typed_runtime::mesh_world_reference(world,out)
    }
}
