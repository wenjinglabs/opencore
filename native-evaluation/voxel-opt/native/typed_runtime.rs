// SPDX-License-Identifier: Apache-2.0
//! One fixed original amber material in explicit creative typed world slots.
//! No generic mod execution/install, inventory, second engine or legacy writes.
use crate::{game::{Game,PlayWorld},slots::{self,Approval,BoundMaterial,Catalog,PlayableTypedWorld,TypedSlots},
    android_store::{self,AndroidStore,Ticket},store,world::{Vertex,WIDTH,HEIGHT,DEPTH}};
use std::path::Path;
#[path="../../typed-mesh-fast/candidate.rs"]mod typed_mesh_fast;
include!("../../unified-slot-game/faces.rs");
const DEMO:&str=include_str!("../../native-mod-manifest/samples/native-demo.nmod");
const AMBER:&str="native_demo:amber_tile\tfinish=matte";
pub const WRONG_THREAD:i32=2;
pub const BAD_ARG:i32=1;
pub const MISSING:i32=3;
pub const OCCUPIED:i32=4;
pub const RECOVERY:i32=5;
pub const CORRUPT:i32=6;
pub const BUSY:i32=7;
pub const DIRTY:i32=8;
pub const IO:i32=9;
pub const INTERNAL:i32=10;
type R<T>=Result<T,i32>;

