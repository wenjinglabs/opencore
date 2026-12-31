// SPDX-License-Identifier: Apache-2.0
//! One original controller and one active mesh, with explicit storage switch.
//! Isolated host prototype; no automatic migration, filesystem or APK changes.
use std::sync::atomic::{AtomicU64,Ordering};
use crate::{controller::{Controller,Edit,SolidWorld},slots::{WorldSlots,Catalog,TypedWorld,BoundMaterial,Error,manifest::{Pack,BoundItem}},world::{World,Vertex,WIDTH,HEIGHT,DEPTH,MAX_BLOCK}};
include!("faces.rs");
type R<T>=Result<T,Error>;

// Metadata validates before mesh construction. Both legacy and typed paths use
// the exact same original positions, shades, winding and triangle order.
trait VisualWorld:SolidWorld{
    fn color(&self,x:i32,y:i32,z:i32)->R<Option<[f32;3]>>;
}
impl VisualWorld for World{
    #[inline]fn color(&self,x:i32,y:i32,z:i32)->R<Option<[f32;3]>>{
        let id=self.get(x,y,z);
        Ok(if id==0{None}else{Some(PALETTE[id as usize])})
    }
}
// Borrow exact fixed-size dense storage once per controller step and cached
// validated air ID. Safe indexing only, no per-cell slots/registry/policy lookup.
struct DenseTyped<'a>{cells:&'a [u16;crate::slots::CELLS],air:u16}
impl<'a> DenseTyped<'a>{
    fn new(w:&'a TypedWorld,air:u16)->R<Self>{
        Ok(Self{cells:w.cells().try_into().map_err(|_|Error::Length)?,air})
    }
}
impl SolidWorld for DenseTyped<'_>{
    #[inline]fn occupied(&self,x:i32,y:i32,z:i32)->bool{
        if (x as u32)>=WIDTH as u32||(y as u32)>=HEIGHT as u32||(z as u32)>=DEPTH as u32{return false}
        self.cells[((y*DEPTH+z)*WIDTH+x)as usize]!=self.air
    }
}
struct TypedVisual<'a>{world:&'a TypedWorld,catalog:&'a Catalog}
impl SolidWorld for TypedVisual<'_>{
    #[inline]fn occupied(&self,x:i32,y:i32,z:i32)->bool{self.world.solid(x,y,z)}
}
impl VisualWorld for TypedVisual<'_>{
    #[inline]fn color(&self,x:i32,y:i32,z:i32)->R<Option<[f32;3]>>{
        if !self.world.solid(x,y,z){return Ok(None)}
        let id=self.world.get(x,y,z).ok_or(Error::Bounds)?;
        let material=self.catalog.material(id)?;
        if !material.solid{return Err(Error::UnsupportedMaterial)}
        Ok(Some(material.rgb))
    }
}
fn mesh(w:&impl VisualWorld,out:&mut Vec<Vertex>)->R<()>{
    out.clear();
    for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{
        let Some(base)=w.color(x,y,z)? else{continue};
        for face in &FACES{
            let [dx,dy,dz]=face.normal;
            if w.occupied(x+dx,y+dy,z+dz){continue}
            let color=[base[0]*face.brightness,base[1]*face.brightness,base[2]*face.brightness];
            for c in [0,1,2,0,2,3]{
                let [u,v,w]=face.corners[c];
                out.push(Vertex{position:[x as f32+u,y as f32+v,z as f32+w],color});
            }
        }
    }}}
    Ok(())
}

static NEXT_SESSION:AtomicU64=AtomicU64::new(1);

#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub struct MeshKey{session:u64,slot:u8,epoch:u64,revision:u64}

