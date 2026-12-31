//! Original stable indexed min-heap experiment, exact old TickQueue API.
//! Not a game scheduler or a production default. Stable slab slots mean
//! only one compact key index lookup/removal, no map updates in heap sift.
#[allow(dead_code)]#[path="../queue.rs"]pub mod queue;
use queue::{Event,Token,Schedule,Error,Metrics,TickQueue,MAX_LIVE};
use std::collections::{BTreeMap,btree_map::Entry};
const NONE:u32=u32::MAX;
struct Node<K>{event:Event<K>,position:u32}
enum Slot<K>{Occupied(Node<K>),Vacant{next:u32}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Backing{
    pub live:usize,pub vacant:usize,pub high_water_slots:usize,
    pub heap_capacity:usize,pub slot_capacity:usize,pub vector_backing_bytes:usize,
    pub key_index_entries:usize,pub key_index_logical_bytes:usize,pub inline_bytes:usize,
}
pub struct Indexed<K:Copy+Ord>{
    now:u64,limit:usize,next:Option<u64>,
    heap:Vec<u32>,slots:Vec<Slot<K>>,free:u32,by_key:BTreeMap<K,u32>,metrics:Metrics,
}
/// Grow geometrically, request no more than the validated live bound.
/// Vec's actual reported capacity is measured separately (allocator
/// rounding/physical allocation is not an OOM-proof budget).
fn reserve_one<T>(v:&mut Vec<T>,limit:usize){
    if v.len()==v.capacity(){
        debug_assert!(v.len()<limit);
        let target=v.capacity().saturating_mul(2).max(4).min(limit);
        v.reserve_exact(target-v.len());
    }
}
impl<K:Copy+Ord> Indexed<K>{
    pub fn new(now:u64,limit:usize)->Result<Self,Error>{
        if limit==0||limit>MAX_LIVE{return Err(Error::BadLimit)}
        Ok(Self{now,limit,next:Some(0),heap:Vec::new(),slots:Vec::new(),free:NONE,by_key:BTreeMap::new(),metrics:Metrics::default()})
    }
    #[inline]fn node(&self,id:u32)->&Node<K>{match &self.slots[id as usize]{Slot::Occupied(n)=>n,Slot::Vacant{..}=>unreachable!("live heap/index slot")}}
    #[inline]fn node_mut(&mut self,id:u32)->&mut Node<K>{match &mut self.slots[id as usize]{Slot::Occupied(n)=>n,Slot::Vacant{..}=>unreachable!("live heap/index slot")}}
    #[inline]fn less(&self,a:u32,b:u32)->bool{self.node(a).event<self.node(b).event}
    /// Hole sift: one full event record per slab slot, heap carries only
    /// stable u32 IDs. Moving a heap ID updates its slot position directly.
    fn sift_up(&mut self,mut p:usize){
        let id=self.heap[p];
        while p>0{
            let parent=(p-1)/2;let prior=self.heap[parent];
            if !self.less(id,prior){break}
            self.heap[p]=prior;self.node_mut(prior).position=p as u32;p=parent;
        }
        self.heap[p]=id;self.node_mut(id).position=p as u32;
    }
    fn sift_down(&mut self,mut p:usize){
        let id=self.heap[p];let len=self.heap.len();
        loop{
            let left=p*2+1;if left>=len{break}
            let right=left+1;
            let child=if right<len&&self.less(self.heap[right],self.heap[left]){right}else{left};
            let prior=self.heap[child];if !self.less(prior,id){break}
            self.heap[p]=prior;self.node_mut(prior).position=p as u32;p=child;
        }
        self.heap[p]=id;self.node_mut(id).position=p as u32;
    }
    /// Physically remove the heap element and exact index entry, replace
    /// the complete Event node with only a vacant next-free index. No
    /// cancelled event or tombstone remains pending or in either index.
    /// Empty capacity is reclaimed on next insertion without allocation.
    fn remove_heap(&mut self,id:u32)->Event<K>{
        let event=self.node(id).event;let p=self.node(id).position as usize;
        assert_eq!(self.heap.swap_remove(p),id);
        if p<self.heap.len(){
            let moved=self.heap[p];self.node_mut(moved).position=p as u32;
            if p>0&&self.less(moved,self.heap[(p-1)/2]){self.sift_up(p)}
            else{self.sift_down(p)}
        }
        // Caller has already removed the exact key-index entry.
        self.slots[id as usize]=Slot::Vacant{next:self.free};self.free=id;event
    }
    fn root(&self)->Option<Event<K>>{self.heap.first().map(|&id|self.node(id).event)}
    /// Explicit memory-pressure release ONLY after all events have been
    /// emitted or cancelled. No skipped tick, serial reuse or live
    /// cancellation. Never automatic: warm/churn workloads may retain
    /// an empty reusable slab to avoid backing allocation on next event.
    pub fn release_empty_capacity(&mut self)->bool{
        if !self.heap.is_empty(){return false}
        debug_assert!(self.by_key.is_empty());
        self.heap=Vec::new();self.slots=Vec::new();self.by_key=BTreeMap::new();self.free=NONE;
        true
    }
    pub fn physical_events(&self)->usize{self.heap.len()}
    pub fn index_entries(&self)->usize{self.by_key.len()}
    pub fn backing(&self)->Backing{
        Backing{live:self.heap.len(),vacant:self.slots.len()-self.heap.len(),high_water_slots:self.slots.len(),
            heap_capacity:self.heap.capacity(),slot_capacity:self.slots.capacity(),
            vector_backing_bytes:self.heap.capacity()*size_of::<u32>()+self.slots.capacity()*size_of::<Slot<K>>(),
            key_index_entries:self.by_key.len(),key_index_logical_bytes:self.by_key.len()*(size_of::<K>()+size_of::<u32>()),
            inline_bytes:size_of::<Self>()}
    }
}
impl<K:Copy+Ord> TickQueue<K> for Indexed<K>{
    fn now(&self)->u64{self.now}
    fn len(&self)->usize{self.heap.len()}
    fn metrics(&self)->Metrics{self.metrics}
    fn schedule(&mut self,key:K,due:u64,priority:i16)->Result<Schedule<K>,Error>{
        if due<self.now{return Err(Error::PastDue)}
        // One BTree search: a vacant Entry inserts at the same lookup
        // location, and duplicate returns existing node's exact token.
        let vacant=match self.by_key.entry(key){
            Entry::Occupied(e)=>{
                let id=*e.get();let Slot::Occupied(n)=&self.slots[id as usize]else{unreachable!("key index")};
                return Ok(Schedule::Duplicate(n.event.token()))
            },
            Entry::Vacant(v)=>v,
        };
        if self.heap.len()>=self.limit{return Err(Error::Capacity)}
        let serial=self.next.ok_or(Error::SerialExhausted)?;
        let node=Node{event:Event{due,priority,serial,key},position:self.heap.len()as u32};
        // All observable error checks above. No requests to reserve beyond
        // the validated maximum live count; vacant slots reused immediately.
        reserve_one(&mut self.heap,self.limit);
        let id=if self.free!=NONE{
            let id=self.free;
            self.free=match self.slots[id as usize]{Slot::Vacant{next}=>next,Slot::Occupied(_)=>unreachable!("free slot")};
            self.slots[id as usize]=Slot::Occupied(node);id
        }else{
            debug_assert!(self.slots.len()<self.limit);
            reserve_one(&mut self.slots,self.limit);
            let id=self.slots.len()as u32;self.slots.push(Slot::Occupied(node));id
        };
        self.heap.push(id);vacant.insert(id);
        self.sift_up(self.heap.len()-1);self.next=serial.checked_add(1);
        self.metrics.peak_live=self.metrics.peak_live.max(self.heap.len());
        Ok(Schedule::Inserted(Token{key,serial}))
    }
    fn cancel(&mut self,t:Token<K>)->bool{
        let Entry::Occupied(e)=self.by_key.entry(t.key)else{return false};
        let id=*e.get();let Slot::Occupied(n)=&self.slots[id as usize]else{unreachable!("key index")};
        if n.event.serial!=t.serial{return false}
        // Remove by the previously located entry, no second key search.
        assert_eq!(e.remove(),id);self.remove_heap(id);true
    }
    fn pop_due(&mut self)->Option<Event<K>>{
        let id=*self.heap.first()?;
        let e=self.node(id).event;if e.due!=self.now{return None}
        assert_eq!(self.by_key.remove(&e.key),Some(id));Some(self.remove_heap(id))
    }
    fn advance(&mut self)->Result<u64,Error>{
        if self.root().is_some_and(|e|e.due==self.now){return Err(Error::PendingDue)}
        self.now=self.now.checked_add(1).ok_or(Error::TickOverflow)?;Ok(self.now)
    }
}
#[cfg(test)]#[path="tests.rs"]mod tests;
