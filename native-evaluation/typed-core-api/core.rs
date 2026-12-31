// SPDX-License-Identifier: Apache-2.0
//! Safe ownership boundary for the existing typed storage and mesh experiments.
//! No gameplay, rendering, VM, network, mod or APK integration.
use crate::{mesh::{self,Mesh,Quad,Unsupported},world::{self,Memory,Origin,SectionView,Neighborhood,SparseWorld,StateId}};
pub const ABI_VERSION:u32=1;
#[repr(u32)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum MeshMode{Unit=0,Greedy=1}
impl TryFrom<u32> for MeshMode{
    type Error=CoreError;
    fn try_from(v:u32)->Result<Self,Self::Error>{match v{0=>Ok(Self::Unit),1=>Ok(Self::Greedy),_=>Err(CoreError::InvalidMode)}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum CoreError{World(world::Error),InvalidState,InvalidMode,Unsupported(Unsupported),NoMesh,Range}
impl From<world::Error> for CoreError{fn from(e:world::Error)->Self{Self::World(e)}}
impl From<Unsupported> for CoreError{fn from(e:Unsupported)->Self{Self::Unsupported(e)}}
#[repr(i32)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Status{
    Ok=0,Missing=1,Coordinate=2,Origin=3,SectionBudget=4,DenseBudget=5,Duplicate=6,
    Allocation=7,Mcsr=8,Length=9,Header=10,Checksum=11,Order=12,State=13,
    Tag=14,NonCanonical=15,Unsupported=16,InvalidMode=17,NoMesh=18,Range=19,
    NoHandle=20,HandleLimit=21,Busy=22,NoTransfer=23,Incomplete=24,
    InvalidArgument=25,Internal=26,TransferBudget=27,
}
impl Status{
    pub fn code(self)->i32{self as i32}
}
impl From<CoreError> for Status{
    fn from(e:CoreError)->Self{
        use world::Error as W;
        match e{
            CoreError::InvalidState=>Self::State,CoreError::InvalidMode=>Self::InvalidMode,
            CoreError::Unsupported(_)=>Self::Unsupported,CoreError::NoMesh=>Self::NoMesh,CoreError::Range=>Self::Range,
            CoreError::World(w)=>match w{
                W::Missing=>Self::Missing,W::Coordinate=>Self::Coordinate,W::Origin=>Self::Origin,
                W::SectionBudget=>Self::SectionBudget,W::DenseBudget=>Self::DenseBudget,W::Duplicate=>Self::Duplicate,
                W::Allocation=>Self::Allocation,W::Length=>Self::Length,W::Header=>Self::Header,
                W::Checksum=>Self::Checksum,W::Order=>Self::Order,W::State=>Self::State,W::Tag=>Self::Tag,W::NonCanonical=>Self::NonCanonical,
                W::Mcsr(s)=>match s{"length"=>Self::Length,"header"=>Self::Header,"checksum"=>Self::Checksum,
                    "unknown_state_id"=>Self::State,"origin"=>Self::Origin,_=>Self::Mcsr},
            }
        }
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct MeshInfo{pub origin:Origin,pub revision:u64,pub mode:MeshMode,pub quad_count:usize,pub deferred_count:u32}
struct MeshRecord{info:MeshInfo,mesh:Mesh}
pub struct TypedCore{
    world:SparseWorld,max_sections:usize,max_dense:usize,derived:Option<MeshRecord>,
}
type R<T>=Result<T,CoreError>;
impl TypedCore{
    pub fn new(max_sections:usize,max_dense:usize)->R<Self>{
        Ok(Self{world:SparseWorld::with_limits(max_sections,max_dense)?,max_sections,max_dense,derived:None})
    }
    pub fn revision(&self)->u64{self.world.revision()}
    pub fn memory(&self)->Memory{self.world.memory()}
    /// Maximum possible MCSW size from the current world budget. Header +
    /// CRC + all mixed records. This is not a process/transition peak limit.
    pub fn max_snapshot_bytes(&self)->usize{16+self.max_sections*(13+4096)}
    /// Upper bound from current section representation, used to reserve a
    /// cross-handle staged transfer budget before allocating output.
    pub fn snapshot_upper_bound(&self)->usize{
        let m=self.world.memory();16+m.sections*14+m.dense_sections*4095
    }
    /// In-process hot path: one validated section or neighborhood borrow;
    /// no FFI chunking or per-cell world map lookup. Missing remains None.
    pub fn section_view(&self,origin:Origin)->R<Option<SectionView<'_>>>{Ok(self.world.section_view(origin)?)}
    pub fn section_neighborhood(&self,origin:Origin)->R<Option<Neighborhood<'_>>>{Ok(self.world.section_neighborhood(origin)?)}
    pub fn invalidate_mesh(&mut self){self.derived=None;}
    fn state(raw:u32)->R<StateId>{
        StateId::from_byte(u8::try_from(raw).map_err(|_|CoreError::InvalidState)?).ok_or(CoreError::InvalidState)
    }
    pub fn insert_uniform(&mut self,origin:Origin,raw:u32)->R<()>{
        self.world.insert_uniform(origin,Self::state(raw)?)?;self.invalidate_mesh();Ok(())
    }
    pub fn import_mcsr(&mut self,bytes:&[u8])->R<()>{
        // All exact typed registry states remain storable; unsupported shape
        // semantics are rejected when building a mesh, never approximated.
        self.world.import_mcsr(bytes)?;self.invalidate_mesh();Ok(())
    }
    pub fn get(&self,p:[i32;3])->R<Option<StateId>>{Ok(self.world.get(p)?)}
    pub fn edit(&mut self,p:[i32;3],raw:u32)->R<bool>{
        let changed=self.world.set(p,Self::state(raw)?)?;
        if changed{self.invalidate_mesh();}Ok(changed)
    }
    pub fn compact_uniform(&mut self,origin:Origin)->R<bool>{
        // Caller semantic state/revision unchanged, derived mesh stays valid.
        Ok(self.world.compact_uniform(origin)?)
    }
    pub fn export_mcsr(&self,origin:Origin)->R<Vec<u8>>{Ok(self.world.export_mcsr(origin)?)}
    pub fn snapshot(&self)->R<Vec<u8>>{Ok(self.world.save()?)}
    pub fn restore_snapshot(&mut self,bytes:&[u8])->R<()>{
        let next=SparseWorld::load(bytes,self.max_sections,self.max_dense)?;
        self.world=next;self.invalidate_mesh();Ok(())
    }
    /// Drop a previous derived record before even a failed build request.
    /// No stale previously built geometry can be mistaken for requested mesh.
    pub fn build_mesh(&mut self,origin:Origin,mode:MeshMode)->R<MeshInfo>{
        self.invalidate_mesh();
        let n=self.world.section_neighborhood(origin)?.ok_or(CoreError::World(world::Error::Missing))?;
        let mut result=Mesh::default();
        mesh::build(&n,&mut result,mode==MeshMode::Greedy)?;
        let info=MeshInfo{origin,revision:self.revision(),mode,quad_count:result.quads.len(),deferred_count:result.deferred_count()};
        self.derived=Some(MeshRecord{info,mesh:result});Ok(info)
    }
    pub fn build_raw(&mut self,origin:Origin,mode:u32)->R<MeshInfo>{
        self.invalidate_mesh();self.build_mesh(origin,MeshMode::try_from(mode)?)
    }
    pub fn mesh_info(&self)->R<MeshInfo>{self.derived.as_ref().map(|r|r.info).ok_or(CoreError::NoMesh)}
    /// Hot in-process geometry borrow; lifetime blocks mutation/rebuild.
    pub fn mesh_quads(&self)->R<&[Quad]>{Ok(&self.derived.as_ref().ok_or(CoreError::NoMesh)?.mesh.quads)}
    pub fn mesh_deferred(&self)->R<&[[u16;16];6]>{Ok(&self.derived.as_ref().ok_or(CoreError::NoMesh)?.mesh.deferred)}
    pub fn mesh_quad(&self,index:usize)->R<[u8;8]>{
        let r=self.derived.as_ref().ok_or(CoreError::NoMesh)?;
        Ok(r.mesh.quads.get(index).ok_or(CoreError::Range)?.bytes())
    }
    pub fn mesh_deferred_row(&self,face:usize,row:usize)->R<u16>{
        let r=self.derived.as_ref().ok_or(CoreError::NoMesh)?;
        r.mesh.deferred.get(face).and_then(|rows|rows.get(row)).copied().ok_or(CoreError::Range)
    }
    pub fn mesh_quad_chunk(&self,start:usize)->R<([u8;64],usize)>{
        let r=self.derived.as_ref().ok_or(CoreError::NoMesh)?;
        if start>r.mesh.quads.len(){return Err(CoreError::Range)}
        let count=(r.mesh.quads.len()-start).min(8);
        let mut out=[0;64];for (i,quad) in r.mesh.quads[start..start+count].iter().enumerate(){
            out[i*8..i*8+8].copy_from_slice(&quad.bytes());
        }
        Ok((out,count*8))
    }
}
