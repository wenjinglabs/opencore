//! Original deterministic discrete-tick queue experiment, not Minecraft's
//! scheduler. Two physical implementations, identical public semantics.
use std::collections::{BTreeMap,BTreeSet};
pub const WHEEL_SIZE:usize=64;
pub const MAX_LIVE:usize=1_048_576;
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub struct Event<K>{
    pub due:u64,pub priority:i16,pub serial:u64,pub key:K,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Token<K>{pub key:K,pub serial:u64}
impl<K:Copy> Event<K>{
    pub fn token(self)->Token<K>{Token{key:self.key,serial:self.serial}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Schedule<K>{Inserted(Token<K>),Duplicate(Token<K>)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{BadLimit,PastDue,Capacity,TickOverflow,SerialExhausted,PendingDue}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Metrics{
    pub peak_live:usize,pub peak_overflow:usize,pub peak_bucket:usize,pub promotions:u64,
}
/// Events order by absolute due tick, ascending numeric priority, then
/// ascending insertion serial. One live event per key; duplicate schedules
/// are first-wins, return existing token, and consume no serial/capacity.
/// Cancel tokens apply only to the queue instance that issued them.
/// pop_due removes a key before returning to the caller, so reentrant
/// same-tick schedule is permitted. Next pop orders the then-pending set,
/// not already-emitted events. Caller may budget pops but advance refuses
/// until due events are exhausted. Advance is exactly one tick, never skips.
pub trait TickQueue<K:Copy+Ord>{
    fn now(&self)->u64;
    fn len(&self)->usize;
    fn metrics(&self)->Metrics;
    fn schedule(&mut self,key:K,due:u64,priority:i16)->Result<Schedule<K>,Error>;
    fn schedule_after(&mut self,key:K,delay:u64,priority:i16)->Result<Schedule<K>,Error>{
        let due=self.now().checked_add(delay).ok_or(Error::TickOverflow)?;
        self.schedule(key,due,priority)
    }
    fn cancel(&mut self,token:Token<K>)->bool;
    fn pop_due(&mut self)->Option<Event<K>>;
    fn advance(&mut self)->Result<u64,Error>;
}
pub struct Sorted<K:Copy+Ord>{
    now:u64,limit:usize,next:Option<u64>,
    ordered:BTreeSet<Event<K>>,by_key:BTreeMap<K,Event<K>>,metrics:Metrics,
}
impl<K:Copy+Ord> Sorted<K>{
    pub fn new(now:u64,limit:usize)->Result<Self,Error>{
        if limit==0||limit>MAX_LIVE{return Err(Error::BadLimit)}
        Ok(Self{now,limit,next:Some(0),ordered:BTreeSet::new(),by_key:BTreeMap::new(),metrics:Metrics::default()})
    }
    pub fn physical_events(&self)->usize{self.ordered.len()}
    pub fn index_entries(&self)->usize{self.by_key.len()}
}
impl<K:Copy+Ord> TickQueue<K> for Sorted<K>{
    fn now(&self)->u64{self.now}
    fn len(&self)->usize{self.by_key.len()}
    fn metrics(&self)->Metrics{self.metrics}
    fn schedule(&mut self,key:K,due:u64,priority:i16)->Result<Schedule<K>,Error>{
        if due<self.now{return Err(Error::PastDue)}
        if let Some(e)=self.by_key.get(&key){return Ok(Schedule::Duplicate(e.token()))}
        if self.by_key.len()>=self.limit{return Err(Error::Capacity)}
        let serial=self.next.ok_or(Error::SerialExhausted)?;
        let e=Event{due,priority,serial,key};
        assert!(self.ordered.insert(e));
        assert!(self.by_key.insert(key,e).is_none());
        self.next=serial.checked_add(1);
        self.metrics.peak_live=self.metrics.peak_live.max(self.by_key.len());
        Ok(Schedule::Inserted(e.token()))
    }
    fn cancel(&mut self,t:Token<K>)->bool{
        let Some(&e)=self.by_key.get(&t.key)else{return false};
        if e.serial!=t.serial{return false}
        assert!(self.ordered.remove(&e));self.by_key.remove(&t.key);true
    }
    fn pop_due(&mut self)->Option<Event<K>>{
        if self.ordered.first()?.due!=self.now{return None}
        let e=self.ordered.pop_first().unwrap();assert!(self.by_key.remove(&e.key)==Some(e));Some(e)
    }
    fn advance(&mut self)->Result<u64,Error>{
        if self.ordered.first().is_some_and(|e|e.due==self.now){return Err(Error::PendingDue)}
        self.now=self.now.checked_add(1).ok_or(Error::TickOverflow)?;
        Ok(self.now)
    }
}
pub struct Wheel<K:Copy+Ord>{
    now:u64,limit:usize,next:Option<u64>,
    ring:[BTreeSet<Event<K>>;WHEEL_SIZE],overflow:BTreeSet<Event<K>>,by_key:BTreeMap<K,Event<K>>,
    metrics:Metrics,
}
impl<K:Copy+Ord> Wheel<K>{
    pub fn new(now:u64,limit:usize)->Result<Self,Error>{
        if limit==0||limit>MAX_LIVE{return Err(Error::BadLimit)}
        Ok(Self{now,limit,next:Some(0),ring:std::array::from_fn(|_|BTreeSet::new()),overflow:BTreeSet::new(),
                by_key:BTreeMap::new(),metrics:Metrics::default()})
    }
    #[inline]fn near(&self,due:u64)->bool{
        debug_assert!(due>=self.now);
        due-self.now<WHEEL_SIZE as u64
    }
    #[inline]fn bucket(due:u64)->usize{(due%WHEEL_SIZE as u64)as usize}
    fn insert_physical(&mut self,e:Event<K>){
        if self.near(e.due){
            let slot=&mut self.ring[Self::bucket(e.due)];
            assert!(slot.insert(e));
            self.metrics.peak_bucket=self.metrics.peak_bucket.max(slot.len());
        }else{
            assert!(self.overflow.insert(e));
            self.metrics.peak_overflow=self.metrics.peak_overflow.max(self.overflow.len());
        }
    }
    pub fn physical_events(&self)->usize{self.overflow.len()+self.ring.iter().map(|v|v.len()).sum::<usize>()}
    pub fn index_entries(&self)->usize{self.by_key.len()}
    pub fn overflow_len(&self)->usize{self.overflow.len()}
    pub const fn fixed_slot_header_bytes()->usize{size_of::<[BTreeSet<Event<K>>;WHEEL_SIZE]>()}
}
impl<K:Copy+Ord> TickQueue<K> for Wheel<K>{
    fn now(&self)->u64{self.now}
    fn len(&self)->usize{self.by_key.len()}
    fn metrics(&self)->Metrics{self.metrics}
    fn schedule(&mut self,key:K,due:u64,priority:i16)->Result<Schedule<K>,Error>{
        if due<self.now{return Err(Error::PastDue)}
        if let Some(e)=self.by_key.get(&key){return Ok(Schedule::Duplicate(e.token()))}
        if self.by_key.len()==self.limit{return Err(Error::Capacity)}
        let serial=self.next.ok_or(Error::SerialExhausted)?;
        let e=Event{due,priority,serial,key};
        self.insert_physical(e);
        assert!(self.by_key.insert(key,e).is_none());
        self.next=serial.checked_add(1);
        self.metrics.peak_live=self.metrics.peak_live.max(self.by_key.len());
        Ok(Schedule::Inserted(e.token()))
    }
    fn cancel(&mut self,t:Token<K>)->bool{
        let Some(&e)=self.by_key.get(&t.key)else{return false};
        if e.serial!=t.serial{return false}
        let removed=if self.near(e.due){self.ring[Self::bucket(e.due)].remove(&e)}else{self.overflow.remove(&e)};
        assert!(removed);self.by_key.remove(&t.key);true
    }
    fn pop_due(&mut self)->Option<Event<K>>{
        let b=Self::bucket(self.now);
        let due=self.ring[b].first()?.due;assert_eq!(due,self.now);
        let e=self.ring[b].pop_first().unwrap();
        assert!(self.by_key.remove(&e.key)==Some(e));
        Some(e)
    }
    fn advance(&mut self)->Result<u64,Error>{
        if !self.ring[Self::bucket(self.now)].is_empty(){return Err(Error::PendingDue)}
        self.now=self.now.checked_add(1).ok_or(Error::TickOverflow)?;
        // Overflow is ordered by absolute due tick; move only records that
        // now fit the sliding 64-tick horizon. No tombstones or duplicates.
        while let Some(&first)=self.overflow.first(){
            if !self.near(first.due){break}
            let e=self.overflow.pop_first().unwrap();
            self.insert_physical(e);
            self.metrics.promotions=self.metrics.promotions.saturating_add(1);
        }
        Ok(self.now)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    // Independent simple Vec oracle: linear key search, explicit minimum
    // pending index. Shares no container, wheel mapping or event deletion code.
    struct Oracle{now:u64,limit:usize,next:Option<u64>,events:Vec<Event<u32>>}
    impl Oracle{fn new(now:u64,limit:usize)->Self{Self{now,limit,next:Some(0),events:vec![]}}}
    impl TickQueue<u32> for Oracle{
        fn now(&self)->u64{self.now}fn len(&self)->usize{self.events.len()}fn metrics(&self)->Metrics{Metrics::default()}
        fn schedule(&mut self,key:u32,due:u64,priority:i16)->Result<Schedule<u32>,Error>{
            if due<self.now{return Err(Error::PastDue)}
            if let Some(e)=self.events.iter().find(|e|e.key==key){return Ok(Schedule::Duplicate(e.token()))}
            if self.events.len()>=self.limit{return Err(Error::Capacity)}
            let serial=self.next.ok_or(Error::SerialExhausted)?;
            let e=Event{due,priority,serial,key};self.events.push(e);self.next=serial.checked_add(1);Ok(Schedule::Inserted(e.token()))
        }
        fn cancel(&mut self,t:Token<u32>)->bool{
            if let Some(i)=self.events.iter().position(|e|e.key==t.key&&e.serial==t.serial){self.events.swap_remove(i);true}else{false}
        }
        fn pop_due(&mut self)->Option<Event<u32>>{
            let i=self.events.iter().enumerate().filter(|(_,e)|e.due==self.now)
                .min_by_key(|(_,e)|(e.priority,e.serial)).map(|(i,_)|i)?;
            Some(self.events.swap_remove(i))
        }
        fn advance(&mut self)->Result<u64,Error>{
            if self.events.iter().any(|e|e.due==self.now){return Err(Error::PendingDue)}
            self.now=self.now.checked_add(1).ok_or(Error::TickOverflow)?;Ok(self.now)
        }
    }
    fn shape<K:Copy+Ord>(w:&Wheel<K>){
        assert_eq!(w.physical_events(),w.by_key.len());
        for e in w.overflow.iter(){assert!(!w.near(e.due));assert!(w.by_key.get(&e.key)==Some(e));}
        for (slot,b) in w.ring.iter().enumerate(){for e in b{
            assert!(w.near(e.due));assert_eq!(Wheel::<K>::bucket(e.due),slot);assert!(w.by_key.get(&e.key)==Some(e));
        }}
    }
    #[test]fn differential_random_long_delays_and_overflow(){
        for start in [0,63,64,1234,u64::MAX-5000]{
            let(mut a,mut b,mut o)=(Sorted::new(start,97).unwrap(),Wheel::new(start,97).unwrap(),Oracle::new(start,97));
            let mut rng=0x9e37_79b9_1234_5678u64;let mut step=||{rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;rng};
            let mut tokens=Vec::new();
            for i in 0..30_000{
                let r=step();let key=(r%140)as u32;
                match r%8{
                    0..=3=>{
                        let delay=match i%7{0=>0,1=>63,2=>64,3=>65,4=>4096,5=>1_000_000,_=>r%200};
                        let due=if i%31==0{a.now().saturating_sub(1)}else{a.now().saturating_add(delay)};
                        let pr=((r>>8)%7)as i16-3;
                        let aa=a.schedule(key,due,pr);let bb=b.schedule(key,due,pr);let oo=o.schedule(key,due,pr);
                        assert_eq!(aa,bb);assert_eq!(aa,oo);
                        if let Ok(Schedule::Inserted(t))=aa{tokens.push(t);}
                    }
                    4 if !tokens.is_empty()=>{
                        let t=tokens[(step() as usize)%tokens.len()];let x=a.cancel(t);assert_eq!(x,b.cancel(t));assert_eq!(x,o.cancel(t));
                    }
                    5|6=>{let x=a.pop_due();assert_eq!(x,b.pop_due());assert_eq!(x,o.pop_due());}
                    _=>{let x=a.advance();assert_eq!(x,b.advance());assert_eq!(x,o.advance());},
                }
                assert_eq!(a.len(),b.len());assert_eq!(a.len(),o.len());assert_eq!(a.now(),b.now());assert_eq!(a.now(),o.now());
                assert_eq!(a.physical_events(),a.index_entries());
                if i%127==0{shape(&b);}
            }
            // Remove every historical token; stale cancellations are harmless.
            for t in tokens{let x=a.cancel(t);assert_eq!(x,b.cancel(t));assert_eq!(x,o.cancel(t));}
            assert_eq!(a.len(),0);shape(&b);assert_eq!(b.physical_events(),0);assert_eq!(o.len(),0);
        }
    }
    fn semantics(q:&mut impl TickQueue<u32>){
        let t=|r|if let Ok(Schedule::Inserted(t))=r{t}else{panic!()};
        let a=t(q.schedule(1,10,5));let b=t(q.schedule(2,10,2));let c=t(q.schedule(3,10,2));
        assert_eq!(q.schedule(1,11,-5),Ok(Schedule::Duplicate(a)));
        assert_eq!(q.advance(),Err(Error::PendingDue));
        assert_eq!(q.pop_due().unwrap().token(),b);
        let fresh=t(q.schedule(2,10,-9));assert!(!q.cancel(b));assert_eq!(q.pop_due().unwrap().token(),fresh);
        assert!(q.cancel(c));assert_eq!(q.pop_due().unwrap().token(),a);
        assert_eq!(q.pop_due(),None);assert_eq!(q.advance(),Ok(11));assert_eq!(q.schedule(4,10,0),Err(Error::PastDue));
    }
    #[test]fn duplicate_cancel_reentrant_ordering(){semantics(&mut Sorted::new(10,8).unwrap());semantics(&mut Wheel::new(10,8).unwrap());}
    #[test]fn boundary_promotion_no_tick_skip(){
        let mut w=Wheel::new(63,8).unwrap();let far=w.schedule_after(1,64,0).unwrap();let _=w.schedule_after(2,63,0).unwrap();
        assert_eq!(w.overflow_len(),1);assert_eq!(w.advance(),Ok(64));assert_eq!(w.overflow_len(),0);shape(&w);
        for tick in 65..=126{assert_eq!(w.advance(),Ok(tick));}
        assert_eq!(w.pop_due().unwrap().key,2);assert_eq!(w.advance(),Ok(127));assert_eq!(w.pop_due().unwrap().key,1);
        let Schedule::Inserted(t)=far else{panic!()};assert!(!w.cancel(t));assert_eq!(w.metrics().promotions,1);
        let _=w.schedule_after(7,4097,-3).unwrap();
        for tick in 128..=4224{assert_eq!(w.advance(),Ok(tick));}
        assert_eq!(w.pop_due().unwrap().key,7);assert_eq!(w.len(),0);
    }
    #[test]fn checked_tick_serial_capacity(){
        for bad in [0,MAX_LIVE+1,usize::MAX]{assert!(Sorted::<u32>::new(0,bad).is_err());assert!(Wheel::<u32>::new(0,bad).is_err());}
        let mut a=Sorted::<u32>::new(u64::MAX,1).unwrap();let mut b=Wheel::<u32>::new(u64::MAX,1).unwrap();
        a.next=Some(u64::MAX);b.next=Some(u64::MAX);
        assert_eq!(a.schedule_after(1,1,0),Err(Error::TickOverflow));assert_eq!(b.schedule_after(1,1,0),Err(Error::TickOverflow));
        let x=a.schedule(1,u64::MAX,0);assert_eq!(x,b.schedule(1,u64::MAX,0));
        assert_eq!(a.schedule(1,u64::MAX,1),b.schedule(1,u64::MAX,1));assert_eq!(a.schedule(2,u64::MAX,0),Err(Error::Capacity));assert_eq!(b.schedule(2,u64::MAX,0),Err(Error::Capacity));
        assert_eq!(a.advance(),Err(Error::PendingDue));assert_eq!(b.advance(),Err(Error::PendingDue));
        assert_eq!(a.pop_due(),b.pop_due());assert_eq!(a.schedule(2,u64::MAX,0),Err(Error::SerialExhausted));assert_eq!(b.schedule(2,u64::MAX,0),Err(Error::SerialExhausted));
        assert_eq!(a.advance(),Err(Error::TickOverflow));assert_eq!(b.advance(),Err(Error::TickOverflow));shape(&b);
    }
    #[test]fn bounded_cancellation_churn(){
        let mut w=Wheel::new(0,1).unwrap();
        for i in 0..100_000u32{
            let Schedule::Inserted(t)=w.schedule(i, if i%2==0{0}else{u64::MAX},0).unwrap() else{panic!()};
            assert!(w.cancel(t));assert!(!w.cancel(t));assert_eq!(w.physical_events(),0);assert_eq!(w.index_entries(),0);
        }
        assert_eq!(w.metrics().peak_live,1);
    }
}
