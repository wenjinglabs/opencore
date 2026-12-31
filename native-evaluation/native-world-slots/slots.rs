// SPDX-License-Identifier: Apache-2.0
//! Storage-only next world format for the original Rust voxel slice. No new
//! gameplay engine, MC state approximation, foreign code, or filesystem I/O.
#[allow(dead_code)]#[path="../voxel-opt/native/world.rs"]pub mod legacy;
#[allow(dead_code)]#[path="../native-mod-manifest/manifest.rs"]pub mod manifest;
#[path="../state-registry-v2/sha256.rs"]mod hash;
use manifest::registry::{Registry,EXTENSION_START,MAX_EXTENSIONS,REGISTRY_VERSION};
use manifest::{Pack,BoundItem,ItemKind};
pub use legacy::{WIDTH,HEIGHT,DEPTH};
pub const CELLS:usize=(WIDTH*HEIGHT*DEPTH)as usize;
pub const SLOT_COUNT:usize=4;
pub const LEGACY_SLOT:u8=0;
pub const HEADER:usize=112;
pub const TYPED_BYTES:usize=HEADER+2*CELLS+4;
pub const LEGACY_BYTES:usize=12+CELLS/2+4;
const NAMES:[&str;7]=[
    "opencore:air","opencore:green_surface","opencore:brown_fill","opencore:gray_rock",
    "opencore:pale_grit","opencore:brown_column","opencore:green_canopy",
];
// Exact original floating-point palette. The canopy is opaque and solid;
// these deliberately do NOT claim to be Minecraft grass/leaves/log states.
const COLORS:[[f32;3];7]=[
    [0.0,0.0,0.0],[0.35,0.65,0.28],[0.48,0.29,0.16],[0.48,0.51,0.54],
    [0.84,0.76,0.49],[0.53,0.34,0.18],[0.19,0.48,0.25],
];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error {
    Slot,Occupied,Missing,LegacySlot,Legacy(&'static str),Limit,Duplicate,
    PackMismatch,PolicyMismatch,RegistryMismatch,UnsupportedMaterial,NotBlockItem,
    UnknownCode,Bounds,Length,Header,Checksum,RevisionLimit,
}
type R<T>=Result<T,Error>;
/// Explicit engine approval, not an assertion made by NMOD storage-only data.
/// Every approved extension is a full opaque, solid cube with original color.
/// Unknown state / unapproved shape must remain unavailable rather than flatten.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Approval<'a>{pub canonical:&'a str,pub rgb:[u8;3]}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Material{pub rgb:[f32;3],pub solid:bool}
/// IDs meaningful only under this exact material policy. Fields private so
/// an ID from another registry/pack cannot accidentally be used as this one.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct BoundMaterial{raw:u16,policy:[u8;32]}
impl BoundMaterial{pub fn raw(self)->u16{self.raw}}
pub struct Catalog{
    pack:[u8;32],registry:Registry,policy:[u8;32],materials:Vec<Material>,
    legacy:[u16;7],
}
impl Catalog{
    /// Build one shared dense material table, including only original and
    /// explicitly approved pack states. All other registry-v2 states remain
    /// storage-only; no Minecraft built-in IDs are playable here.
    pub fn new(pack:&Pack,approved:&[Approval<'_>])->R<Self>{
        if approved.len()>MAX_EXTENSIONS-NAMES.len(){return Err(Error::Limit)}
        let mut custom=Vec::with_capacity(approved.len());
        for a in approved {
            let id=pack.registry().parse_line(a.canonical).map_err(|_|Error::UnsupportedMaterial)?;
            if id.raw()<EXTENSION_START{return Err(Error::UnsupportedMaterial)}
            let name=pack.registry().canonical(id).ok_or(Error::UnsupportedMaterial)?;
            custom.push((name,a.rgb));
        }
        custom.sort_unstable_by_key(|p|p.0);
        if custom.windows(2).any(|p|p[0].0==p[1].0){return Err(Error::Duplicate)}
        let mut lines=Vec::with_capacity(NAMES.len()+custom.len());
        lines.extend(NAMES);lines.extend(custom.iter().map(|p|p.0));
        let registry=Registry::new(&lines).map_err(|_|Error::UnsupportedMaterial)?;
        let mut legacy=[0;7];
        for (i,name) in NAMES.iter().enumerate(){legacy[i]=registry.parse_line(name).map_err(|_|Error::UnsupportedMaterial)?.raw();}
        let mut materials=vec![Material{rgb:[0.;3],solid:false};lines.len()];
        for (n,&raw) in legacy.iter().enumerate(){materials[(raw-EXTENSION_START)as usize]=Material{rgb:COLORS[n],solid:n!=0};}
        for (name,rgb) in custom {
            let id=registry.parse_line(name).map_err(|_|Error::UnsupportedMaterial)?;
            materials[(id.raw()-EXTENSION_START)as usize]=Material{rgb:rgb.map(|v|f32::from(v)/255.),solid:true};
        }
        let pack=pack.fingerprint();
        // Exact deterministic identity includes all semantics, even color.
        let mut digest=hash::Sha256::new();
        digest.update(b"OpenCore-original-cube-policy-v1\0");
        digest.update(&pack);digest.update(&registry.fingerprint());
        digest.update(&(materials.len()as u32).to_le_bytes());
        for(i,m) in materials.iter().enumerate(){
            digest.update(&(EXTENSION_START+i as u16).to_le_bytes());
            digest.update(&[u8::from(m.solid)]);
            for val in m.rgb{digest.update(&val.to_bits().to_le_bytes());}
        }
        let policy=digest.finish();
        Ok(Self{pack,registry,policy,materials,legacy})
    }
    pub fn pack_fingerprint(&self)->[u8;32]{self.pack}
    pub fn registry_fingerprint(&self)->[u8;32]{self.registry.fingerprint()}
    pub fn policy_fingerprint(&self)->[u8;32]{self.policy}
    pub fn material_count(&self)->usize{self.materials.len()}
    pub fn material_backing_bytes(&self)->usize{self.materials.capacity()*size_of::<Material>()}
    fn lookup(&self,raw:u16)->Option<&Material>{self.materials.get(raw.checked_sub(EXTENSION_START)?as usize)}
    fn known(&self,raw:u16)->bool{self.lookup(raw).is_some()}
    pub fn bind_raw(&self,raw:u16,policy:[u8;32])->R<BoundMaterial>{
        if policy!=self.policy{return Err(Error::PolicyMismatch)}
        if !self.known(raw){return Err(Error::UnknownCode)}
        Ok(BoundMaterial{raw,policy})
    }
    pub fn bind_line(&self,line:&str)->R<BoundMaterial>{
        let raw=self.registry.parse_line(line).map_err(|_|Error::UnsupportedMaterial)?.raw();
        if !self.known(raw){return Err(Error::UnsupportedMaterial)}
        self.bind_raw(raw,self.policy)
    }
    pub fn bind_legacy(&self,id:u8)->R<BoundMaterial>{
        self.bind_raw(*self.legacy.get(id as usize).ok_or(Error::UnknownCode)?,self.policy)
    }
    /// Rebind an exact declared item state by canonical name, not by its raw
    /// ID: merging the original names may shift registry extension codes.
    pub fn bind_item(&self,pack:&Pack,item:BoundItem)->R<BoundMaterial>{
        if pack.fingerprint()!=self.pack{return Err(Error::PackMismatch)}
        let item=pack.item(item).map_err(|_|Error::PackMismatch)?;
        let ItemKind::BlockState(id)=item.kind else{return Err(Error::NotBlockItem)};
        let s=pack.registry().canonical(id).ok_or(Error::UnknownCode)?;
        self.bind_line(s)
    }
    pub fn material(&self,b:BoundMaterial)->R<Material>{
        if b.policy!=self.policy{return Err(Error::PolicyMismatch)}
        self.lookup(b.raw).copied().ok_or(Error::UnknownCode)
    }
    pub fn canonical(&self,b:BoundMaterial)->R<&str>{
        self.material(b)?;
        let id=self.registry.from_raw(b.raw).ok_or(Error::UnknownCode)?;
        self.registry.canonical(id).ok_or(Error::UnknownCode)
    }
}
#[inline]fn index(x:i32,y:i32,z:i32)->Option<usize>{
    if (x as u32)>=WIDTH as u32||(y as u32)>=HEIGHT as u32||(z as u32)>=DEPTH as u32{return None}
    Some(((y*DEPTH+z)*WIDTH+x)as usize)
}
fn chunk(slot:u8)->R<usize>{
    if slot==LEGACY_SLOT{return Err(Error::LegacySlot)}
    let i=usize::from(slot-1);if i>=SLOT_COUNT-1{return Err(Error::Slot)}Ok(i)
}
/// Only valid material codes are stored. Hot collision/visibility tests compare
/// directly against the cached original air ID; no string or map lookup.
pub struct TypedWorld{
    slot:u8,seed:u32,revision:u64,policy:[u8;32],air:u16,cells:Vec<u16>,
}
impl TypedWorld{
    fn migrate(slot:u8,world:&legacy::World,catalog:&Catalog)->R<Self>{
        chunk(slot)?;
        let seed=u32::from_le_bytes(world.save()[8..12].try_into().unwrap());
        let mut cells=Vec::with_capacity(CELLS);
        for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{
            cells.push(catalog.legacy[world.get(x,y,z)as usize]);
        }}}
        Ok(Self{slot,seed,revision:1,policy:catalog.policy,air:catalog.legacy[0],cells})
    }
    pub fn slot(&self)->u8{self.slot}
    pub fn seed(&self)->u32{self.seed}
    pub fn revision(&self)->u64{self.revision}
    pub fn backing_bytes(&self)->usize{self.cells.capacity()*size_of::<u16>()}
    pub fn policy_fingerprint(&self)->[u8;32]{self.policy}
    /// Out-of-bounds is not a cell. This raw ID is tied to policy_fingerprint.
    #[inline]pub fn get_raw(&self,x:i32,y:i32,z:i32)->Option<u16>{index(x,y,z).map(|i|self.cells[i])}
    /// Same out-of-bounds-air predicate as VXL1 world; caller keeps world
    /// wall/player collision restrictions. No unsupported shapes are present.
    #[inline]pub fn solid(&self,x:i32,y:i32,z:i32)->bool{
        self.get_raw(x,y,z).is_some_and(|id|id!=self.air)
    }
    pub fn get(&self,x:i32,y:i32,z:i32)->Option<BoundMaterial>{
        self.get_raw(x,y,z).map(|raw|BoundMaterial{raw,policy:self.policy})
    }
    fn set(&mut self,x:i32,y:i32,z:i32,b:BoundMaterial)->R<bool>{
        if b.policy!=self.policy{return Err(Error::PolicyMismatch)}
        let i=index(x,y,z).ok_or(Error::Bounds)?;
        if self.cells[i]==b.raw{return Ok(false)}
        let n=self.revision.checked_add(1).ok_or(Error::RevisionLimit)?;
        self.cells[i]=b.raw;self.revision=n;Ok(true)
    }
    /// Borrow all validated cells in y,z,x order without per-cell lookup.
    pub fn cells(&self)->&[u16]{&self.cells}
    pub fn save(&self,catalog:&Catalog)->R<Vec<u8>>{
        if self.policy!=catalog.policy{return Err(Error::PolicyMismatch)}
        let mut b=Vec::with_capacity(TYPED_BYTES);b.extend_from_slice(b"VXS2");
        b.extend_from_slice(&[1,self.slot,WIDTH as u8,HEIGHT as u8,DEPTH as u8,REGISTRY_VERSION,0,0]);
        b.extend_from_slice(&self.seed.to_le_bytes());
        b.extend_from_slice(&catalog.pack);b.extend_from_slice(&catalog.registry.fingerprint());b.extend_from_slice(&catalog.policy);
        for &x in &self.cells{b.extend_from_slice(&x.to_le_bytes())}
        let crc=crc32(&b);b.extend_from_slice(&crc.to_le_bytes());Ok(b)
    }
    /// Strict exact-length slot data, validate all checks before allocation.
    fn load(slot:u8,b:&[u8],catalog:&Catalog)->R<Self>{
        chunk(slot)?;
        if b.len()!=TYPED_BYTES{return Err(Error::Length)}
        if b[..12]!=[b'V',b'X',b'S',b'2',1,slot,WIDTH as u8,HEIGHT as u8,DEPTH as u8,REGISTRY_VERSION,0,0]{return Err(Error::Header)}
        if b[16..48]!=catalog.pack{return Err(Error::PackMismatch)}
        if b[48..80]!=catalog.registry.fingerprint(){return Err(Error::RegistryMismatch)}
        if b[80..HEADER]!=catalog.policy{return Err(Error::PolicyMismatch)}
        let end=TYPED_BYTES-4;
        if crc32(&b[..end])!=u32::from_le_bytes(b[end..].try_into().unwrap()){return Err(Error::Checksum)}
        if b[HEADER..end].chunks_exact(2).any(|p|!catalog.known(u16::from_le_bytes(p.try_into().unwrap()))){return Err(Error::UnknownCode)}
        let cells=b[HEADER..end].chunks_exact(2).map(|p|u16::from_le_bytes(p.try_into().unwrap())).collect();
        let seed=u32::from_le_bytes(b[12..16].try_into().unwrap());
        Ok(Self{slot,seed,revision:1,policy:catalog.policy,air:catalog.legacy[0],cells})
    }
}
/// Single original-engine world slot owner. Slot0 is the original World and
/// exact VXL1 codec; typed slots are independent copies, not an alternate
/// engine or automatic upgrade. No overwrite/delete API. One catalog shared
/// only across the typed slots, no Java fallback.
pub struct WorldSlots{
    legacy:legacy::World,catalog:Catalog,typed:[Option<TypedWorld>;SLOT_COUNT-1],
}
impl WorldSlots{
    pub fn new(seed:u32,catalog:Catalog)->Self{Self{legacy:legacy::World::new(seed),catalog,typed:std::array::from_fn(|_|None)}}
    pub fn from_legacy(bytes:&[u8],catalog:Catalog)->R<Self>{
        let legacy=legacy::World::load(bytes).map_err(Error::Legacy)?;
        Ok(Self{legacy,catalog,typed:std::array::from_fn(|_|None)})
    }
    pub fn legacy(&self)->&legacy::World{&self.legacy}
    pub fn legacy_mut(&mut self)->&mut legacy::World{&mut self.legacy}
    pub fn catalog(&self)->&Catalog{&self.catalog}
    pub fn occupied(&self,slot:u8)->R<bool>{if slot==0{Ok(true)}else{Ok(self.typed[chunk(slot)?].is_some())}}
    fn vacancy(&self,slot:u8)->R<usize>{let i=chunk(slot)?;if self.typed[i].is_some(){Err(Error::Occupied)}else{Ok(i)}}
    /// Explicit new independent world seeded by the ORIGINAL terrain builder.
    pub fn create(&mut self,slot:u8,seed:u32)->R<()>{
        let i=self.vacancy(slot)?;
        let w=TypedWorld::migrate(slot,&legacy::World::new(seed),&self.catalog)?;
        self.typed[i]=Some(w);Ok(())
    }
    /// Copy current VXL1 state, never reinterpret or overwrite original slot0.
    pub fn migrate(&mut self,slot:u8)->R<()>{
        let i=self.vacancy(slot)?;let w=TypedWorld::migrate(slot,&self.legacy,&self.catalog)?;
        self.typed[i]=Some(w);Ok(())
    }
    /// Import an external VXL1 only into an empty typed slot, after full
    /// validation by the original loader; original slot0 remains untouched.
    pub fn migrate_vxl1(&mut self,slot:u8,bytes:&[u8])->R<()>{
        let i=self.vacancy(slot)?;let old=legacy::World::load(bytes).map_err(Error::Legacy)?;
        let w=TypedWorld::migrate(slot,&old,&self.catalog)?;self.typed[i]=Some(w);Ok(())
    }
    /// Save a complete buffer for caller-owned durable storage; no external
    /// files are changed, and VXL1 bytes stay exact.
    pub fn export(&self,slot:u8)->R<Vec<u8>>{
        if slot==0{return Ok(self.legacy.save())}self.typed(slot)?.save(&self.catalog)
    }
    /// Import only into an unoccupied matching slot. Malformed/foreign input
    /// cannot mutate any slot. Overwriting existing save files is not supported.
    pub fn import(&mut self,slot:u8,bytes:&[u8])->R<()>{
        let i=self.vacancy(slot)?;let next=TypedWorld::load(slot,bytes,&self.catalog)?;
        self.typed[i]=Some(next);Ok(())
    }
    pub fn typed(&self,slot:u8)->R<&TypedWorld>{self.typed[chunk(slot)?].as_ref().ok_or(Error::Missing)}
    pub fn edit(&mut self,slot:u8,x:i32,y:i32,z:i32,b:BoundMaterial)->R<bool>{
        self.typed[chunk(slot)?].as_mut().ok_or(Error::Missing)?.set(x,y,z,b)
    }
}
pub(crate) fn crc32(b:&[u8])->u32{
    let mut crc=!0u32;for &v in b{crc^=u32::from(v);for _ in 0..8{crc=(crc>>1)^(0xedb88320&0u32.wrapping_sub(crc&1));}}!crc
}

