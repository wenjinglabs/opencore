use super::*;
use super::queue::{Sorted,Wheel};
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
struct Key{i:i32,z:i32,kind:u8}
fn key(x:u64)->Key{Key{i:(x%23)as i32-11,z:((x>>12)%13)as i32-6,kind:((x>>27)%3)as u8}}
struct Oracle<K>{now:u64,limit:usize,next:Option<u64>,live:Vec<Event<K>>}
impl<K:Copy+Ord> Oracle<K>{fn new(now:u64,limit:usize)->Self{Self{now,limit,next:Some(0),live:vec![]}}}
impl<K:Copy+Ord> TickQueue<K> for Oracle<K>{
    fn now(&self)->u64{self.now}fn len(&self)->usize{self.live.len()}fn metrics(&self)->Metrics{Metrics::default()}
    fn schedule(&mut self,key:K,due:u64,priority:i16)->Result<Schedule<K>,Error>{
        if due<self.now{return Err(Error::PastDue)}
        if let Some(e)=self.live.iter().find(|e|e.key==key){return Ok(Schedule::Duplicate(e.token()))}
        if self.live.len()>=self.limit{return Err(Error::Capacity)}
        let serial=self.next.ok_or(Error::SerialExhausted)?;
        let e=Event{due,priority,serial,key};self.live.push(e);self.next=serial.checked_add(1);Ok(Schedule::Inserted(e.token()))
    }
    fn cancel(&mut self,t:Token<K>)->bool{
        if let Some(i)=self.live.iter().position(|e|e.key==t.key&&e.serial==t.serial){self.live.swap_remove(i);true}else{false}
    }
    fn pop_due(&mut self)->Option<Event<K>>{
        let i=self.live.iter().enumerate().filter(|(_,e)|e.due==self.now).min_by_key(|(_,e)|(e.priority,e.serial)).map(|(i,_)|i)?;
        Some(self.live.swap_remove(i))
    }
    fn advance(&mut self)->Result<u64,Error>{
        if self.live.iter().any(|e|e.due==self.now){return Err(Error::PendingDue)}
        self.now=self.now.checked_add(1).ok_or(Error::TickOverflow)?;Ok(self.now)
    }
}
fn exact_shape<K:Copy+Ord+std::fmt::Debug>(q:&Indexed<K>,o:&Oracle<K>){
    assert_eq!(q.len(),o.len());assert_eq!(q.now(),o.now());assert_eq!(q.physical_events(),q.index_entries());
    let mut live=vec![false;q.slots.len()];let mut actual=Vec::new();
    for (p,&id)in q.heap.iter().enumerate(){
        let i=id as usize;assert!(!live[i]);live[i]=true;
        let n=q.node(id);assert_eq!(n.position,p as u32);assert_eq!(q.by_key.get(&n.event.key),Some(&id));
        assert!(n.event.due>=q.now);if p>0{assert!(q.node(q.heap[(p-1)/2]).event<=n.event)}
        actual.push(n.event);
    }
    let mut vacant=vec![false;q.slots.len()];let mut j=q.free;
    while j!=NONE{let i=j as usize;assert!(!live[i]&&!vacant[i]);vacant[i]=true;
        j=match q.slots[i]{Slot::Vacant{next}=>next,Slot::Occupied(_)=>panic!("occupied free slot")};}
    for (i,s) in q.slots.iter().enumerate(){
        assert_ne!(live[i],vacant[i]);assert_eq!(live[i],matches!(s,Slot::Occupied(_)));
    }
    actual.sort_unstable();let mut expected=o.live.clone();expected.sort_unstable();assert_eq!(actual,expected);
    let b=q.backing();assert_eq!(b.high_water_slots,b.live+b.vacant);assert!(b.high_water_slots<=q.limit&&b.live<=q.limit);
    assert_eq!(b.vector_backing_bytes,b.heap_capacity*size_of::<u32>()+b.slot_capacity*size_of::<Slot<K>>());
    assert_eq!(b.key_index_logical_bytes,b.live*(size_of::<K>()+size_of::<u32>()));
}
fn next(h:&mut u64)->u64{*h=h.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);*h^(*h>>29)}
#[test]fn randomized_exact_oracle_and_both_original_queues(){
    for start in [0,63,64,901,u64::MAX-5000,u64::MAX]{
        for limit in [1,8,97]{
            let mut a=Indexed::new(start,limit).unwrap();let mut b=Sorted::new(start,limit).unwrap();let mut w=Wheel::new(start,limit).unwrap();let mut o=Oracle::new(start,limit);
            let mut h=0x9b76cd451e11u64^start;let mut tokens=Vec::new();
            for i in 0..30_000{
                let x=next(&mut h);let k=key(x);let p=match i%7{0=>i16::MIN,1=>i16::MAX,_=>((x>>37)%17)as i16-8};
                match x%10{
                    0..=3=>{
                        let delay=match i%8{0=>0,1=>63,2=>64,3=>65,4=>4097,5=>u64::MAX,_=>x%32};
                        let due=if i%29==0{a.now().saturating_sub(1)}else{a.now().saturating_add(delay)};
                        let r=a.schedule(k,due,p);assert_eq!(r,o.schedule(k,due,p));assert_eq!(r,b.schedule(k,due,p));assert_eq!(r,w.schedule(k,due,p));
                        if let Ok(Schedule::Inserted(t))=r{tokens.push(t)}
                    },
                    4=>{
                        let d=if i%11==0{u64::MAX}else{x%200};
                        let r=a.schedule_after(k,d,p);assert_eq!(r,o.schedule_after(k,d,p));assert_eq!(r,b.schedule_after(k,d,p));assert_eq!(r,w.schedule_after(k,d,p));
                        if let Ok(Schedule::Inserted(t))=r{tokens.push(t)}
                    },
                    5 if !tokens.is_empty()=>{
                        let t=tokens[(next(&mut h)as usize)%tokens.len()];let r=a.cancel(t);assert_eq!(r,o.cancel(t));assert_eq!(r,b.cancel(t));assert_eq!(r,w.cancel(t));
                    },
                    6|7=>{
                        let r=a.pop_due();assert_eq!(r,o.pop_due());assert_eq!(r,b.pop_due());assert_eq!(r,w.pop_due());
                        if let Some(e)=r{
                            if i%2==0{
                                let rr=a.schedule(e.key,a.now(),p);assert_eq!(rr,o.schedule(e.key,o.now(),p));assert_eq!(rr,b.schedule(e.key,b.now(),p));assert_eq!(rr,w.schedule(e.key,w.now(),p));
                                if let Ok(Schedule::Inserted(t))=rr{tokens.push(t)}
                            }
                        }
                    },
                    _=>{let r=a.advance();assert_eq!(r,o.advance());assert_eq!(r,b.advance());assert_eq!(r,w.advance());},
                }
                assert_eq!(a.now(),o.now());assert_eq!(a.len(),o.len());assert_eq!(a.len(),b.len());assert_eq!(a.len(),w.len());
                if i%101==0{exact_shape(&a,&o)}
            }
            for t in tokens{let r=a.cancel(t);assert_eq!(r,o.cancel(t));assert_eq!(r,b.cancel(t));assert_eq!(r,w.cancel(t));}
            exact_shape(&a,&o);assert_eq!(a.len(),0);
        }
    }
}
#[test]fn all_capacity_and_serial_errors_leave_exact_state(){
    for limit in [0,MAX_LIVE+1,usize::MAX]{assert!(matches!(Indexed::<u32>::new(0,limit),Err(Error::BadLimit)))}
    let mut a=Indexed::new(u64::MAX,2).unwrap();let mut o=Oracle::new(u64::MAX,2);a.next=Some(u64::MAX-1);o.next=Some(u64::MAX-1);
    assert_eq!(a.schedule_after(1,1,0),Err(Error::TickOverflow));
    for i in [1,2]{assert_eq!(a.schedule(i,u64::MAX,0),o.schedule(i,u64::MAX,0));}
    let before=a.backing();let r=a.schedule(1,u64::MAX,i16::MIN);assert_eq!(r,o.schedule(1,u64::MAX,i16::MIN));
    assert_eq!(a.schedule(1,u64::MAX-1,0),Err(Error::PastDue));
    assert_eq!(a.schedule(3,u64::MAX,0),Err(Error::Capacity));assert_eq!(a.backing(),before);exact_shape(&a,&o);
    assert_eq!(a.advance(),Err(Error::PendingDue));assert_eq!(a.pop_due(),o.pop_due());let before=a.backing();
    assert_eq!(a.schedule(3,u64::MAX,0),Err(Error::SerialExhausted));assert_eq!(a.backing(),before);
    assert_eq!(a.pop_due(),o.pop_due());assert_eq!(a.advance(),Err(Error::TickOverflow));exact_shape(&a,&o);
}
#[test]fn reentrant_exact_priority_order_and_stale_cancellation(){
    let mut q=Indexed::new(9,5).unwrap();
    let ins=|r|match r{Ok(Schedule::Inserted(t))=>t,_=>panic!()};
    let a=ins(q.schedule(1,9,0));let b=ins(q.schedule(2,9,0));let c=ins(q.schedule(3,9,i16::MIN));
    assert_eq!(q.schedule(1,10,i16::MIN),Ok(Schedule::Duplicate(a)));
    assert_eq!(q.advance(),Err(Error::PendingDue));assert_eq!(q.pop_due().unwrap().token(),c);
    let fresh=ins(q.schedule(3,9,-1));assert!(!q.cancel(c));assert_eq!(q.pop_due().unwrap().token(),fresh);
    assert_eq!(q.pop_due().unwrap().token(),a);assert_eq!(q.pop_due().unwrap().token(),b);assert_eq!(q.pop_due(),None);assert_eq!(q.advance(),Ok(10));
    assert!(!q.cancel(a));assert!(!q.cancel(b));
}
#[test]fn cancellation_churn_reuses_exact_empty_slots_and_max_delay(){
    let mut q=Indexed::new(0,129).unwrap();let mut tokens=Vec::new();
    for i in 0..129u32{let Ok(Schedule::Inserted(t))=q.schedule(i,if i%2==0{0}else{u64::MAX},i as i16)else{panic!()};tokens.push(t)}
    let before=q.backing();assert_eq!(before.high_water_slots,129);
    for t in tokens{assert!(q.cancel(t));assert!(!q.cancel(t));}
    assert_eq!(q.physical_events(),0);assert_eq!(q.index_entries(),0);assert_eq!(q.backing().vacant,129);
    for i in 0..200_000u32{
        let Ok(Schedule::Inserted(t))=q.schedule(i,if i%2==0{0}else{u64::MAX},-7)else{panic!()};
        assert!(q.cancel(t));assert!(!q.cancel(t));
        assert_eq!(q.backing().slot_capacity,before.slot_capacity);assert_eq!(q.backing().heap_capacity,before.heap_capacity);
    }
    exact_shape(&q,&Oracle::new(0,129));assert_eq!(q.metrics().peak_live,129);
}
#[test]fn explicit_empty_release_preserves_serial_now_and_rejects_live_trim(){
    let mut q=Indexed::new(71,128).unwrap();
    let mut tokens=Vec::new();
    for i in 0..128u32{
        let Ok(Schedule::Inserted(t))=q.schedule_after(i,0,0)else{panic!()};tokens.push(t);
    }
    let before=q.backing();assert!(!q.release_empty_capacity());assert_eq!(q.backing(),before);
    for &t in &tokens{assert!(q.cancel(t));}
    assert_eq!(q.backing().high_water_slots,128);assert!(q.release_empty_capacity());
    let b=q.backing();assert_eq!((b.high_water_slots,b.heap_capacity,b.slot_capacity,b.vector_backing_bytes),(0,0,0,0));
    assert_eq!(q.now(),71);assert_eq!(q.metrics().peak_live,128);
    let Ok(Schedule::Inserted(t))=q.schedule(0,71,0)else{panic!()};assert_eq!(t.serial,128);
    assert!(!q.cancel(tokens[0]));assert_eq!(q.pop_due().unwrap().token(),t);assert!(q.release_empty_capacity());assert_eq!(q.advance(),Ok(72));
    q.next=None;assert!(q.release_empty_capacity());assert_eq!(q.schedule(1,72,0),Err(Error::SerialExhausted));
}
