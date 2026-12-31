//! Original direct-neighbor lamp subset, limited to the observed frozen
//! source removal / repower traces. Not a general redstone scheduler.
use crate::queue::{TickQueue,Token,Schedule,Error as QueueError};
const KEY:u32=0;
pub const OBSERVED_OFF_DELAY:u64=4;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Queue(QueueError),NonemptyQueue,UnverifiedSecondRemoval}
impl From<QueueError> for Error{fn from(e:QueueError)->Self{Self::Queue(e)}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Observation{pub game_time:u64,pub source_on:bool,pub lamp_lit:bool,pub off_pending:bool}
pub struct Lamp<Q:TickQueue<u32>>{queue:Q,source_on:bool,lamp_lit:bool,pending:Option<Token<u32>>}
impl<Q:TickQueue<u32>> Lamp<Q>{
    pub fn new(queue:Q,source_on:bool)->Result<Self,Error>{
        if queue.len()!=0{return Err(Error::NonemptyQueue)}
        Ok(Self{queue,source_on,lamp_lit:source_on,pending:None})
    }
    pub fn observe(&self)->Observation{
        Observation{game_time:self.queue.now(),source_on:self.source_on,lamp_lit:self.lamp_lit,off_pending:self.pending.is_some()}
    }
    /// Frozen command edit at the current tick. First loss schedules an
    /// observed delay of four ticks. Repower is immediate. Keep a pending
    /// event: when due it rechecks power, so it cannot unconditionally extinguish.
    /// Removing again before a previous repowered event is due is deliberately
    /// outside this observed subset; reject rather than assume dedup semantics.
    pub fn set_source(&mut self,on:bool)->Result<Observation,Error>{
        if on==self.source_on{return Ok(self.observe())}
        if !on&&self.lamp_lit{
            if self.pending.is_some(){return Err(Error::UnverifiedSecondRemoval)}
            let result=self.queue.schedule_after(KEY,OBSERVED_OFF_DELAY,0)?;
            self.pending=Some(match result{Schedule::Inserted(t)=>t,Schedule::Duplicate(_)=>unreachable!("exclusive single lamp queue")});
        }
        self.source_on=on;
        if on{self.lamp_lit=true;}
        Ok(self.observe())
    }
    /// Advance exactly one tick, process due event, then expose observation
    /// after that tick is settled/refrozen. No skipping or arbitrary duration.
    pub fn step(&mut self)->Result<Observation,Error>{
        self.queue.advance()?;
        while let Some(e)=self.queue.pop_due(){
            assert_eq!(e.key,KEY);assert_eq!(Some(e.token()),self.pending);
            self.pending=None;
            if !self.source_on{self.lamp_lit=false;}
        }
        Ok(self.observe())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::queue::{Sorted,Wheel};
    fn trace<Q:TickQueue<u32>>(q:Q)->Vec<Observation>{
        let mut l=Lamp::new(q,true).unwrap();let mut out=vec![l.observe()];
        out.push(l.set_source(false).unwrap());assert!(l.observe().lamp_lit);
        for i in 1..=6{let o=l.step().unwrap();assert_eq!(o.lamp_lit,i<4);assert_eq!(o.off_pending,i<4);out.push(o);}
        let restored=l.set_source(true).unwrap();assert!(restored.lamp_lit);out.push(restored);
        let removed=l.set_source(false).unwrap();assert!(removed.lamp_lit);out.push(removed);
        out.push(l.step().unwrap());let p=l.set_source(true).unwrap();assert!(p.lamp_lit&&p.off_pending);out.push(p);
        for i in 2..=6{let o=l.step().unwrap();assert!(o.lamp_lit);assert_eq!(o.off_pending,i<4);out.push(o);}
        out
    }
    #[test]fn exact_observed_sequences(){
        let a=trace(Sorted::new(100,1).unwrap());let b=trace(Wheel::new(100,1).unwrap());assert_eq!(a,b);
    }
    #[test]fn reject_unobserved_second_removal(){
        let mut l=Lamp::new(Wheel::new(7,1).unwrap(),true).unwrap();l.set_source(false).unwrap();l.step().unwrap();l.set_source(true).unwrap();
        let before=l.observe();assert_eq!(l.set_source(false),Err(Error::UnverifiedSecondRemoval));assert_eq!(l.observe(),before);
        for _ in 0..3{l.step().unwrap();}assert!(l.observe().lamp_lit&&!l.observe().off_pending);
    }
    #[test]fn checked_tick_overflow_atomic(){
        let mut l=Lamp::new(Sorted::new(u64::MAX-3,1).unwrap(),true).unwrap();let old=l.observe();
        assert_eq!(l.set_source(false),Err(Error::Queue(QueueError::TickOverflow)));assert_eq!(l.observe(),old);
        let mut l=Lamp::new(Sorted::new(u64::MAX-4,1).unwrap(),true).unwrap();l.set_source(false).unwrap();
        for _ in 0..4{l.step().unwrap();}assert!(!l.observe().lamp_lit);assert_eq!(l.step(),Err(Error::Queue(QueueError::TickOverflow)));
    }
}