/// Validate complete snapshot through the existing codec before external I/O.
/// Does not install a world, mutate a slot, or repair any bytes.
pub fn validate_snapshot(slot:u8,bytes:&[u8],catalog:&Catalog)->R<()>{
    if slot==LEGACY_SLOT{legacy::World::load(bytes).map_err(Error::Legacy).map(drop)}
    else{TypedWorld::load(slot,bytes,catalog).map(drop)}
}

/// Typed-only active-slot owner for the existing engine: no second resident
/// legacy World, at most ONE typed world. Persistent vacancy belongs to the
/// checked Store, not this in-memory owner. No mutable TypedWorld escape.
pub struct TypedSlots{catalog:Catalog,active:Option<TypedWorld>}
impl TypedSlots{
    pub fn new(catalog:Catalog)->Self{Self{catalog,active:None}}
    pub fn catalog(&self)->&Catalog{&self.catalog}
    pub fn active_slot(&self)->Option<u8>{self.active.as_ref().map(TypedWorld::slot)}
    pub fn occupied(&self,slot:u8)->R<bool>{chunk(slot)?;Ok(self.active_slot()==Some(slot))}
    fn vacant(&self,slot:u8)->R<()>{chunk(slot)?;if self.active.is_some(){Err(Error::Occupied)}else{Ok(())}}
    pub fn create(&mut self,slot:u8,seed:u32)->R<()>{
        self.vacant(slot)?;
        self.active=Some(TypedWorld::migrate(slot,&legacy::World::new(seed),&self.catalog)?);Ok(())
    }
    pub fn migrate_vxl1(&mut self,slot:u8,bytes:&[u8])->R<()>{
        self.vacant(slot)?;
        let old=legacy::World::load(bytes).map_err(Error::Legacy)?;
        self.active=Some(TypedWorld::migrate(slot,&old,&self.catalog)?);Ok(())
    }
    pub fn import(&mut self,slot:u8,bytes:&[u8])->R<()>{
        self.vacant(slot)?;self.active=Some(TypedWorld::load(slot,bytes,&self.catalog)?);Ok(())
    }
    /// Prepare a new snapshot without changing the currently active world.
    /// Caller commits it only into a durably vacant slot, then uses replace.
    pub fn new_snapshot(&self,slot:u8,seed:u32)->R<Vec<u8>>{
        chunk(slot)?;
        TypedWorld::migrate(slot,&legacy::World::new(seed),&self.catalog)?.save(&self.catalog)
    }
    /// Same prepare-only operation for checked legacy bytes. No retained
    /// legacy world or active-world mutation on success or failure.
    pub fn migration_snapshot(&self,slot:u8,bytes:&[u8])->R<Vec<u8>>{
        chunk(slot)?;
        let old=legacy::World::load(bytes).map_err(Error::Legacy)?;
        TypedWorld::migrate(slot,&old,&self.catalog)?.save(&self.catalog)
    }
    /// Explicit transactional selection after a checked persistent load.
    /// Validate candidate before replacing; caller must first save old slot
    /// and invalidate all world/player/mesh caches on success. No file writes.
    pub fn replace(&mut self,slot:u8,bytes:&[u8])->R<()>{
        let next=TypedWorld::load(slot,bytes,&self.catalog)?;self.active=Some(next);Ok(())
    }
    pub fn typed(&self,slot:u8)->R<&TypedWorld>{
        chunk(slot)?;
        self.active.as_ref().filter(|w|w.slot==slot).ok_or(Error::Missing)
    }
    pub fn export(&self,slot:u8)->R<Vec<u8>>{self.typed(slot)?.save(&self.catalog)}
    pub fn edit(&mut self,slot:u8,x:i32,y:i32,z:i32,b:BoundMaterial)->R<bool>{
        chunk(slot)?;
        self.active.as_mut().filter(|w|w.slot==slot).ok_or(Error::Missing)?.set(x,y,z,b)
    }
    /// Explicit release on caller-selected switch back to legacy. The caller
    /// must save first; this only frees volatile storage, never files.
    pub fn clear(&mut self){self.active=None}
}

