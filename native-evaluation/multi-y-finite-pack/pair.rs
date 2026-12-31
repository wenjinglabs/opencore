// SPDX-License-Identifier: Apache-2.0
//! Distinct checked NWP2 snapshot. Only a complete SWD2 + NMIN pair is
//! returned/loaded. No independent publication or claim of durable save.
use crate::{manifest::{self,Pack,BoundItem,ItemKind},crafting::{self,Inventory},owner::Registry,adapter::ORIGINAL,delta::{self,Delta,Identity,Limits},generator,digest::Sha256};
#[path="crc-swd2.rs"]mod crc;

pub const HEADER:usize=196;
pub const RECORD_HEADER:usize=16;
const MIN_DELTA:usize=108;
const MIN_INV:usize=44;
const MAX_INV:usize=MIN_INV+4*crafting::MAX_SLOTS;
pub const MIN_BYTES:usize=HEADER+2*RECORD_HEADER+MIN_DELTA+MIN_INV+4;
pub const MAX_BYTES:usize=HEADER+2*RECORD_HEADER+generator::MAX_SAVE_WIRE+MAX_INV+4;
pub const MATERIAL:u8=7;
const ITEM:&str="native_demo:amber_tile";
const STATE:&str="native_demo:amber_tile\tfinish=matte";
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{
    PackMismatch,RegistryMismatch,Policy,UnknownItem,UnsupportedItem,Identity,Length,Header,Checksum,Record,Generation,Allocation,
    Manifest(manifest::Error),Inventory(crafting::Error),Delta(delta::Error),
}
type R<T>=Result<T,Error>;
impl From<manifest::Error> for Error{fn from(e:manifest::Error)->Self{match e{manifest::Error::PackMismatch=>Self::PackMismatch,manifest::Error::UnknownItem=>Self::UnknownItem,_=>Self::Manifest(e)}}}
impl From<crafting::Error> for Error{fn from(e:crafting::Error)->Self{Self::Inventory(e)}}
impl From<delta::Error> for Error{fn from(e:delta::Error)->Self{Self::Delta(e)}}

