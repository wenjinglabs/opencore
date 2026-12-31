// Explicit density-aware persistent-leaf reference experiment. Appended to
// pinned original leaf.rs; no existing model/Kotlin/production changes.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum AdaptivePolicy{Conservative,Aggressive}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Thresholds{pub bulk_edit:usize,pub dense_scan:usize,pub next_all:usize}
impl AdaptivePolicy{
 pub fn thresholds(self,n:usize)->Thresholds{match self{
    Self::Conservative=>Thresholds{bulk_edit:64.max(n.div_ceil(4)),dense_scan:64.max(n-n/4),next_all:64.max(n.div_ceil(2))},
    Self::Aggressive=>Thresholds{bulk_edit:64.max(n.div_ceil(8)),dense_scan:64.max(n.div_ceil(2)),next_all:64.max(n.div_ceil(4))},
 }}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct AdaptiveStep{pub stats:Step,pub used_dense:bool,pub input_all:bool,pub next_all:bool}
pub struct AdaptiveWorld{shape:Shape,cells:Vec<u8>,scratch:Vec<u8>,current:Dirty,next:Dirty,all:bool,tick:u64,threshold:Thresholds}
#[inline]fn stage_neighbor_dirty(shape:Shape,cells:&[u8],i:usize,d:&mut Dirty){for j in shape.neighbors(i).into_iter().flatten(){if is_leaf(cells[j]){d.mark(j)}}}
impl AdaptiveWorld{
 pub fn new(shape:Shape,initial:&[u8],tick:u64,policy:AdaptivePolicy)->Result<Self,Error>{
    let n=shape.len();if initial.len()!=n{return Err(Error::Length)}if initial.iter().any(|&v|v>UNKNOWN){return Err(Error::State)}let mut cells=zero_vec(n,0)?;cells.copy_from_slice(initial);
    // Every cell conservatively eligible initially, without eagerly
    // enumerating/marking every leaf. Both bitsets empty and fixed size.
    Ok(Self{shape,cells,scratch:zero_vec(n,0)?,current:Dirty::new(n)?,next:Dirty::new(n)?,all:true,tick,threshold:policy.thresholds(n)})
 }
 pub fn shape(&self)->Shape{self.shape}
 pub fn cells(&self)->&[u8]{&self.cells}
 pub fn tick(&self)->u64{self.tick}
 pub fn thresholds(&self)->Thresholds{self.threshold}
 /// All sentinel is conservative n-cell pending work, NOT exact leaf
 /// count. If false this is exact deduplicated sparse candidate count.
 pub fn pending(&self)->usize{if self.all{self.cells.len()}else{self.current.count}}
 pub fn all_pending(&self)->bool{self.all}
 pub fn backing(&self)->usize{self.cells.capacity()+self.scratch.capacity()+self.current.backing()+self.next.backing()}
 /// Same sorted unique atomic validation, now count actual changes during
 /// preflight. Large changed set can conservatively invalidate whole grid
 /// by sentinel, skipping one mark per edited+adjacent cell. No-op and
 /// invalid requests never change existing sentinel/dirty state.
 pub fn edit(&mut self,edits:&[Edit])->Result<usize,Error>{
    if edits.len()>self.cells.len(){return Err(Error::Length)}let mut prior=None;let mut changed=0usize;
    for &e in edits{if e.index>=self.cells.len(){return Err(Error::Bounds)}if prior.is_some_and(|p|p>=e.index){return Err(Error::Order)}prior=Some(e.index);if e.value>UNKNOWN||e.expected>UNKNOWN{return Err(Error::State)}if self.cells[e.index]!=e.expected{return Err(Error::Current)}changed+=usize::from(e.value!=e.expected);}
    if changed==0{return Ok(0)}
    for e in edits{if e.value!=e.expected{self.cells[e.index]=e.value;}}
    if self.all{return Ok(changed)}
    if changed>=self.threshold.bulk_edit{self.current.clear();self.all=true;return Ok(changed)}
    for e in edits{if e.value!=e.expected{
        if is_leaf(self.cells[e.index]){self.current.mark(e.index)}stage_neighbor_dirty(self.shape,&self.cells,e.index,&mut self.current);
    }}Ok(changed)
 }
 pub fn step(&mut self)->Result<AdaptiveStep,Error>{
    let tick=self.tick.checked_add(1).ok_or(Error::TickOverflow)?;
    // Exact proven-empty frontier: still advance one authoritative tick.
    // No neighbor recompute, sentinel mutation or synthetic skip.
    if !self.all&&self.current.count==0{debug_assert_eq!(self.next.count,0);self.tick=tick;return Ok(AdaptiveStep{stats:Step{tick,visited:0,evaluated:0,changed:0,pending_next:0},used_dense:false,input_all:false,next_all:false})}
    let input_all=self.all;let use_dense=input_all||self.current.count>=self.threshold.dense_scan;
    debug_assert!(!self.all||self.current.count==0);debug_assert_eq!(self.next.count,0);
    // Exact old-state synchronous staging. If dense, let a sequential
    // scan be the conservative superset of pending work; no approximation.
    let mut changed=0;let mut evaluated=0;let visited=if use_dense{self.cells.len()}else{self.current.count};
    if use_dense{
        for(i,&old)in self.cells.iter().enumerate(){if !is_leaf(old){continue}evaluated+=1;let v=desired(self.shape,&self.cells,i);if v!=old{self.scratch[i]=v;changed+=1;}}
    }else{
        for i in self.current.indices(){let old=self.cells[i];if !is_leaf(old){continue}evaluated+=1;let v=desired(self.shape,&self.cells,i);if v!=old{self.scratch[i]=v;changed+=1;}}
    }
    // Predict only work-set size, not a state approximation. If many
    // leaves changed, next All sentinel avoids dense neighbor-mark cost.
    // Otherwise rebuild precise next dirty leaf-neighbor set from actual
    // changed cells (on actual apply) and return to sparse eligibility.
    let next_all=changed>=self.threshold.next_all;
    if use_dense{
        if next_all{for(i,s)in self.scratch.iter_mut().enumerate(){if *s!=0{self.cells[i]=*s;*s=0}}}
        else{for(i,s)in self.scratch.iter_mut().enumerate(){if *s!=0{self.cells[i]=*s;*s=0;stage_neighbor_dirty(self.shape,&self.cells,i,&mut self.next)}}}
    }else if next_all{
        for i in self.current.indices(){let v=self.scratch[i];if v!=0{self.cells[i]=v;self.scratch[i]=0}}
    }else{
        for i in self.current.indices(){let v=self.scratch[i];if v!=0{self.cells[i]=v;self.scratch[i]=0;stage_neighbor_dirty(self.shape,&self.cells,i,&mut self.next)}}
    }
    self.current.clear();std::mem::swap(&mut self.current,&mut self.next);self.all=next_all;self.tick=tick;debug_assert!(!self.all||self.current.count==0);
    Ok(AdaptiveStep{stats:Step{tick,visited,evaluated,changed,pending_next:self.pending()},used_dense:use_dense,input_all,next_all})
 }
}
