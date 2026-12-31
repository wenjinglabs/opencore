// Explicit no-intervening-mutation due extraction study, not a generic
// callback executor. Appended to pinned Indexed; no production defaults.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum BatchPolicy{RepeatedPop,ScanAllFit,AdaptiveAllFit}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum BatchPath{Pop,Bulk}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct BatchReport{
    pub removed:usize,pub path:BatchPath,
    /// Heap entries inspected by nonmutating due-prefix preflight (far
    /// subtrees pruned). Count stops after out.len()+1 due to prove split.
    pub inspected:usize,
    /// Heap slots scanned for full-fit bulk removal; otherwise zero.
    pub heap_scanned:usize,
}
// Measured host study threshold only, no claim universal optimum.
const BATCH_MIN_LIVE:usize=256;
const BATCH_MIN_DUE:usize=128;
impl<K:Copy+Ord> Indexed<K>{
    /// Count currently due nodes of an ordered heap, not key-index or
    /// tombstones. If a node is later than now, every descendant is later.
    /// A DFS frontier stores at most one pending sibling per heap level,
    /// bounded by usize bit width (current MAX_LIVE 1,048,576).
    fn due_fit(&self,max:usize)->(Option<usize>,usize){
        if self.heap.is_empty(){return(Some(0),0)}
        let mut stack=[0usize;usize::BITS as usize];let mut top=1;let mut count=0;let mut inspected=0;
        while top!=0{top-=1;let p=stack[top];let node=self.node(self.heap[p]);inspected+=1;
            if node.event.due!=self.now{debug_assert!(node.event.due>self.now);continue}
            count+=1;if count>max{return(None,inspected)}
            let left=p*2+1;let right=left+1;
            if right<self.heap.len(){stack[top]=right;top+=1}
            if left<self.heap.len(){stack[top]=left;top+=1}
        }(Some(count),inspected)
    }
    fn batch_pop(&mut self,out:&mut[Event<K>],inspected:usize)->BatchReport{
        let mut removed=0;for v in out{let Some(e)=self.pop_due()else{break};*v=e;removed+=1;}
        BatchReport{removed,path:BatchPath::Pop,inspected,heap_scanned:0}
    }
    /// Exact full due set fits the caller buffer. Zero heap scratch: scan
    /// live heap IDs, physically delete due event/key, compact surviving
    /// IDs in original array, reset positions and linear bottom-up heapify.
    /// When ALL pending events are due, clearing the entire map avoids
    /// repeated lookups; slab free list still built (no tombstones or data
    /// retained within vacant slots). Copy output sorted by exact unique
    /// priority/serial order, never key-locality reorder.
    fn batch_bulk_fit(&mut self,out:&mut[Event<K>],count:usize,inspected:usize)->BatchReport{
        let old=self.heap.len();debug_assert!(count>0&&count<=out.len()&&count<=old);
        let all=count==old;let mut kept=0;let mut removed=0;
        for p in 0..old{
            let id=self.heap[p];let e=self.node(id).event;
            if e.due==self.now{
                out[removed]=e;removed+=1;
                if !all{assert_eq!(self.by_key.remove(&e.key),Some(id));}
                self.slots[id as usize]=Slot::Vacant{next:self.free};self.free=id;
            }else{
                self.heap[kept]=id;self.node_mut(id).position=kept as u32;kept+=1;
            }
        }
        assert_eq!(removed,count);self.heap.truncate(kept);
        if all{self.by_key.clear()}
        // All removed events have identical absolute due; serials unique.
        out[..removed].sort_unstable_by_key(|e|(e.priority,e.serial));
        for p in (0..self.heap.len()/2).rev(){self.sift_down(p)}
        BatchReport{removed,path:BatchPath::Bulk,inspected,heap_scanned:old}
    }
    /// Explicitly extract up to `out.len()` repeated pop_due results with
    /// NO intervening queue operations. Output prefix only; untouched suffix.
    /// Does not run callbacks, advance time, reassign next serial, change
    /// ordering, or skip due events. Physical free-list order may differ;
    /// public pending state/metrics/capacity and token semantics do not.
    /// Caller MUST NOT use this as replacement for interleaved callbacks:
    /// event A may cancel event B or schedule an earlier-priority event C
    /// in this tick; such general execution must continue to call pop_due
    /// between callback effects. Preextraction would change those results.
    /// K follows the pinned queue requirement of stable total Ord.
    pub fn drain_due_into(&mut self,out:&mut[Event<K>],policy:BatchPolicy)->BatchReport{
        let n=self.heap.len();if out.is_empty()||n==0||self.root().is_none_or(|e|e.due!=self.now){return BatchReport{removed:0,path:BatchPath::Pop,inspected:0,heap_scanned:0}}
        if policy==BatchPolicy::RepeatedPop{return self.batch_pop(out,0)}
        let threshold=BATCH_MIN_DUE.max(n.div_ceil(4));
        if policy==BatchPolicy::AdaptiveAllFit&&(n<BATCH_MIN_LIVE||out.len()<threshold){return self.batch_pop(out,0)}
        let (fit,inspected)=self.due_fit(out.len());
        if let Some(k)=fit{if k>0&&(policy==BatchPolicy::ScanAllFit||k>=threshold){return self.batch_bulk_fit(out,k,inspected)}}
        self.batch_pop(out,inspected)
    }
}
