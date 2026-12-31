//! Original bounded synchronous persistent-leaf distance model; not a
//! general vanilla neighbor scheduler, leaf decay or Minecraft world.
pub const AIR:u8=0;pub const LOG:u8=8;pub const BARRIER:u8=9;pub const UNKNOWN:u8=10;
pub const MAX_AXIS:usize=64;pub const MAX_CELLS:usize=MAX_AXIS*MAX_AXIS*MAX_AXIS;
#[inline]pub fn is_leaf(v:u8)->bool{(1..=7).contains(&v)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{Bounds,Length,State,Order,Current,TickOverflow,Allocation}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Shape{w:usize,h:usize,d:usize}
impl Shape{
 pub fn new(w:usize,h:usize,d:usize)->Result<Self,Error>{if !(1..=MAX_AXIS).contains(&w)||!(1..=MAX_AXIS).contains(&h)||!(1..=MAX_AXIS).contains(&d){return Err(Error::Bounds)}Ok(Self{w,h,d})}
 pub fn len(self)->usize{self.w*self.h*self.d}
 pub fn index(self,x:usize,y:usize,z:usize)->Option<usize>{(x<self.w&&y<self.h&&z<self.d).then(||(y*self.d+z)*self.w+x)}
 #[inline]fn neighbors(self,i:usize)->[Option<usize>;6]{
    let x=i%self.w;let z=(i/self.w)%self.d;let y=i/(self.w*self.d);let plane=self.w*self.d;
    [if x>0{Some(i-1)}else{None},if x+1<self.w{Some(i+1)}else{None},if z>0{Some(i-self.w)}else{None},if z+1<self.d{Some(i+self.w)}else{None},if y>0{Some(i-plane)}else{None},if y+1<self.h{Some(i+plane)}else{None}]
 }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Edit{pub index:usize,pub expected:u8,pub value:u8}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Step{pub tick:u64,pub visited:usize,pub evaluated:usize,pub changed:usize,pub pending_next:usize}
fn zero_vec<T:Copy>(n:usize,v:T)->Result<Vec<T>,Error>{let mut x=Vec::new();x.try_reserve_exact(n).map_err(|_|Error::Allocation)?;if x.capacity()!=n{return Err(Error::Allocation)}x.resize(n,v);Ok(x)}
/// One u64 bit per cell; nonempty words summary, then top word. Max64³
/// cells =>4096 data words=>64 summary words=>one top word. Exact marks,
/// no dirty-list duplicates, no high-water Vec growth or full-grid clear.
struct Dirty{words:Vec<u64>,summary:Vec<u64>,top:u64,count:usize}
impl Dirty{
 fn new(n:usize)->Result<Self,Error>{let words=n.div_ceil(64);let summary=words.div_ceil(64);debug_assert!(summary<=64);Ok(Self{words:zero_vec(words,0)?,summary:zero_vec(summary,0)?,top:0,count:0})}
 #[inline]fn mark(&mut self,i:usize){let w=i/64;let m=1u64<<(i%64);let old=self.words[w];if old&m!=0{return}self.words[w]=old|m;self.count+=1;
    if old==0{let j=w/64;self.summary[j]|=1u64<<(w%64);self.top|=1u64<<j;}}
 fn indices(&self)->Indices<'_>{Indices{src:self,top:self.top,summary_bits:0,summary_index:0,bits:0,word_index:0}}
 fn clear(&mut self){let mut top=self.top;while top!=0{let j=top.trailing_zeros()as usize;top&=top-1;let mut s=self.summary[j];while s!=0{let k=s.trailing_zeros()as usize;s&=s-1;self.words[j*64+k]=0;}self.summary[j]=0;}self.top=0;self.count=0;}
 fn backing(&self)->usize{8*(self.words.capacity()+self.summary.capacity())}
}
struct Indices<'a>{src:&'a Dirty,top:u64,summary_bits:u64,summary_index:usize,bits:u64,word_index:usize}
impl Iterator for Indices<'_>{type Item=usize;#[inline]fn next(&mut self)->Option<usize>{loop{
    if self.bits!=0{let i=self.bits.trailing_zeros()as usize;self.bits&=self.bits-1;return Some(self.word_index*64+i)}
    if self.summary_bits!=0{let i=self.summary_bits.trailing_zeros()as usize;self.summary_bits&=self.summary_bits-1;self.word_index=self.summary_index*64+i;self.bits=self.src.words[self.word_index];continue}
    if self.top!=0{let i=self.top.trailing_zeros()as usize;self.top&=self.top-1;self.summary_index=i;self.summary_bits=self.src.summary[i];continue}
    return None
 }}}
