// Appended ONLY to the pinned approved Indexed source in a generated
// temporary test/benchmark module. Original indexed-heap files untouched.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum CompactError{EmptyUseRelease,PendingDue,Corrupt,Budget,NoGain,Allocation}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct CompactLimits{
    /// Existing old heap+slot vector backing plus both replacement
    /// vectors (requested logical bytes; allocator rounding not promised).
    /// The existing key map is reused, never duplicated/allocated here.
    pub max_peak_vector_bytes:usize,
    pub min_vector_saving_bytes:usize,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct CompactReport{
    pub live:usize,pub prior_slots:usize,pub compact_slots:usize,
    pub prior_heap_capacity:usize,pub prior_slot_capacity:usize,
    pub compact_heap_capacity:usize,pub compact_slot_capacity:usize,
    pub old_vector_bytes:usize,pub new_vector_bytes:usize,pub peak_vector_bytes:usize,
    pub key_index_entries:usize,
}
fn vector_bytes<K>(heap:usize,slots:usize)->Option<usize>{
    heap.checked_mul(size_of::<u32>())?.checked_add(slots.checked_mul(size_of::<Slot<K>>())?)
}
impl<K:Copy+Ord> Indexed<K>{
    /// Exact structural inspection with bounded linear slot/free traversal.
    /// Duplicate serial validation is later done in replacement heap's own
    /// already charged scratch, with no additional allocation. Public
    /// queue states always satisfy these invariants; private corruption
    /// injection tests prove fail-closed checks.
    fn validate_compaction_shape(&self)->Result<(),CompactError>{
        let n=self.heap.len();
        if self.limit==0||self.limit>MAX_LIVE||n>self.limit||self.slots.len()>self.limit||
            n>self.slots.len()||self.by_key.len()!=n||self.metrics.peak_live<n||self.metrics.peak_live>self.limit{
            return Err(CompactError::Corrupt)
        }
        for (i,&id)in self.heap.iter().enumerate(){
            let Some(Slot::Occupied(node))=self.slots.get(id as usize)else{return Err(CompactError::Corrupt)};
            if node.position as usize!=i||node.event.due<self.now||
                self.next.is_some_and(|next|node.event.serial>=next){
                return Err(CompactError::Corrupt)
            }
            if i>0{
                let p=self.heap[(i-1)/2];
                let Some(Slot::Occupied(parent))=self.slots.get(p as usize)else{return Err(CompactError::Corrupt)};
                if parent.event>node.event{return Err(CompactError::Corrupt)}
            }
        }
        let mut occupied=0;
        for (id,s)in self.slots.iter().enumerate(){
            if let Slot::Occupied(node)=s{
                if self.heap.get(node.position as usize)!=Some(&(id as u32)){return Err(CompactError::Corrupt)}
                occupied+=1;
            }
        }
        if occupied!=n{return Err(CompactError::Corrupt)}
        // Exact bijection with one ordered map traversal, not N searches.
        // Each distinct map key must match its exact occupied node key
        // and location. Map.len == live, heap position checks guarantee
        // unique live IDs, so this is a one-to-one complete map of nodes.
        for (key,&id)in &self.by_key{
            let Some(Slot::Occupied(node))=self.slots.get(id as usize)else{return Err(CompactError::Corrupt)};
            if node.event.key!=*key||self.heap.get(node.position as usize)!=Some(&id){return Err(CompactError::Corrupt)}
        }
        // Exact free chain: all vacancies and only vacancies, no cycles.
        let expected=self.slots.len()-n;let mut count=0;let mut p=self.free;
        while p!=NONE{
            if count>=expected{return Err(CompactError::Corrupt)}
            let Some(Slot::Vacant{next})=self.slots.get(p as usize)else{return Err(CompactError::Corrupt)};
            p=*next;count+=1;
        }
        if count!=expected{return Err(CompactError::Corrupt)}
        Ok(())
    }
    /// Explicit safe-phase live compaction. Caller must be outside any
    /// event callback and current due set must already be drained. A few
    /// future live events may remain. Do not release/retime/renumber any
    /// event; preserve exact heap order, key+serial tokens, next serial,
    /// now and metrics. Safe Rust, no map reallocation or new map.
    pub fn compact_live(&mut self,limits:CompactLimits)->Result<CompactReport,CompactError>{
        self.validate_compaction_shape()?;
        let n=self.heap.len();if n==0{return Err(CompactError::EmptyUseRelease)}
        if self.root().is_some_and(|e|e.due==self.now){return Err(CompactError::PendingDue)}
        let old_heap=self.heap.capacity();let old_slots=self.slots.capacity();
        let old=vector_bytes::<K>(old_heap,old_slots).ok_or(CompactError::Budget)?;
        let requested=vector_bytes::<K>(n,n).ok_or(CompactError::Budget)?;
        let required_saving=limits.min_vector_saving_bytes.max(1);
        let enough=|new|old.checked_sub(new).is_some_and(|saving|saving>=required_saving);
        if !enough(requested){return Err(CompactError::NoGain)}
        let peak=old.checked_add(requested).ok_or(CompactError::Budget)?;
        if peak>limits.max_peak_vector_bytes{return Err(CompactError::Budget)}
        // Both requested replacement vectors coexist with all old backing.
        // Exact capacity reported by Vec is checked too, prior to copying
        // or mutating old data. Allocator internal rounding/transients are
        // not a physical memory bound. Any allocation failure drops local
        // scratch and leaves the entire old queue untouched.
        let mut heap=Vec::<u32>::new();let mut slots=Vec::<Slot<K>>::new();
        heap.try_reserve_exact(n).map_err(|_|CompactError::Allocation)?;
        slots.try_reserve_exact(n).map_err(|_|CompactError::Allocation)?;
        let new=vector_bytes::<K>(heap.capacity(),slots.capacity()).ok_or(CompactError::Budget)?;
        if !enough(new){return Err(CompactError::NoGain)}
        let peak=old.checked_add(new).ok_or(CompactError::Budget)?;
        if peak>limits.max_peak_vector_bytes{return Err(CompactError::Budget)}
        // Stable new ID is old heap position, not a new event serial.
        // All positions already structurally validated. New vectors hold
        // exactly the same ordered heap of events as the old heap.
        for (p,&id)in self.heap.iter().enumerate(){
            let event=self.node(id).event;
            slots.push(Slot::Occupied(Node{event,position:p as u32}));heap.push(p as u32);
        }
        // Use replacement heap Vec as in-place scratch to validate unique
        // live serials without another allocation. Sort indices by serial,
        // reject duplicates, then restore exact original heap-position IDs.
        let serial=|id:u32|match &slots[id as usize]{Slot::Occupied(node)=>node.event.serial,Slot::Vacant{..}=>unreachable!("compact scratch")};
        heap.sort_unstable_by_key(|&id|serial(id));
        if heap.windows(2).any(|p|serial(p[0])==serial(p[1])){return Err(CompactError::Corrupt)}
        for (p,id)in heap.iter_mut().enumerate(){*id=p as u32}
        let report=CompactReport{live:n,prior_slots:self.slots.len(),compact_slots:slots.len(),
            prior_heap_capacity:old_heap,prior_slot_capacity:old_slots,compact_heap_capacity:heap.capacity(),compact_slot_capacity:slots.capacity(),
            old_vector_bytes:old,new_vector_bytes:new,peak_vector_bytes:peak,key_index_entries:self.by_key.len()};
        // No new allocation or fallible state validation after this point.
        // One in-place map value traversal: old slot position IS the new
        // compact ID. All old ids/positions were validated exactly above;
        // no key searches or key/serial mutation. Map backing is identical.
        for id in self.by_key.values_mut(){
            let Slot::Occupied(node)=&self.slots[*id as usize]else{unreachable!("prevalidated map slot")};
            *id=node.position;
        }
        self.heap=heap;self.slots=slots;self.free=NONE;
        Ok(report)
    }
}