pub struct Session{
    worlds:WorldSlots,
    identity:u64,
    active:u8,
    mesh_epoch:u64,
    pub controller:Controller,
    legacy_material:u8,
    // Preserves each active slot's process-only control; catalog is immutable.
    typed_material:[BoundMaterial;3],
    air:BoundMaterial,
}
impl Session{
    pub fn new(worlds:WorldSlots)->R<Self>{
        let original=worlds.catalog().bind_legacy(1)?;
        let air=worlds.catalog().bind_legacy(0)?;
        let controller=Controller::new(worlds.legacy());
        // Process-local unique ID, never serialized; allocates at construction
        // only and prevents another Session with equal slot/epoch/rev from
        // reusing a stale external active mesh. Fail closed at exhaustion.
        let identity=NEXT_SESSION.fetch_update(Ordering::Relaxed,Ordering::Relaxed,|v|v.checked_add(1)).map_err(|_|Error::RevisionLimit)?;
        Ok(Self{worlds,identity,active:0,mesh_epoch:1,controller,legacy_material:1,typed_material:[original;3],air})
    }
    pub fn active(&self)->u8{self.active}
    pub fn catalog(&self)->&Catalog{self.worlds.catalog()}
    pub fn legacy(&self)->&World{self.worlds.legacy()}
    pub fn typed(&self,slot:u8)->R<&TypedWorld>{self.worlds.typed(slot)}
    pub fn export(&self,slot:u8)->R<Vec<u8>>{self.worlds.export(slot)}
    pub fn create(&mut self,slot:u8,seed:u32)->R<()>{self.worlds.create(slot,seed)}
    pub fn migrate(&mut self,slot:u8)->R<()>{self.worlds.migrate(slot)}
    pub fn migrate_vxl1(&mut self,slot:u8,bytes:&[u8])->R<()>{self.worlds.migrate_vxl1(slot,bytes)}
    pub fn import(&mut self,slot:u8,bytes:&[u8])->R<()>{self.worlds.import(slot,bytes)}
    /// Explicit switch only. No world changes; reset pose at same original spawn
    /// rule as a VXL load, preserving each slot's process-only material choice.
    pub fn switch(&mut self,slot:u8)->R<bool>{
        if slot==self.active{return Ok(false)}
        if !self.worlds.occupied(slot)?{return Err(Error::Missing)}
        let epoch=self.mesh_epoch.checked_add(1).ok_or(Error::RevisionLimit)?;
        let next=if slot==0{Controller::new(self.worlds.legacy())}
            else{Controller::new(self.worlds.typed(slot)?)};
        self.controller=next;self.active=slot;self.mesh_epoch=epoch;Ok(true)
    }
    /// Same legacy VXL restore, only explicitly active legacy slot. Does not
    /// replace typed slots or reinterpret their identifiers.
    pub fn load_legacy(&mut self,b:&[u8])->R<()>{
        if self.active!=0{return Err(Error::LegacySlot)}
        let next=World::load(b).map_err(Error::Legacy)?;
        let epoch=self.mesh_epoch.checked_add(1).ok_or(Error::RevisionLimit)?;
        self.controller.reset(&next);*self.worlds.legacy_mut()=next;self.mesh_epoch=epoch;Ok(())
    }
    pub fn legacy_material(&self)->u8{self.legacy_material}
    pub fn select_legacy(&mut self,id:i32)->bool{
        if self.active!=0||!(1..=i32::from(MAX_BLOCK)).contains(&id){return false}
        self.legacy_material=id as u8;true
    }
    pub fn selected_typed(&self)->R<BoundMaterial>{
        if self.active==0{return Err(Error::LegacySlot)}
        Ok(self.typed_material[(self.active-1)as usize])
    }
    pub fn select_typed(&mut self,id:BoundMaterial)->R<()>{
        if self.active==0{return Err(Error::LegacySlot)}
        if !self.catalog().material(id)?.solid{return Err(Error::UnsupportedMaterial)}
        self.typed_material[(self.active-1)as usize]=id;Ok(())
    }
    pub fn select_item(&mut self,pack:&Pack,item:BoundItem)->R<()>{
        let material=self.catalog().bind_item(pack,item)?;
        self.select_typed(material)
    }
    /// Exactly one storage dispatch per control step, no per-cell slot lookup.
    /// Plan is consumed immediately under exclusive session borrow; after the
    /// last raycast there are no reads that depend on applying the edit sooner.
    pub fn step(&mut self,dt:f32,strafe:f32,forward:f32,lx:f32,ly:f32,actions:u32)->R<bool>{
        if self.active==0{
            let plan=self.controller.plan_step(self.worlds.legacy(),dt,strafe,forward,lx,ly,actions);
            Ok(match plan{
                Some(Edit::Remove([x,y,z]))=>self.worlds.legacy_mut().set(x,y,z,0),
                Some(Edit::Place([x,y,z]))=>self.worlds.legacy_mut().set(x,y,z,self.legacy_material),
                None=>false,
            })
        }else{
            let slot=self.active;
            let plan=self.controller.plan_step(&DenseTyped::new(self.worlds.typed(slot)?,self.air.raw())?,dt,strafe,forward,lx,ly,actions);
            match plan{
                Some(Edit::Remove([x,y,z]))=>self.worlds.edit(slot,x,y,z,self.air),
                Some(Edit::Place([x,y,z]))=>self.worlds.edit(slot,x,y,z,self.typed_material[(slot-1)as usize]),
                None=>Ok(false),
            }
        }
    }
    pub fn mesh_key(&self)->R<MeshKey>{
        let revision=if self.active==0{self.worlds.legacy().revision()}else{self.worlds.typed(self.active)?.revision()};
        Ok(MeshKey{session:self.identity,slot:self.active,epoch:self.mesh_epoch,revision})
    }
    pub fn mesh(&self,out:&mut Vec<Vertex>)->R<()>{
        let result=if self.active==0{mesh(self.worlds.legacy(),out)}
        else{
            let w=self.worlds.typed(self.active)?;
            if w.policy_fingerprint()!=self.catalog().policy_fingerprint(){return Err(Error::PolicyMismatch)}
            mesh(&TypedVisual{world:w,catalog:self.catalog()},out)
        };
        if result.is_err(){out.clear();}
        result
    }
}

/// At most one active CPU mesh (not one retained per slot). Checked generation
/// and explicit invalidation guard replacement with equal slot/revision.
pub struct ActiveMesh{
    vertices:Vec<Vertex>,
    owner:Option<(u64,u8)>,
    key:Option<MeshKey>,
    generation:u64,
}
impl ActiveMesh{
    pub fn new()->Self{Self{vertices:Vec::new(),owner:None,key:None,generation:0}}
    pub fn invalidate(&mut self){self.key=None;}
    pub fn generation(&self)->u64{self.generation}
    pub fn vertices(&self)->&[Vertex]{&self.vertices}
    pub fn backing_bytes(&self)->usize{self.vertices.capacity()*size_of::<Vertex>()}
    pub fn update(&mut self,s:&Session)->R<bool>{
        let key=s.mesh_key()?;
        if self.key==Some(key){return Ok(false)}
        let generation=self.generation.checked_add(1).ok_or(Error::RevisionLimit)?;
        // Release previous slot high-water buffer when actually switching.
        let owner=(key.session,key.slot);
        if self.owner!=Some(owner){self.vertices=Vec::new();self.owner=Some(owner);}
        self.key=None;
        s.mesh(&mut self.vertices)?;
        self.key=Some(key);self.generation=generation;Ok(true)
    }
}
