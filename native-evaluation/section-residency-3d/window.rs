// SPDX-License-Identifier: Apache-2.0
//! Isolated 3D signed slot planner with exact toroidal indexing. Metadata
//! only, not loaded game payloads or a replacement for the 2D Owner.
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Hash)]
pub struct Key{pub x:i32,pub y:i32,pub z:i32}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Bounds,Budget,Dirty,Pinned,Stale,Missing,Duplicate,Overflow,Invariant,Allocation,NoChange,SaveMismatch}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Shape{r:u8,h:u8}
impl Shape{
    pub fn new(r:u8,h:u8)->Result<Self,Error>{if r>3||!(1..=8).contains(&h){return Err(Error::Bounds)}Ok(Self{r,h})}
    pub fn count(self)->usize{let s=2*self.r as usize+1;s*s*self.h as usize}
    fn side(self)->i32{2*i32::from(self.r)+1}
    fn index(self,k:Key)->usize{
        let s=self.side();((k.y.rem_euclid(i32::from(self.h))*s+k.z.rem_euclid(s))*s+k.x.rem_euclid(s))as usize
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Frame{shape:Shape,x:i32,z:i32,y:i32}
impl Frame{
    pub fn new(shape:Shape,x:i32,z:i32,y:i32)->Result<Self,Error>{
        let r=i32::from(shape.r);
        // Original bounded origin domain and conservative vertical band.
        if !(-1_875_000+r..=1_875_000-r).contains(&x)||!(-1_875_000+r..=1_875_000-r).contains(&z)||!(-64..=63-i32::from(shape.h)+1).contains(&y){return Err(Error::Bounds)}
        Ok(Self{shape,x,z,y})
    }
    pub fn contains(self,k:Key)->bool{
        let r=i32::from(self.shape.r);(self.x-r..=self.x+r).contains(&k.x)&&(self.z-r..=self.z+r).contains(&k.z)&&(self.y..self.y+i32::from(self.shape.h)).contains(&k.y)
    }
    pub fn keys(self)->impl Iterator<Item=Key>{
        let r=i32::from(self.shape.r);
        (self.x-r..=self.x+r).flat_map(move|x|(self.y..self.y+i32::from(self.shape.h)).flat_map(move|y|(self.z-r..=self.z+r).map(move|z|Key{x,y,z})))
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Entry{pub owner_id:u64,pub key:Key,pub generation:u64,pub revision:u64,pub metadata_revision:u64,pub dirty:bool,pub pinned:bool,pub payload_tag:u32}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Ticket{owner_id:u64,id:u64,epoch:u64}
struct Pending{ticket:Ticket,target:Frame,enter:Vec<Key>,staged:Vec<Option<u32>>}
pub struct Window{owner_id:u64,frame:Frame,slots:Vec<Option<Entry>>,epoch:u64,next:u64,next_generation:u64,cap:usize,peak_pending_backing:usize,pending:Option<Pending>}
static NEXT_OWNER:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
impl Window{
    /// Initial synthetic payload tags supplied in exact Frame::keys order.
    pub fn new(frame:Frame,tags:&[u32],cap:usize)->Result<Self,Error>{
        let n=frame.shape.count();if tags.len()!=n{return Err(Error::Missing)}if cap<n||cap>2*392{return Err(Error::Budget)}
        let owner_id=NEXT_OWNER.fetch_update(std::sync::atomic::Ordering::Relaxed,std::sync::atomic::Ordering::Relaxed,|v|v.checked_add(1)).map_err(|_|Error::Overflow)?;
        let mut slots=Vec::new();slots.try_reserve_exact(n).map_err(|_|Error::Allocation)?;if slots.capacity()>392{return Err(Error::Budget)}slots.resize(n,None);
        for (i,(k,&tag)) in frame.keys().zip(tags).enumerate(){let at=frame.shape.index(k);if slots[at].is_some(){return Err(Error::Invariant)}slots[at]=Some(Entry{owner_id,key:k,generation:i as u64+1,revision:1,metadata_revision:1,dirty:false,pinned:false,payload_tag:tag})}
        Ok(Self{owner_id,frame,slots,epoch:1,next:1,next_generation:n as u64+1,cap,peak_pending_backing:0,pending:None})
    }
    pub fn frame(&self)->Frame{self.frame}
    pub fn epoch(&self)->u64{self.epoch}
    pub fn get(&self,k:Key)->Option<Entry>{
        if !self.frame.contains(k){return None}
        self.slots[self.frame.shape.index(k)].filter(|e|e.owner_id==self.owner_id&&e.key==k)
    }
    pub fn backing(&self)->usize{self.slots.capacity()*size_of::<Option<Entry>>()}
    pub fn peak_pending_backing(&self)->usize{self.peak_pending_backing}
    pub fn pending_backing(&self)->usize{self.pending.as_ref().map_or(0,|p|p.enter.capacity()*size_of::<Key>()+p.staged.capacity()*size_of::<Option<u32>>())}
    /// Synthetic metadata edit only. Actual payload/data integrity and
    /// durable bytes belong to a future exact owner. No bare clean flag.
    pub fn edit_payload(&mut self,expected:Entry,tag:u32)->Result<Entry,Error>{
        let e=self.get(expected.key).ok_or(Error::Missing)?;if e!=expected{return Err(Error::Stale)}
        if e.payload_tag==tag{return Ok(e)}
        let epoch=self.epoch.checked_add(1).ok_or(Error::Overflow)?;
        let revision=e.revision.checked_add(1).ok_or(Error::Overflow)?;
        let metadata_revision=e.metadata_revision.checked_add(1).ok_or(Error::Overflow)?;
        let n=Entry{dirty:true,payload_tag:tag,revision,metadata_revision,..e};self.slots[self.frame.shape.index(e.key)]=Some(n);self.epoch=epoch;self.pending=None;Ok(n)
    }
    /// Synthetic readback-tag comparison, not durable actual bytes or
    /// cryptographic proof; never use this metadata planner alone to save.
    pub fn acknowledge(&mut self,expected:Entry,readback_tag:u32)->Result<Entry,Error>{
        let e=self.get(expected.key).ok_or(Error::Missing)?;if e!=expected{return Err(Error::Stale)}
        if e.payload_tag!=readback_tag{return Err(Error::SaveMismatch)}if !e.dirty{return Ok(e)}
        let epoch=self.epoch.checked_add(1).ok_or(Error::Overflow)?;
        let metadata_revision=e.metadata_revision.checked_add(1).ok_or(Error::Overflow)?;
        let n=Entry{dirty:false,metadata_revision,..e};self.slots[self.frame.shape.index(e.key)]=Some(n);self.epoch=epoch;self.pending=None;Ok(n)
    }
    pub fn set_pin(&mut self,expected:Entry,pin:bool)->Result<Entry,Error>{
        let e=self.get(expected.key).ok_or(Error::Missing)?;if e!=expected{return Err(Error::Stale)}
        if e.pinned==pin{return Ok(e)}
        let epoch=self.epoch.checked_add(1).ok_or(Error::Overflow)?;
        let metadata_revision=e.metadata_revision.checked_add(1).ok_or(Error::Overflow)?;
        let n=Entry{pinned:pin,metadata_revision,..e};self.slots[self.frame.shape.index(e.key)]=Some(n);self.epoch=epoch;self.pending=None;Ok(n)
    }
    /// Begin no hidden eviction or implicit dirty clean. Fixed shape
    /// per Window; explicit reconstruction required to change dimensions.
    pub fn begin(&mut self,target:Frame)->Result<Ticket,Error>{
        if target.shape!=self.frame.shape{return Err(Error::Bounds)}if target==self.frame{return Err(Error::NoChange)}
        for e in self.slots.iter().flatten(){if !target.contains(e.key){if e.dirty{return Err(Error::Dirty)}if e.pinned{return Err(Error::Pinned)}}}
        let count=target.keys().filter(|&k|!self.frame.contains(k)).count();
        // Prior staged synthetic payloads must coexist until a successful
        // supersession. Preflight old resident + old staged + all newly
        // requested payloads (counts, not actual payload bytes).
        let old_staged=self.pending.as_ref().map_or(0,|p|p.staged.iter().filter(|x|x.is_some()).count());
        if self.frame.shape.count()+old_staged+count>self.cap{return Err(Error::Budget)}
        let mut enter=Vec::new();enter.try_reserve_exact(count).map_err(|_|Error::Allocation)?;
        if enter.capacity()>392{return Err(Error::Budget)}enter.extend(target.keys().filter(|&k|!self.frame.contains(k)));
        let ticket=Ticket{owner_id:self.owner_id,id:self.next,epoch:self.epoch};let next=self.next.checked_add(1).ok_or(Error::Overflow)?;
        self.next_generation.checked_add(enter.len()as u64).ok_or(Error::Overflow)?;
        self.epoch.checked_add(1).ok_or(Error::Overflow)?;
        let mut staged=Vec::new();staged.try_reserve_exact(count).map_err(|_|Error::Allocation)?;if staged.capacity()>392{return Err(Error::Budget)}staged.resize(count,None);
        let peak=self.pending_backing()+enter.capacity()*size_of::<Key>()+staged.capacity()*size_of::<Option<u32>>();
        self.peak_pending_backing=self.peak_pending_backing.max(peak);self.pending=Some(Pending{ticket,target,enter,staged});self.next=next;Ok(ticket)
    }
    pub fn incoming(&self,t:Ticket)->Result<&[Key],Error>{let p=self.pending.as_ref().ok_or(Error::Stale)?;if p.ticket!=t{return Err(Error::Stale)}Ok(&p.enter)}
    pub fn stage(&mut self,t:Ticket,k:Key,tag:u32)->Result<(),Error>{
        let p=self.pending.as_mut().ok_or(Error::Stale)?;if p.ticket!=t||t.epoch!=self.epoch{return Err(Error::Stale)}
        let i=p.enter.binary_search(&k).map_err(|_|Error::Bounds)?;if p.staged[i].is_some(){return Err(Error::Duplicate)}p.staged[i]=Some(tag);Ok(())
    }
    pub fn cancel(&mut self,t:Ticket)->Result<(),Error>{if self.pending.as_ref().is_none_or(|p|p.ticket!=t){return Err(Error::Stale)}self.pending=None;Ok(())}
    pub fn commit(&mut self,t:Ticket)->Result<(),Error>{
        let p=self.pending.as_ref().ok_or(Error::Stale)?;if p.ticket!=t||t.epoch!=self.epoch{return Err(Error::Stale)}
        if p.staged.iter().any(Option::is_none){return Err(Error::Missing)}
        // Validate retained/enter modular association before mutation. A
        // target contiguous 3D box maps bijectively into the same ring.
        for &k in &p.enter{if self.slots[self.frame.shape.index(k)].is_some_and(|e|p.target.contains(e.key)){return Err(Error::Invariant)}}
        let epoch=self.epoch.checked_add(1).ok_or(Error::Overflow)?;
        let next_generation=self.next_generation.checked_add(p.enter.len()as u64).ok_or(Error::Overflow)?;
        let p=self.pending.take().expect("checked");
        for (i,(&k,tag)) in p.enter.iter().zip(p.staged).enumerate(){
            self.slots[self.frame.shape.index(k)] =Some(Entry{owner_id:self.owner_id,key:k,generation:self.next_generation+i as u64,revision:1,metadata_revision:1,dirty:false,pinned:false,payload_tag:tag.expect("checked")})
        }
        self.frame=p.target;self.epoch=epoch;self.next_generation=next_generation;Ok(())
    }
    pub fn invariant(&self)->bool{
        self.slots.len()==self.frame.shape.count()&&self.slots.iter().enumerate().all(|(i,e)|e.is_some_and(|a|a.owner_id==self.owner_id&&self.frame.contains(a.key)&&self.frame.shape.index(a.key)==i))
    }
}
#[cfg(test)]mod tests{
use super::*;use std::collections::{BTreeMap,BTreeSet};
fn tags(f:Frame)->Vec<u32>{f.keys().map(|k|(k.x as u32).wrapping_mul(31)^(k.y as u32).wrapping_mul(7)^k.z as u32).collect()}
#[test]fn exact_bijection_signed_extreme(){
    for r in 0..=3{for h in 1..=8{let s=Shape::new(r,h).unwrap();for (x,z,y)in [(-1,-2,-64),(0,0,0),(1_875_000-i32::from(r),-1_875_000+i32::from(r),63-i32::from(h)+1)]{
        let f=Frame::new(s,x,z,y).unwrap();let k=f.keys().collect::<Vec<_>>();assert!(k.windows(2).all(|v|v[0]<v[1]));
        let indices=k.iter().map(|&k|s.index(k)).collect::<BTreeSet<_>>();
        assert_eq!(indices,(0..s.count()).collect());let w=Window::new(f,&tags(f),2*s.count()).unwrap();assert!(w.invariant());
    }}}
}
#[test]fn randomized_exact_moves_and_identity(){
    let s=Shape::new(2,4).unwrap();let mut f=Frame::new(s,-2,1,-2).unwrap();let mut w=Window::new(f,&tags(f),2*s.count()).unwrap();let mut m=f.keys().map(|k|(k,w.get(k).unwrap())).collect::<BTreeMap<_,_>>();
    let mut seed=0x12345u32;fn r(x:&mut u32)->u32{*x^=*x<<13;*x^=*x>>17;*x^=*x<<5;*x}
    for t in 0..1000{
        let nx=if t%27==0{(r(&mut seed)%10000)as i32-5000}else{f.x+(r(&mut seed)%5)as i32-2};
        let nz=f.z+(r(&mut seed)%5)as i32-2;let ny=(f.y+(r(&mut seed)%3)as i32-1).clamp(-64,60);
        let q=Frame::new(s,nx,nz,ny).unwrap();if q==f{assert!(matches!(w.begin(q),Err(Error::NoChange)));continue}let ticket=w.begin(q).unwrap();let keys=w.incoming(ticket).unwrap().to_vec();
        assert_eq!(keys,q.keys().filter(|&k|!f.contains(k)).collect::<Vec<_>>());
        for (i,&k)in keys.iter().enumerate(){w.stage(ticket,k,i as u32).unwrap();assert_eq!(w.stage(ticket,k,0),Err(Error::Duplicate))}
        w.commit(ticket).unwrap();m.retain(|k,_|q.contains(*k));
        for k in q.keys(){let e=w.get(k).unwrap();if let Some(old)=m.get(&k){assert_eq!(*old,e)}else{assert_eq!(e.revision,1);m.insert(k,e);}}
        assert_eq!(m.len(),s.count());assert!(w.invariant());f=q;
    }
}
#[test]fn atomic_refusals(){
    let s=Shape::new(1,2).unwrap();let f=Frame::new(s,0,0,0).unwrap();let q=Frame::new(s,1,0,1).unwrap();
    let mut w=Window::new(f,&tags(f),2*s.count()).unwrap();let k=f.keys().find(|&k|!q.contains(k)).unwrap();let e=w.get(k).unwrap();let e=w.edit_payload(e,e.payload_tag^1).unwrap();assert!(matches!(w.begin(q),Err(Error::Dirty)));assert_eq!(w.acknowledge(e,e.payload_tag^1),Err(Error::SaveMismatch));let e=w.acknowledge(e,e.payload_tag).unwrap();let before_pin=e;let e=w.set_pin(e,true).unwrap();assert!(matches!(w.begin(q),Err(Error::Pinned)));let after_pin=w.set_pin(e,false).unwrap();assert_eq!(w.set_pin(before_pin,true),Err(Error::Stale));assert_eq!(before_pin.revision,after_pin.revision);assert!(after_pin.metadata_revision>before_pin.metadata_revision);
    let t=w.begin(q).unwrap();let epoch=w.epoch();if !w.incoming(t).unwrap().is_empty(){assert_eq!(w.commit(t),Err(Error::Missing));assert_eq!(w.epoch(),epoch);assert_eq!(w.frame(),f);}
    let e=w.get(k).unwrap();w.edit_payload(e,e.payload_tag^1).unwrap();assert!(matches!(w.commit(t),Err(Error::Stale)));
    let mut small=Window::new(f,&tags(f),s.count()).unwrap();assert!(matches!(small.begin(q),Err(Error::Budget)));assert!(small.invariant());
    let far=Frame::new(s,20,20,1).unwrap();let other_far=Frame::new(s,-20,-20,-1).unwrap();
    let mut w=Window::new(f,&tags(f),2*s.count()).unwrap();let ticket=w.begin(far).unwrap();for k in w.incoming(ticket).unwrap().to_vec(){w.stage(ticket,k,7).unwrap()}
    assert!(matches!(w.begin(other_far),Err(Error::Budget)));assert!(w.incoming(ticket).is_ok());w.cancel(ticket).unwrap();assert!(w.begin(other_far).is_ok());
    let mut w=Window::new(f,&tags(f),2*s.count()).unwrap();let mut other=Window::new(f,&tags(f),2*s.count()).unwrap();assert_eq!(w.edit_payload(other.get(k).unwrap(),7),Err(Error::Stale));let t=w.begin(q).unwrap();let foreign=other.begin(q).unwrap();assert!(matches!(w.incoming(foreign),Err(Error::Stale)));w.cancel(t).unwrap();assert!(matches!(w.commit(t),Err(Error::Stale)));assert_eq!(w.frame(),f);assert!(w.invariant());
}
}