fn slot_error(e:slots::Error)->i32{
    use slots::Error::*;
    match e{
        Slot|LegacySlot|Bounds=>BAD_ARG,Missing=>MISSING,Occupied=>OCCUPIED,
        Legacy(_)|PackMismatch|PolicyMismatch|RegistryMismatch|UnsupportedMaterial|
        NotBlockItem|UnknownCode|Length|Header|Checksum=>CORRUPT,
        Limit|Duplicate|RevisionLimit=>INTERNAL,
    }
}
fn store_error(e:android_store::Error)->i32{
    use android_store::{Error as E,Status};
    match e{
        E::Slot|E::Path=>BAD_ARG,E::ForeignTicket|E::StaleTicket=>DIRTY,E::Parent=>IO,E::Io(..)=>IO,
        E::NotReady(Status::Empty)=>MISSING,E::NotReady(Status::Ready)=>OCCUPIED,
        E::NotReady(Status::RecoveryRequired)=>RECOVERY,E::NotReady(Status::Corrupt|Status::Incompatible)=>CORRUPT,
        E::NotReady(Status::Unavailable)=>IO,
        E::Store(e)=>match e{
            store::Error::Slot=>BAD_ARG,store::Error::Directory=>IO,store::Error::Busy=>BUSY,
            store::Error::Occupied=>OCCUPIED,store::Error::Missing=>MISSING,store::Error::RecoveryNeeded=>RECOVERY,
            store::Error::Conflict=>DIRTY,store::Error::InvalidBytes(e)=>slot_error(e),
            store::Error::InvalidEntry(_,store::Invalid::Length|store::Invalid::Codec(_))=>CORRUPT,
            store::Error::InvalidEntry(_,store::Invalid::Type|store::Invalid::Ownership|store::Invalid::Io(_))=>IO,
            store::Error::Io(..)|store::Error::Indeterminate(..)=>IO,
        }
    }
}
fn fixed_catalog()->R<Catalog>{
    let pack=slots::manifest::assemble(&[DEMO]).map_err(|_|INTERNAL)?;
    Catalog::new(&pack,&[Approval{canonical:AMBER,rgb:[230,141,47]}]).map_err(slot_error)
}
pub fn checked_slot(id:i32)->R<u8>{
    if (1..=3).contains(&id){Ok(id as u8)}else{Err(BAD_ARG)}
}
pub fn list(path:&Path)->[i32;3]{
    let Ok(catalog)=fixed_catalog()else{return [4;3]};
    let Ok(store)=AndroidStore::from_trusted_files_dir(path)else{return [4;3]};
    std::array::from_fn(|i|match store.status((i+1)as u8,&catalog){
        Ok(android_store::Status::Empty)=>0,Ok(android_store::Status::Ready)=>1,
        Ok(android_store::Status::RecoveryRequired)=>2,Ok(android_store::Status::Corrupt|android_store::Status::Incompatible)=>3,
        Ok(android_store::Status::Unavailable)|Err(_)=>4,
    })
}
pub fn create(path:&Path,slot:u8,seed:u32)->R<()>{
    let slots=TypedSlots::new(fixed_catalog()?);
    let next=slots.new_snapshot(slot,seed).map_err(slot_error)?;
    let mut store=AndroidStore::from_trusted_files_dir(path).map_err(store_error)?;
    store.create(slot,next,slots.catalog()).map_err(store_error)?;Ok(())
}
pub fn copy_legacy(path:&Path,slot:u8,vxl:&[u8])->R<()>{
    let slots=TypedSlots::new(fixed_catalog()?);
    let next=slots.migration_snapshot(slot,vxl).map_err(slot_error)?;
    let mut store=AndroidStore::from_trusted_files_dir(path).map_err(store_error)?;
    store.create(slot,next,slots.catalog()).map_err(store_error)?;Ok(())
}
fn material(c:&Catalog,id:i32)->R<BoundMaterial>{
    let b=match id{
        1..=6=>c.bind_legacy(id as u8),
        7=>c.bind_line(AMBER),
        _=>return Err(BAD_ARG),
    }.map_err(slot_error)?;
    if !c.material(b).map_err(slot_error)?.solid{return Err(CORRUPT)}
    Ok(b)
}
impl PlayWorld for PlayableTypedWorld{
    type Material=BoundMaterial;
    type Error=slots::Error;
    #[inline]fn occupied(&self,x:i32,y:i32,z:i32)->bool{self.solid(x,y,z)}
    #[inline]fn remove_block(&mut self,x:i32,y:i32,z:i32)->Result<bool,Self::Error>{
        let air=self.catalog().bind_legacy(0)?;
        self.edit(x,y,z,air)
    }
    #[inline]fn place_block(&mut self,x:i32,y:i32,z:i32,material:BoundMaterial)->Result<bool,Self::Error>{
        self.edit(x,y,z,material)
    }
}
pub struct Active{
    pub game:Game<PlayableTypedWorld>,
    ticket:Ticket,
    saved_revision:u64,
    // One tiny table for this validated active policy; no slot-wide cache.
    face_table:Option<typed_mesh_fast::FaceTable>,
}
impl Active{
    pub fn load(path:&Path,slot:u8,selection:u8)->R<Self>{
        let catalog=fixed_catalog()?;
        let store=AndroidStore::from_trusted_files_dir(path).map_err(store_error)?;
        let ticket=store.load(slot,&catalog).map_err(store_error)?;
        let world=PlayableTypedWorld::from_snapshot(slot,ticket.bytes(),catalog).map_err(slot_error)?;
        let selected=material(world.catalog(),i32::from(selection))?;
        let saved_revision=world.revision();
        let face_table=typed_mesh_fast::FaceTable::new(&world).map_err(slot_error)?;
        Ok(Self{game:Game::from_play_world(world,selected),ticket,saved_revision,face_table})
    }
    pub fn slot(&self)->u8{self.ticket.slot()}
    pub fn dirty(&self)->bool{self.game.world.revision()!=self.saved_revision||self.ticket.requires_reload()}
    pub fn selected_id(&self)->i32{
        let actual=self.game.selected();
        (1..=7).find(|&id|material(self.game.world.catalog(),id).is_ok_and(|b|b==actual)).unwrap_or(0)
    }
    pub fn select(&mut self,id:i32)->R<()>{
        let selected=material(self.game.world.catalog(),id)?;
        self.game.set_validated_selection(selected);Ok(())
    }
    pub fn save(&mut self,path:&Path)->R<()>{
        let mut store=AndroidStore::from_trusted_files_dir(path).map_err(store_error)?;
        let next=self.game.world.save().map_err(slot_error)?;
        store.save(&mut self.ticket,next,self.game.world.catalog()).map_err(store_error)?;
        self.saved_revision=self.game.world.revision();Ok(())
    }
    pub fn mesh(&self,out:&mut Vec<Vertex>)->R<()>{
        if let Some(table)=self.face_table.as_ref(){
            if table.build(&self.game.world,out).map_err(slot_error)?{return Ok(());}
        }
        self.mesh_reference(out)
    }
    /// Exact 0.12 fallback for unusual caller-owned capacity or a future
    /// validated catalog beyond the bounded current face table. The original
    /// body is also the benchmark/reference oracle.
    #[inline(never)]
    pub(crate) fn mesh_reference(&self,out:&mut Vec<Vertex>)->R<()>{
        mesh_world_reference(&self.game.world,out)
    }
}
/// Same exact reference mesh across creative typed and fixed finite demo.
pub(crate) fn mesh_world_reference(w:&PlayableTypedWorld,out:&mut Vec<Vertex>)->R<()>{
        // Same original float vertices, face order, shading, winding and GL
        // renderer. Only the validated bound catalog supplies the base color.
        out.clear();
        for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{
            if !w.solid(x,y,z){continue}
            let id=w.get(x,y,z).ok_or(CORRUPT)?;
            let material=w.catalog().material(id).map_err(slot_error)?;
            if !material.solid{out.clear();return Err(CORRUPT)}
            for face in &FACES{
                let [dx,dy,dz]=face.normal;if w.solid(x+dx,y+dy,z+dz){continue}
                let color=material.rgb.map(|v|v*face.brightness);
                for c in [0,1,2,0,2,3]{
                    let [u,v,w]=face.corners[c];out.push(Vertex{position:[x as f32+u,y as f32+v,z as f32+w],color});
                }
            }
        }}}
        Ok(())
}
/// Synchronous bounded path argument. JNI only passes the framework's private
/// getFilesDir absolute path. It is not user/mod-selected.
pub unsafe fn decode_path<'a>(src:*const u8,len:usize)->R<&'a Path>{
    if src.is_null()||len==0||len>4096{return Err(BAD_ARG)}
    let bytes=unsafe{std::slice::from_raw_parts(src,len)};
    if bytes.contains(&0){return Err(BAD_ARG)}
    let text=std::str::from_utf8(bytes).map_err(|_|BAD_ARG)?;
    let path=Path::new(text);
    if !path.is_absolute()||path.components().any(|c|matches!(c,std::path::Component::ParentDir)){return Err(BAD_ARG);}
    Ok(path)
}