/// Owned non-optional active typed world for static generic engine dispatch.
/// Moving from TypedSlots consumes it; no extra resident copy or mutable
/// TypedWorld/raw cell escape. Original Engine World remains unmodified.
pub struct PlayableTypedWorld{world:TypedWorld,catalog:Catalog}
impl TypedSlots{
    pub fn into_playable(self)->R<PlayableTypedWorld>{
        let Self{catalog,active}=self;
        Ok(PlayableTypedWorld{catalog,world:active.ok_or(Error::Missing)?})
    }
}
impl PlayableTypedWorld{
    pub fn from_snapshot(slot:u8,bytes:&[u8],catalog:Catalog)->R<Self>{
        let world=TypedWorld::load(slot,bytes,&catalog)?;
        Ok(Self{world,catalog})
    }
    pub fn catalog(&self)->&Catalog{&self.catalog}
    pub fn slot(&self)->u8{self.world.slot}
    pub fn seed(&self)->u32{self.world.seed}
    pub fn revision(&self)->u64{self.world.revision}
    pub fn backing_bytes(&self)->usize{self.world.backing_bytes()}
    #[inline]pub fn air_raw(&self)->u16{self.world.air}
    #[inline]pub fn solid(&self,x:i32,y:i32,z:i32)->bool{self.world.solid(x,y,z)}
    #[inline]pub fn get_raw(&self,x:i32,y:i32,z:i32)->Option<u16>{self.world.get_raw(x,y,z)}
    #[inline]pub fn get(&self,x:i32,y:i32,z:i32)->Option<BoundMaterial>{self.world.get(x,y,z)}
    #[inline]pub fn cells(&self)->&[u16]{self.world.cells()}
    pub fn edit(&mut self,x:i32,y:i32,z:i32,b:BoundMaterial)->R<bool>{self.world.set(x,y,z,b)}
    pub fn save(&self)->R<Vec<u8>>{self.world.save(&self.catalog)}
}
