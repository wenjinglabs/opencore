// SPDX-License-Identifier: Apache-2.0
//! Narrow original tagged-item pressure plate event model.
//! No living entities, real collision, weighted plates, arbitrary redstone,
//! Minecraft scheduler or world IO. Explicit known item presence only.
use crate::queue::{self,TickQueue};
const MAX_PLATES:usize=4096;
pub const MAX_TICK:u64=1_000_000;
const PERIOD:u64=20;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Kind{Stone,Oak}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Plate{pub kind:Kind,pub item:bool,pub powered:bool,pub due:Option<u64>}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Fault{Count,Index,Horizon,Queue(queue::Error),Invariant}
impl From<queue::Error>for Fault{fn from(v:queue::Error)->Self{Self::Queue(v)}}
fn plates(kinds:&[Kind])->Result<Vec<Plate>,Fault>{
    if kinds.is_empty()||kinds.len()>MAX_PLATES{return Err(Fault::Count)}
    Ok(kinds.iter().map(|&kind|Plate{kind,item:false,powered:false,due:None}).collect())
}
/// Full scan reference with explicit same absolute due policy.
pub struct Scan{now:u64,plates:Vec<Plate>}
impl Scan{
    pub fn new(kinds:&[Kind])->Result<Self,Fault>{Ok(Self{now:0,plates:plates(kinds)?})}
    pub fn view(&self)->&[Plate]{&self.plates}pub fn now(&self)->u64{self.now}
    pub fn set_item(&mut self,i:usize,present:bool)->Result<(),Fault>{
        let p=self.plates.get_mut(i).ok_or(Fault::Index)?;
        if present&&p.kind==Kind::Oak&&p.due.is_none(){if self.now>=MAX_TICK{return Err(Fault::Horizon)}p.due=Some(self.now+1)}
        p.item=present;Ok(())
    }
    pub fn step(&mut self)->Result<(),Fault>{
        if self.now>=MAX_TICK{return Err(Fault::Horizon)}self.now+=1;
        for p in &mut self.plates{if p.due==Some(self.now){p.powered=p.item;if p.item{p.due=Some(self.now+PERIOD)}else{p.due=None}}}
        Ok(())
    }
}
/// Bounded exact original queue. There is at most one event per plate,
/// initial tick0, max 10^6 ticks and4096 plates: even max insert rate
/// cannot exhaust u64 serial or absolute due. Existing queue's returned
/// errors are propagated; normal invariants make second insert capacity
/// impossible after an event pops. No general callback batching.
pub struct Scheduled<Q:TickQueue<u32>>{q:Q,plates:Vec<Plate>}
impl<Q:TickQueue<u32>> Scheduled<Q>{
    fn new(kinds:&[Kind],q:Q)->Result<Self,Fault>{
        let plates=plates(kinds)?;if q.now()!=0||q.len()!=0{return Err(Fault::Invariant)}
        Ok(Self{q,plates})
    }
    pub fn view(&self)->&[Plate]{&self.plates}pub fn now(&self)->u64{self.q.now()}
    pub fn set_item(&mut self,i:usize,present:bool)->Result<(),Fault>{
        let p=self.plates.get_mut(i).ok_or(Fault::Index)?;
        if present&&p.kind==Kind::Oak&&p.due.is_none(){
            if self.q.now()>=MAX_TICK{return Err(Fault::Horizon)}
            let due=self.q.now()+1;
            match self.q.schedule(i as u32,due,0)?{queue::Schedule::Inserted(_)=>{},_=>return Err(Fault::Invariant)}
            p.due=Some(due);
        }
        p.item=present;Ok(())
    }
    pub fn step(&mut self)->Result<(),Fault>{
        if self.q.now()>=MAX_TICK{return Err(Fault::Horizon)}
        let now=self.q.advance()?;
        while let Some(e)=self.q.pop_due(){
            let p=self.plates.get_mut(e.key as usize).ok_or(Fault::Invariant)?;
            if p.kind!=Kind::Oak||p.due!=Some(now){return Err(Fault::Invariant)}
            if p.item{
                let due=now+PERIOD;
                match self.q.schedule(e.key,due,0)?{queue::Schedule::Inserted(_)=>{},_=>return Err(Fault::Invariant)}
                p.powered=true;p.due=Some(due);
            }else{p.powered=false;p.due=None;}
        }Ok(())
    }
}

impl Scheduled<crate::heap::Indexed<u32>>{
    pub fn indexed(kinds:&[Kind])->Result<Self,Fault>{let n=kinds.len();if n==0||n>MAX_PLATES{return Err(Fault::Count)}Self::new(kinds,crate::heap::Indexed::new(0,n)?)}
}
impl Scan{pub fn named_bytes(&self)->usize{self.plates.capacity()*size_of::<Plate>()}}
impl Scheduled<crate::heap::Indexed<u32>>{
    pub fn named_bytes(&self)->(usize,usize,usize){
        let b=self.q.backing();
        (self.plates.capacity()*size_of::<Plate>(),b.vector_backing_bytes,self.q.metrics().peak_live*8)
    }
}
/// Specialized bounded ring for this exact one-/twenty-tick item model,
/// not a replacement for general priority/serial queue semantics.
const RING:usize=21;
pub struct PlateWheel{now:u64,plates:Vec<Plate>,bits:Vec<u64>,words:usize}
impl PlateWheel{
    pub fn new(kinds:&[Kind])->Result<Self,Fault>{
        let plates=plates(kinds)?;let words=plates.len().div_ceil(64);
        Ok(Self{now:0,plates,bits:vec![0;RING*words],words})
    }
    pub fn view(&self)->&[Plate]{&self.plates}
    pub fn now(&self)->u64{self.now}
    fn insert(&mut self,i:usize,due:u64){
        let pos=(due as usize%RING)*self.words+i/64;
        let bit=1u64<<(i%64);
        assert_eq!(self.bits[pos]&bit,0);self.bits[pos]|=bit;
    }
    pub fn set_item(&mut self,i:usize,present:bool)->Result<(),Fault>{
        let p=self.plates.get(i).ok_or(Fault::Index)?;
        if present&&p.kind==Kind::Oak&&p.due.is_none(){
            if self.now>=MAX_TICK{return Err(Fault::Horizon)}
            let due=self.now+1;self.insert(i,due);self.plates[i].due=Some(due)
        }
        self.plates[i].item=present;Ok(())
    }
    pub fn step(&mut self)->Result<(),Fault>{
        if self.now>=MAX_TICK{return Err(Fault::Horizon)}self.now+=1;
        let slot=self.now as usize%RING;
        for w in 0..self.words{
            let mut bits=std::mem::take(&mut self.bits[slot*self.words+w]);
            while bits!=0{
                let bit=bits.trailing_zeros()as usize;bits&=bits-1;let i=w*64+bit;
                let p=&mut self.plates[i];assert_eq!(p.due,Some(self.now));assert_eq!(p.kind,Kind::Oak);
                if p.item{let due=self.now+PERIOD;p.powered=true;p.due=Some(due);self.insert(i,due)}
                else{p.powered=false;p.due=None}
            }
        }Ok(())
    }
    pub fn named_bytes(&self)->(usize,usize){(self.plates.capacity()*size_of::<Plate>(),self.bits.capacity()*size_of::<u64>())}
}