/// Explicit single approved item mapping, never raw identifiers cast
/// between Pack.registry and the original scene's storage-only registry.
#[derive(Clone,Copy)]pub(crate) struct Policy{pack:[u8;32],pack_registry:[u8;32],scene_registry:[u8;32],fingerprint:[u8;32],item:BoundItem}
impl Policy{
 pub(crate) fn new(pack:&Pack,reg:&Registry)->R<Self>{
  if ORIGINAL[MATERIAL as usize]!=STATE{return Err(Error::Policy)}
  let target=reg.parse_line(STATE).map_err(|_|Error::Policy)?;
  if reg.canonical(target)!=Some(STATE){return Err(Error::Policy)}
  let item=pack.item_by_name(ITEM).ok_or(Error::Policy)?;
  let meta=pack.item(item)?;
  let ItemKind::BlockState(state)=meta.kind else{return Err(Error::Policy)};
  if meta.name!=ITEM||pack.registry().canonical(state)!=Some(STATE){return Err(Error::Policy)}
  let p=pack.fingerprint();let pr=pack.registry().fingerprint();let sr=reg.fingerprint();
  let mut h=Sha256::new();
  h.update(b"OpenCore NWP2 original finite cube policy v1\0one approved item; one stock per placement; removal no drop; named exact recipe\0");
  h.update(&p);h.update(&pr);h.update(&sr);h.update(ITEM.as_bytes());h.update(b"\0");h.update(STATE.as_bytes());h.update(b"\0");h.update(&[MATERIAL]);
  Ok(Self{pack:p,pack_registry:pr,scene_registry:sr,fingerprint:h.finish(),item})
 }
 pub(crate) fn bind(&self,p:&Pack,item:BoundItem)->R<BoundItem>{
  if p.fingerprint()!=self.pack||p.registry().fingerprint()!=self.pack_registry{return Err(Error::PackMismatch)}
  let meta=p.item(item)?;
  if item!=self.item||meta.name!=ITEM{return Err(Error::UnsupportedItem)}
  let ItemKind::BlockState(state)=meta.kind else{return Err(Error::UnsupportedItem)};
  if p.registry().canonical(state)!=Some(STATE){return Err(Error::UnsupportedItem)}
  Ok(item)
 }
 pub(crate) fn verify_identity(&self,id:Identity)->R<()>{
  if id.registry!=self.scene_registry{return Err(Error::RegistryMismatch)}
  if id.generator!=generator::GENERATOR_FINGERPRINT||id.world==[0;16]{return Err(Error::Identity)}
  Ok(())
 }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Info{pub generation:u64,pub delta_revision:u64,pub entries:usize,pub inventory_slots:usize,pub inventory_bytes:usize}
pub(crate) struct Decoded{pub(crate) info:Info,pub(crate) delta:Delta,pub(crate) inventory:Inventory}
fn u32_at(b:&[u8])->u32{u32::from_le_bytes(b.try_into().unwrap())}
fn u64_at(b:&[u8])->u64{u64::from_le_bytes(b.try_into().unwrap())}
fn record<'a>(b:&'a[u8],start:usize,kind:&[u8;4],generation:u64,min:usize,max:usize)->R<(&'a[u8],usize)>{
 let h_end=start.checked_add(RECORD_HEADER).ok_or(Error::Length)?;
 let head=b.get(start..h_end).ok_or(Error::Length)?;
 if &head[..4]!=kind{return Err(Error::Record)}
 let len=u32_at(&head[4..8])as usize;
 if !(min..=max).contains(&len){return Err(Error::Length)}
 if u64_at(&head[8..16])!=generation{return Err(Error::Generation)}
 let end=h_end.checked_add(len).ok_or(Error::Length)?;
 Ok((b.get(h_end..end).ok_or(Error::Length)?,end))
}
fn add_record(out:&mut Vec<u8>,kind:&[u8;4],generation:u64,bytes:&[u8]){
 out.extend_from_slice(kind);out.extend_from_slice(&(bytes.len()as u32).to_le_bytes());out.extend_from_slice(&generation.to_le_bytes());out.extend_from_slice(bytes);
}
pub(crate) fn decode(p:&Pack,policy:&Policy,id:Identity,limits:Limits,b:&[u8])->R<Decoded>{
 policy.verify_identity(id)?;
 generator::check_limits(limits)?;
 if !(MIN_BYTES..=MAX_BYTES).contains(&b.len()){return Err(Error::Length)}
 if b[..8]!=[b'N',b'W',b'P',b'2',2,0,0,0]{return Err(Error::Header)}
 let generation=u64_at(&b[8..16]);if generation==0{return Err(Error::Generation)}
 if p.fingerprint()!=policy.pack||b[16..48]!=policy.pack{return Err(Error::PackMismatch)}
 if p.registry().fingerprint()!=policy.pack_registry||b[48..80]!=policy.pack_registry||b[164..196]!=id.registry{return Err(Error::RegistryMismatch)}
 if b[80..112]!=policy.fingerprint{return Err(Error::Policy)}
 if b[112..128]!=id.world||b[128..132]!=id.seed.to_le_bytes()||b[132..164]!=id.generator{return Err(Error::Identity)}
 let end=b.len()-4;if crc::checksum(&b[..end])!=u32_at(&b[end..]){return Err(Error::Checksum)}
 let (world,next)=record(&b[..end],HEADER,b"SWD2",generation,MIN_DELTA,generator::MAX_SAVE_WIRE)?;
 let (inventory,next)=record(&b[..end],next,b"NMIN",generation,MIN_INV,MAX_INV)?;
 if next!=end{return Err(Error::Length)}
 // Both inner checked codecs; fail closed if either component invalid.
 let inv=Inventory::load(p,inventory)?;
 let delta=Delta::decode(world,id,limits,&generator::base)?;
 if delta.revision()>generation{return Err(Error::Generation)}
 let info=Info{generation,delta_revision:delta.revision(),entries:delta.entries().len(),inventory_slots:inv.len(),inventory_bytes:inventory.len()};
 Ok(Decoded{info,delta,inventory:inv})
}
pub fn validate(p:&Pack,reg:&Registry,seed:i32,world:[u8;16],limits:Limits,b:&[u8])->R<Info>{
 let id=generator::identity(reg,seed,world)?;let policy=Policy::new(p,reg)?;
 Ok(decode(p,&policy,id,limits,b)?.info)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct SnapshotMemory{pub delta_backing:usize,pub inner_delta_capacity:usize,pub inner_inventory_capacity:usize,pub outer_capacity:usize,pub named_external_peak:usize}
pub(crate) fn encode(p:&Pack,policy:&Policy,generation:u64,delta:&Delta,inventory:&Inventory)->R<(Vec<u8>,SnapshotMemory)>{
 let id=delta.identity();policy.verify_identity(id)?;
 if p.fingerprint()!=policy.pack||inventory.fingerprint()!=policy.pack{return Err(Error::PackMismatch)}
 if generation==0||generation<delta.revision(){return Err(Error::Generation)}
 let w=delta.encode(&generator::base)?;let inv=inventory.save();
 if !(MIN_DELTA..=generator::MAX_SAVE_WIRE).contains(&w.len())||w.capacity()>generator::MAX_SAVE_WIRE||
    !(MIN_INV..=MAX_INV).contains(&inv.len())||inv.capacity()>MAX_INV{return Err(Error::Length)}
 let size=HEADER+2*RECORD_HEADER+w.len()+inv.len()+4;
 let mut out=Vec::new();out.try_reserve_exact(size).map_err(|_|Error::Allocation)?;
 if out.capacity()>MAX_BYTES{return Err(Error::Allocation)}
 out.extend_from_slice(b"NWP2");out.extend_from_slice(&[2,0,0,0]);
 out.extend_from_slice(&generation.to_le_bytes());out.extend_from_slice(&policy.pack);
 out.extend_from_slice(&policy.pack_registry);out.extend_from_slice(&policy.fingerprint);
 out.extend_from_slice(&id.world);out.extend_from_slice(&id.seed.to_le_bytes());
 out.extend_from_slice(&id.generator);out.extend_from_slice(&id.registry);
 debug_assert_eq!(out.len(),HEADER);
 add_record(&mut out,b"SWD2",generation,&w);add_record(&mut out,b"NMIN",generation,&inv);
 out.extend_from_slice(&crc::checksum(&out).to_le_bytes());debug_assert_eq!(out.len(),size);
 let m=SnapshotMemory{delta_backing:delta.backing(),inner_delta_capacity:w.capacity(),inner_inventory_capacity:inv.capacity(),
   outer_capacity:out.capacity(),named_external_peak:w.capacity()+inv.capacity()+out.capacity()};
 Ok((out,m))
}