/// `u8` distances1..7 are **persistent** leaves. LOG=8 is source, all
/// other supported states are barriers to distance propagation. UNKNOWN
/// denotes explicitly unavailable in this synthetic model, *not air*;
/// unknown/exterior do not transmit in this closed finite model. Real
/// reference fixture must validate known surrounding geometry separately.
#[inline]fn desired(shape:Shape,cells:&[u8],i:usize)->u8{
 let mut v=7;for j in shape.neighbors(i).into_iter().flatten(){let x=cells[j];if x==LOG{return 1}if is_leaf(x){v=v.min((x+1).min(7))}}v
}
pub struct World<const FRONTIER:bool>{shape:Shape,cells:Vec<u8>,scratch:Vec<u8>,dirty:Option<(Dirty,Dirty)>,tick:u64}
impl<const F:bool>World<F>{
 pub fn new(shape:Shape,initial:&[u8],tick:u64)->Result<Self,Error>{let n=shape.len();if initial.len()!=n{return Err(Error::Length)}if initial.iter().any(|&v|v>UNKNOWN){return Err(Error::State)}
    let mut cells=zero_vec(n,0)?;cells.copy_from_slice(initial);let scratch=zero_vec(n,0)?;let dirty=if F{let mut d=Dirty::new(n)?;for(i,&v)in cells.iter().enumerate(){if is_leaf(v){d.mark(i)}}Some((d,Dirty::new(n)?))}else{None};
    Ok(Self{shape,cells,scratch,dirty,tick})
 }
 pub fn shape(&self)->Shape{self.shape}
 pub fn cells(&self)->&[u8]{&self.cells}
 pub fn tick(&self)->u64{self.tick}
 pub fn pending(&self)->usize{self.dirty.as_ref().map_or(0,|(d,_)|d.count)}
 pub fn backing(&self)->usize{self.cells.capacity()+self.scratch.capacity()+self.dirty.as_ref().map_or(0,|(d,n)|d.backing()+n.backing())}
 /// Entire sorted unique batch validated before changes; expected exact
 /// current raw state. No tick change, no automatic propagation here.
 /// Changed cell/type edits mark the edited leaf and adjacent leaf cells
 /// once, reusing existing dirty state; multiple edits dedup by bitset.
 pub fn edit(&mut self,edits:&[Edit])->Result<usize,Error>{
    if edits.len()>self.cells.len(){return Err(Error::Length)}let mut prior=None;
    for &e in edits{if e.index>=self.cells.len(){return Err(Error::Bounds)}if prior.is_some_and(|p|p>=e.index){return Err(Error::Order)}prior=Some(e.index);if e.value>UNKNOWN||e.expected>UNKNOWN{return Err(Error::State)}if self.cells[e.index]!=e.expected{return Err(Error::Current)}}
    let mut n=0;for e in edits{if e.value!=e.expected{self.cells[e.index]=e.value;n+=1;}}
    if let Some((d,_))=&mut self.dirty{for e in edits{if e.value!=e.expected{if is_leaf(self.cells[e.index]){d.mark(e.index)}for i in self.shape.neighbors(e.index).into_iter().flatten(){if is_leaf(self.cells[i]){d.mark(i)}}}}}
    Ok(n)
 }
 /// One synchronous tick: derive from old neighbor distances, stage
 /// changed values, then apply. No in-place propagation in compute pass.
 /// Every successful call advances exactly one even when no work (idle),
 /// overflow refused before mutation. No decay, physics or block edits.
 pub fn step(&mut self)->Result<Step,Error>{
    let tick=self.tick.checked_add(1).ok_or(Error::TickOverflow)?;let mut evaluated=0;let mut changed=0;
    let visited;if let Some((current,next))=&mut self.dirty{
        debug_assert_eq!(next.count,0);visited=current.count;
        for i in current.indices(){let old=self.cells[i];if !is_leaf(old){continue}evaluated+=1;let v=desired(self.shape,&self.cells,i);if v!=old{self.scratch[i]=v;}}
        for i in current.indices(){let v=self.scratch[i];if v==0{continue}self.scratch[i]=0;self.cells[i]=v;changed+=1;
            for j in self.shape.neighbors(i).into_iter().flatten(){if is_leaf(self.cells[j]){next.mark(j)}}}
        current.clear();std::mem::swap(current,next);
    }else{
        visited=self.cells.len();for (i,&old)in self.cells.iter().enumerate(){if !is_leaf(old){continue}evaluated+=1;let v=desired(self.shape,&self.cells,i);if v!=old{self.scratch[i]=v;}}
        for (i,s)in self.scratch.iter_mut().enumerate(){if *s!=0{self.cells[i]=*s;*s=0;changed+=1;}}
    }
    self.tick=tick;Ok(Step{tick,visited,evaluated,changed,pending_next:self.pending()})
 }
}
#[cfg(test)]#[path="tests.rs"]mod tests;
