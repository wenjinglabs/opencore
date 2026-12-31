// SPDX-License-Identifier: Apache-2.0
//! Isolated future original inventory/world transaction. No game/AAB hooks,
//! no separate durable files, no legacy slot0 mutation or automatic recovery.
use crate::{slots::{self,Catalog,BoundMaterial,PlayableTypedWorld,TYPED_BYTES},manifest::{Pack,BoundItem},crafting::{self,Inventory}};
pub const HEADER:usize=112;
pub const RECORD_HEADER:usize=16;
pub const MIN_INVENTORY:usize=44;
pub const MAX_INVENTORY:usize=44+4*crafting::MAX_SLOTS;
pub const MIN_BYTES:usize=HEADER+2*RECORD_HEADER+TYPED_BYTES+MIN_INVENTORY+4;
pub const MAX_BYTES:usize=HEADER+2*RECORD_HEADER+TYPED_BYTES+MAX_INVENTORY+4;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{
    Slot,PackMismatch,RegistryMismatch,PolicyMismatch,Length,Header,Checksum,
    RecordType,Generation,GenerationLimit,Bounds,Occupied,NotSolid,NoChange,
    World(slots::Error),Inventory(crafting::Error),
}
type R<T>=Result<T,Error>;
impl From<slots::Error> for Error{fn from(e:slots::Error)->Self{Self::World(e)}}
impl From<crafting::Error> for Error{fn from(e:crafting::Error)->Self{Self::Inventory(e)}}
fn typed(slot:u8)->R<()>{if slot==0||slot as usize>=slots::SLOT_COUNT{Err(Error::Slot)}else{Ok(())}}
fn generation(b:&[u8])->u64{u64::from_le_bytes(b.try_into().unwrap())}
fn exact_pack(pack:&Pack,c:&Catalog)->R<()>{if c.pack_fingerprint()!=pack.fingerprint(){Err(Error::PackMismatch)}else{Ok(())}}
/// Public validation metadata, not a mutable access token or raw world view.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Info{pub slot:u8,pub generation:u64,pub inventory_bytes:usize}
struct Parts<'a>{info:Info,world:&'a[u8],inventory:&'a[u8]}
fn record<'a>(b:&'a[u8],at:usize,kind:&[u8;4],seq:u64,min:usize,max:usize)->R<(&'a[u8],usize)>{
    let body=at.checked_add(RECORD_HEADER).ok_or(Error::Length)?;
    let h=b.get(at..body).ok_or(Error::Length)?;
    if &h[..4]!=kind{return Err(Error::RecordType)}
    let n=u32::from_le_bytes(h[4..8].try_into().unwrap())as usize;
    if !(min..=max).contains(&n){return Err(Error::Length)}
    if generation(&h[8..16])!=seq{return Err(Error::Generation)}
    let end=body.checked_add(n).ok_or(Error::Length)?;
    Ok((b.get(body..end).ok_or(Error::Length)?,end))
}
fn parts<'a>(slot:u8,pack:&Pack,catalog:&Catalog,b:&'a[u8])->R<Parts<'a>>{
    typed(slot)?;exact_pack(pack,catalog)?;
    if !(MIN_BYTES..=MAX_BYTES).contains(&b.len()){return Err(Error::Length)}
    if b[..8]!=[b'N',b'W',b'P',b'1',1,slot,0,0]{return Err(Error::Header)}
    let seq=generation(&b[8..16]);if seq==0{return Err(Error::Generation)}
    if b[16..48]!=pack.fingerprint(){return Err(Error::PackMismatch)}
    if b[48..80]!=catalog.registry_fingerprint(){return Err(Error::RegistryMismatch)}
    if b[80..112]!=catalog.policy_fingerprint(){return Err(Error::PolicyMismatch)}
    let end=b.len()-4;
    if slots::crc32(&b[..end])!=u32::from_le_bytes(b[end..].try_into().unwrap()){return Err(Error::Checksum)}
    let (world,next)=record(&b[..end],HEADER,b"VXS2",seq,TYPED_BYTES,TYPED_BYTES)?;
    let (inventory,next)=record(&b[..end],next,b"NMIN",seq,MIN_INVENTORY,MAX_INVENTORY)?;
    if next!=end{return Err(Error::Length)}
    Ok(Parts{info:Info{slot,generation:seq,inventory_bytes:inventory.len()},world,inventory})
}
/// Checked metadata only. Runs both existing inner codecs rather than
/// trusting their lengths/outer checksum. Allocates only the validated
/// temporary world, drops it before returning, never installs any state.
pub fn validate(slot:u8,pack:&Pack,catalog:&Catalog,b:&[u8])->R<Info>{
    let p=parts(slot,pack,catalog,b)?;
    Inventory::load(pack,p.inventory)?;
    slots::validate_snapshot(slot,p.world,catalog)?;
    Ok(p.info)
}
fn add_record(b:&mut Vec<u8>,kind:&[u8;4],seq:u64,p:&[u8]){
    b.extend_from_slice(kind);b.extend_from_slice(&(p.len()as u32).to_le_bytes());
    b.extend_from_slice(&seq.to_le_bytes());b.extend_from_slice(p)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Placement{pub generation:u64,pub remaining:u16}
/// Immutable exact item→approved material selection. Private fields prevent
/// mixing raw IDs or retargeting another item without canonical rebinding.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct PlacementToken{item:BoundItem,material:BoundMaterial}
/// One current world and its finite inventory. Private ownership prevents
/// mutable escapement/independent publication while under this transaction.
/// A single persistent generation binds both, unlike process local revisions.
pub struct Session{world:PlayableTypedWorld,inventory:Inventory,seq:u64}
impl Session{
    /// Explicit initial assignment of a validated pack inventory to one
    /// typed slot. Old NMIN itself has no slot identity; do not infer previous
    /// ownership or reuse an inventory across slots from NMIN alone.
    pub fn new(pack:&Pack,world:PlayableTypedWorld,inventory:Inventory)->R<Self>{
        typed(world.slot())?;exact_pack(pack,world.catalog())?;
        if inventory.fingerprint()!=pack.fingerprint(){return Err(Error::PackMismatch)}
        Ok(Self{world,inventory,seq:1})
    }
    pub fn load(slot:u8,pack:&Pack,catalog:Catalog,b:&[u8])->R<Self>{
        let p=parts(slot,pack,&catalog,b)?;
        let inventory=Inventory::load(pack,p.inventory)?;
        let world=PlayableTypedWorld::from_snapshot(slot,p.world,catalog)?;
        Ok(Self{world,inventory,seq:p.info.generation})
    }
    pub fn slot(&self)->u8{self.world.slot()}
    pub fn generation(&self)->u64{self.seq}
    pub fn world(&self)->&PlayableTypedWorld{&self.world}
    pub fn inventory(&self)->&Inventory{&self.inventory}
    /// Place exactly ONE approved full solid cube item into checked empty
    /// target. This is not player reach/collision/physics; the caller must
    /// validate player geometry and action before an actual game integration.
    ///
    /// Prepare all fallible inventory work in a 304B inline clone. Current
    /// world edit is checked and changes exactly one cell or returns unchanged.
    /// After it succeeds, only infallible local inventory move + generation
    /// assignment occur. No external effects or panicking callback in commit.
    pub fn place(&mut self,pack:&Pack,item:BoundItem,x:i32,y:i32,z:i32)->R<Placement>{
        let next=self.target(pack,x,y,z)?;
        let token=self.bind_checked(pack,item)?;
        self.commit_place(pack,token,x,y,z,next)
    }
    /// Explicit canonical validation once on item selection; not a reservation
    /// or inventory permission. Token can remain selected after stock expires.
    pub fn bind_placement(&self,pack:&Pack,item:BoundItem)->R<PlacementToken>{
        exact_pack(pack,self.world.catalog())?;
        self.bind_checked(pack,item)
    }
    fn bind_checked(&self,pack:&Pack,item:BoundItem)->R<PlacementToken>{
        let material=self.world.catalog().bind_item(pack,item)?;
        if !self.world.catalog().material(material)?.solid{return Err(Error::NotSolid)}
        Ok(PlacementToken{item,material})
    }
    /// Fast selected route. Revalidate live target/generation, exact pack and
    /// current catalog policy. Inventory remove checks the BoundItem's pack
    /// and live count. Existing world edit checks current policy/revision.
    pub fn place_bound(&mut self,pack:&Pack,token:PlacementToken,x:i32,y:i32,z:i32)->R<Placement>{
        let next=self.target(pack,x,y,z)?;
        if !self.world.catalog().material(token.material)?.solid{return Err(Error::NotSolid)}
        self.commit_place(pack,token,x,y,z,next)
    }
    fn target(&self,pack:&Pack,x:i32,y:i32,z:i32)->R<u64>{
        exact_pack(pack,self.world.catalog())?;
        let next=self.seq.checked_add(1).ok_or(Error::GenerationLimit)?;
        let before=self.world.get_raw(x,y,z).ok_or(Error::Bounds)?;
        if before!=self.world.air_raw(){return Err(Error::Occupied)}
        Ok(next)
    }
    fn commit_place(&mut self,pack:&Pack,token:PlacementToken,x:i32,y:i32,z:i32,next:u64)->R<Placement>{
        let mut inv=self.inventory.clone();
        inv.remove(pack,token.item,1)?;
        let remaining=inv.total(pack,token.item)?;
        if !self.world.edit(x,y,z,token.material)?{return Err(Error::NoChange)}
        self.inventory=inv;self.seq=next;
        Ok(Placement{generation:next,remaining})
    }
    /// Actual declared recipe, inventory-only transaction, one paired
    /// generation. Existing manifest/Inventory validate all inputs/output.
    pub fn craft_named(&mut self,pack:&Pack,name:&str)->R<crafting::CraftResult>{
        exact_pack(pack,self.world.catalog())?;
        let next=self.seq.checked_add(1).ok_or(Error::GenerationLimit)?;
        let mut inventory=self.inventory.clone();
        let result=inventory.craft_named(pack,name)?;
        self.inventory=inventory;self.seq=next;Ok(result)
    }
    /// Explicit destructive prototype removal: NO item drop/refund/grant.
    /// This is not survival mining. Existing controller must validate reach.
    /// Empty/noop and failure leave inventory/world/generation untouched.
    pub fn remove_no_drop(&mut self,pack:&Pack,x:i32,y:i32,z:i32)->R<bool>{
        exact_pack(pack,self.world.catalog())?;
        let old=self.world.get_raw(x,y,z).ok_or(Error::Bounds)?;
        if old==self.world.air_raw(){return Ok(false)}
        let next=self.seq.checked_add(1).ok_or(Error::GenerationLimit)?;
        let air=self.world.catalog().bind_legacy(0)?;
        if !self.world.edit(x,y,z,air)?{return Err(Error::NoChange)}
        self.seq=next;Ok(true)
    }
    /// One complete deterministic wire buffer. No user paths, file writes,
    /// individual component persistence or serialization of changing state.
    pub fn save(&self)->R<Vec<u8>>{
        let c=self.world.catalog();
        if self.inventory.fingerprint()!=c.pack_fingerprint(){return Err(Error::PackMismatch)}
        let w=self.world.save()?;let inv=self.inventory.save();
        let mut b=Vec::with_capacity(HEADER+2*RECORD_HEADER+w.len()+inv.len()+4);
        b.extend_from_slice(b"NWP1");b.extend_from_slice(&[1,self.slot(),0,0]);
        b.extend_from_slice(&self.seq.to_le_bytes());b.extend_from_slice(&c.pack_fingerprint());
        b.extend_from_slice(&c.registry_fingerprint());b.extend_from_slice(&c.policy_fingerprint());
        add_record(&mut b,b"VXS2",self.seq,&w);add_record(&mut b,b"NMIN",self.seq,&inv);
        let crc=slots::crc32(&b);b.extend_from_slice(&crc.to_le_bytes());Ok(b)
    }
}
