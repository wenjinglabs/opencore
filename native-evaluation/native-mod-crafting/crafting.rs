// SPDX-License-Identifier: Apache-2.0
//! Bounded, original pack-scoped inventory/crafting transaction experiment.
//! No Java/plugin execution, gameplay hooks, APK or global item-ID coercion.
use crate::manifest::{self,BoundItem,Pack,PackItemId,Recipe};
pub const MAX_SLOTS:usize=64;
pub const MAX_AGGREGATE:u16=(MAX_SLOTS as u16)*64;
const HEADER:usize=40;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{PackMismatch,UnknownItem,SlotLimit,SlotRange,Count,Insufficient,NoRoom,NoRecipe,
    InvalidRecipe,Manifest(manifest::Error),Length,Header,Checksum,SlotEncoding}
type R<T>=Result<T,Error>;
impl From<manifest::Error> for Error{
    fn from(e:manifest::Error)->Self{match e{
        manifest::Error::PackMismatch=>Self::PackMismatch,manifest::Error::UnknownItem=>Self::UnknownItem,
        manifest::Error::Count=>Self::Count,_=>Self::Manifest(e)
    }}
}
#[repr(C)]
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
struct Slot{raw:u16,count:u8,reserved:u8}
const _:()=assert!(size_of::<Slot>()==4);
impl Slot{
    const EMPTY:Self=Self{raw:0,count:0,reserved:0};
    fn empty(self)->bool{self.count==0}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Stack{pub item:BoundItem,pub count:u8}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct CraftResult{pub output:BoundItem,pub count:u8,pub consumed:u16}
/// Optional indexed path is an experiment: default remains deterministic scan.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum CraftPath{Scan,Indexed}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Inventory{fingerprint:[u8;32],slots:[Slot;MAX_SLOTS],len:u8,revision:u64}
impl Inventory{
    pub fn new(pack:&Pack,len:usize)->R<Self>{
        if len>MAX_SLOTS{return Err(Error::SlotLimit)}
        Ok(Self{fingerprint:pack.fingerprint(),slots:[Slot::EMPTY;MAX_SLOTS],len:len as u8,revision:1})
    }
    /// Explicit initial placement constructor. Every supplied item is checked
    /// against the target pack fingerprint and per-item stack limit.
    pub fn from_slots(pack:&Pack,initial:&[Option<Stack>])->R<Self>{
        let mut inv=Self::new(pack,initial.len())?;
        for (i,stack) in initial.iter().enumerate(){
            if let Some(s)=stack{
                let (raw,limit)=inv.item(pack,s.item)?;
                if s.count==0||s.count>limit{return Err(Error::Count)}
                inv.slots[i]=Slot{raw,count:s.count,reserved:0};
            }
        }
        Ok(inv)
    }
    pub fn fingerprint(&self)->[u8;32]{self.fingerprint}
    pub fn len(&self)->usize{self.len as usize}
    pub fn is_empty(&self)->bool{self.slots[..self.len()].iter().all(|s|s.empty())}
    pub fn revision(&self)->u64{self.revision}
    /// Fixed inline storage; includes inactive reserved slots and one pack
    /// identity. Does not represent process memory/registry or stack scratch.
    pub fn object_bytes()->usize{size_of::<Self>()}
    pub fn slot_array_bytes()->usize{size_of::<[Slot;MAX_SLOTS]>()}
    fn pack(&self,pack:&Pack)->R<()>{if self.fingerprint==pack.fingerprint(){Ok(())}else{Err(Error::PackMismatch)}}
    fn item(&self,pack:&Pack,item:BoundItem)->R<(u16,u8)>{
        self.pack(pack)?;let meta=pack.item(item)?;Ok((meta.id.raw(),meta.max_stack))
    }
    pub fn bind_raw(&self,pack:&Pack,raw:u16)->R<BoundItem>{
        self.pack(pack)?;Ok(pack.bind_item_raw(raw,self.fingerprint)?)
    }
    pub fn get_slot(&self,pack:&Pack,i:usize)->R<Option<Stack>>{
        self.pack(pack)?;if i>=self.len(){return Err(Error::SlotRange)}
        let s=self.slots[i];if s.empty(){return Ok(None)}
        Ok(Some(Stack{item:self.bind_raw(pack,s.raw)?,count:s.count}))
    }
    pub fn total(&self,pack:&Pack,item:BoundItem)->R<u16>{
        let(raw,_)=self.item(pack,item)?;
        Ok(self.slots[..self.len()].iter().filter(|s|s.raw==raw).map(|s|u16::from(s.count)).sum())
    }
    fn check_count(n:u16)->R<()>{if n==0||n>MAX_AGGREGATE{Err(Error::Count)}else{Ok(())}}
    fn commit(&mut self,slots:[Slot;MAX_SLOTS]){
        debug_assert_ne!(self.slots,slots);
        self.slots=slots;self.revision=self.revision.wrapping_add(1);
    }
    pub fn insert(&mut self,pack:&Pack,item:BoundItem,count:u16)->R<()>{
        let (raw,limit)=self.item(pack,item)?;Self::check_count(count)?;
        let mut plan=self.slots;
        if !put(&mut plan[..self.len()],raw,limit,count){return Err(Error::NoRoom)}
        self.commit(plan);Ok(())
    }
    pub fn remove(&mut self,pack:&Pack,item:BoundItem,count:u16)->R<()>{
        let (raw,_)=self.item(pack,item)?;Self::check_count(count)?;
        let mut plan=self.slots;
        if !pull(&mut plan[..self.len()],raw,count){return Err(Error::Insufficient)}
        self.commit(plan);Ok(())
    }
    /// Both plans are local until both succeed. Rust exclusive borrows prevent
    /// aliasing source and destination; no arbitrary script/callback in commit.
    pub fn transfer_to(&mut self,dst:&mut Self,pack:&Pack,item:BoundItem,count:u16)->R<u16>{
        let (raw,limit)=self.item(pack,item)?;dst.item(pack,item)?;Self::check_count(count)?;
        let(mut src_plan,mut dst_plan)=(self.slots,dst.slots);
        if !pull(&mut src_plan[..self.len()],raw,count){return Err(Error::Insufficient)}
        if !put(&mut dst_plan[..dst.len()],raw,limit,count){return Err(Error::NoRoom)}
        self.commit(src_plan);dst.commit(dst_plan);Ok(count)
    }
    /// Craft only an exact one-craft input multiset declared by the pack.
    pub fn craft_exact(&mut self,pack:&Pack,inputs:&[(BoundItem,u8)])->R<CraftResult>{
        self.pack(pack)?;
        let recipe=pack.match_shapeless(inputs)?.ok_or(Error::NoRecipe)?;
        self.craft_validated(pack,recipe,CraftPath::Scan)
    }
    pub fn craft_named(&mut self,pack:&Pack,name:&str)->R<CraftResult>{self.craft_named_path(pack,name,CraftPath::Scan)}
    pub fn craft_named_path(&mut self,pack:&Pack,name:&str,path:CraftPath)->R<CraftResult>{
        self.pack(pack)?;
        let recipe=pack.recipe_by_name(name).ok_or(Error::NoRecipe)?;
        self.craft_validated(pack,recipe,path)
    }
    fn craft_validated(&mut self,pack:&Pack,recipe:&Recipe,path:CraftPath)->R<CraftResult>{
        let(out,count)=recipe.output;
        let output=self.bind_raw(pack,out.raw())?;
        let(out_raw,out_limit)=self.item(pack,output)?;
        // Defensive exact subset sanity; Pack's immutable recipe DAG prohibits
        // same input/output and duplicated ingredient IDs.
        if count==0||count>out_limit||recipe.ingredients.is_empty()||recipe.ingredients.len()>manifest::MAX_INGREDIENTS
            ||recipe.ingredients.windows(2).any(|p|p[0].0>=p[1].0){return Err(Error::InvalidRecipe)}
        let mut consumed=0u16;
        for &(id,n)in &recipe.ingredients{
            let bound=self.bind_raw(pack,id.raw())?;
            let(raw,max)=self.item(pack,bound)?;
            if raw==out_raw||n==0||n>max{return Err(Error::InvalidRecipe)}
            consumed+=u16::from(n);
        }
        let mut plan=self.slots;let active=&mut plan[..self.len()];
        let ok=match path{
            CraftPath::Scan=>recipe.ingredients.iter().all(|&(id,n)|pull(active,id.raw(),u16::from(n))),
            CraftPath::Indexed=>pull_indexed(active,&recipe.ingredients),
        };
        if !ok{return Err(Error::Insufficient)}
        // Plan output after consumption: a freed input slot may hold output.
        // If capacity insufficient even after that, no logical state changes.
        if !put(active,out_raw,out_limit,u16::from(count)){return Err(Error::NoRoom)}
        self.commit(plan);Ok(CraftResult{output,count,consumed})
    }
    /// NMIN v1 checked snapshot: exact slot order, one pack fingerprint,
    /// raw u16LE+count+zero reserved per slot, CRC32 (not authentication).
    pub fn save(&self)->Vec<u8>{
        let mut bytes=Vec::with_capacity(HEADER+4*self.len()+4);
        bytes.extend_from_slice(b"NMIN");bytes.extend_from_slice(&[1,0,self.len,0]);
        bytes.extend_from_slice(&self.fingerprint);
        for s in &self.slots[..self.len()]{bytes.extend_from_slice(&s.raw.to_le_bytes());bytes.extend_from_slice(&[s.count,0]);}
        let crc=crc32(&bytes);bytes.extend_from_slice(&crc.to_le_bytes());bytes
    }
    pub fn load(pack:&Pack,bytes:&[u8])->R<Self>{
        if bytes.len()<HEADER+4||bytes.len()>HEADER+4*MAX_SLOTS+4{return Err(Error::Length)}
        if bytes[..6]!=[b'N',b'M',b'I',b'N',1,0]||bytes[7]!=0{return Err(Error::Header)}
        let len=bytes[6]as usize;if len>MAX_SLOTS{return Err(Error::SlotLimit)}
        if bytes.len()!=HEADER+4*len+4{return Err(Error::Length)}
        if bytes[8..40]!=pack.fingerprint(){return Err(Error::PackMismatch)}
        let end=bytes.len()-4;
        if crc32(&bytes[..end])!=u32::from_le_bytes(bytes[end..].try_into().unwrap()){return Err(Error::Checksum)}
        let mut inventory=Self::new(pack,len)?;
        for(i,r)in bytes[HEADER..end].chunks_exact(4).enumerate(){
            let raw=u16::from_le_bytes(r[..2].try_into().unwrap());let count=r[2];
            if r[3]!=0||(raw==0)!=(count==0){return Err(Error::SlotEncoding)}
            if raw==0{continue}
            let item=inventory.bind_raw(pack,raw)?;let(_,limit)=inventory.item(pack,item)?;
            if count>limit{return Err(Error::Count)}
            inventory.slots[i]=Slot{raw,count,reserved:0};
        }Ok(inventory)
    }
    /// Explicit same-slot-count restore. No mutation on bad/mismatched input.
    pub fn restore(&mut self,pack:&Pack,bytes:&[u8])->R<bool>{
        self.pack(pack)?;let next=Self::load(pack,bytes)?;
        if next.len!=self.len{return Err(Error::SlotLimit)}
        if next.slots==self.slots{return Ok(false)}
        self.commit(next.slots);Ok(true)
    }
}
#[inline]fn take(s:&mut Slot,n:u16)->u16{
    let take=n.min(u16::from(s.count));s.count-=take as u8;if s.count==0{*s=Slot::EMPTY}take
}
#[inline]fn pull(slots:&mut [Slot],raw:u16,mut need:u16)->bool{
    for s in slots{if s.raw==raw{need-=take(s,need);if need==0{return true}}}
    false
}
/// Ephemeral masks indexed by exact recipe ingredient (not whole pack IDs).
/// Membership computed once from original plan. Ingredients unique, output
/// not among them, so consuming one ingredient cannot invalidate another mask.
fn pull_indexed(slots:&mut [Slot],ingredients:&[(PackItemId,u8)])->bool{
    let mut masks=[0u64;manifest::MAX_INGREDIENTS];
    for (i,s)in slots.iter().enumerate(){
        if s.empty(){continue}
        if let Ok(j)=ingredients.binary_search_by_key(&s.raw,|x|x.0.raw()){masks[j]|=1u64<<i;}
    }
    for (j,&(_,n)) in ingredients.iter().enumerate(){
        let mut need=u16::from(n);let mut mask=masks[j];
        while mask!=0{
            let i=mask.trailing_zeros()as usize;mask&=mask-1;
            need-=take(&mut slots[i],need);if need==0{break}
        }
        if need>0{return false}
    }true
}
#[inline]fn put(slots:&mut [Slot],raw:u16,limit:u8,mut rest:u16)->bool{
    for s in slots.iter_mut(){
        if s.raw==raw{let q=rest.min(u16::from(limit-s.count));s.count+=q as u8;rest-=q;if rest==0{return true}}
    }
    for s in slots{
        if s.empty(){let q=rest.min(u16::from(limit));*s=Slot{raw,count:q as u8,reserved:0};rest-=q;if rest==0{return true}}
    }false
}
fn crc32(bytes:&[u8])->u32{
    let mut s=!0u32;for &b in bytes{s^=b as u32;for _ in 0..8{s=(s>>1)^(0xedb88320&0u32.wrapping_sub(s&1));}}!s
}
