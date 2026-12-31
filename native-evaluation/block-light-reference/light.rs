//! Original finite block-light model: air, opaque stone, opaque glowstone(15).
//! No skylight, transparent/partial shapes, colored light, unloaded chunks,
//! or light-engine scheduling. Outside this finite grid admits no incoming
//! light. Six unit-cost neighbors; positive influence radius at most 14.
use std::collections::VecDeque;
pub const MAX_LEVEL:u8=15;
const RADIUS:usize=14;
const MAX_DIM:usize=128;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(u8)]
pub enum Block{Air=0,Stone=1,Glowstone=2}
pub type Pos=[usize;3]; // x,y,z
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Grid{size:Pos,volume:usize}
impl Grid{
    pub fn new(size:Pos)->Result<Self,&'static str>{
        if size.iter().any(|&v|v==0||v>MAX_DIM){return Err("grid_dimensions")}
        let volume=size.into_iter().try_fold(1usize,|p,v|p.checked_mul(v)).ok_or("grid_size")?;
        Ok(Self{size,volume})
    }
    pub fn size(self)->Pos{self.size}
    pub fn len(self)->usize{self.volume}
    pub fn index(self,p:Pos)->Option<usize>{
        if p.iter().zip(self.size).any(|(&a,b)|a>=b){return None}
        Some(self.idx(p))
    }
    #[inline] fn idx(self,[x,y,z]:Pos)->usize{(y*self.size[2]+z)*self.size[0]+x}
    #[inline] fn pos(self,i:usize)->Pos{
        let q=i/self.size[0];[i%self.size[0],q/self.size[2],q%self.size[2]]
    }
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct WorkStats{
    pub cells_reset:usize,pub queue_peak:usize,pub pushes:usize,pub pops:usize,pub light_raises:usize,
}
#[inline]fn enqueue(q:&mut VecDeque<usize>,i:usize,s:&mut WorkStats){
    q.push_back(i);s.pushes+=1;s.queue_peak=s.queue_peak.max(q.len());
}
/// Independent full multi-source BFS (all emitters have identical level15).
/// Caller reuses both light and queue allocations. Signed-coordinate neighbor
/// checks intentionally differ from the incremental dirty-box traversal.
pub fn full(grid:Grid,blocks:&[Block],out:&mut Vec<u8>,queue:&mut VecDeque<usize>)->Result<WorkStats,&'static str>{
    if blocks.len()!=grid.len(){return Err("block_count")}
    let mut s=WorkStats{cells_reset:grid.len(),..WorkStats::default()};
    out.resize(grid.len(),0);out.fill(0);queue.clear();
    for (i,&b) in blocks.iter().enumerate(){if b==Block::Glowstone{out[i]=MAX_LEVEL;enqueue(queue,i,&mut s);}}
    const DIR:[[isize;3];6]=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
    while let Some(i)=queue.pop_front(){
        s.pops+=1;let value=out[i].saturating_sub(1);
        if value==0{continue}
        let p=grid.pos(i);
        for d in DIR{
            let v=std::array::from_fn::<_,3,_>(|k|p[k]as isize+d[k]);
            if v.iter().zip(grid.size).any(|(&x,max)|x<0||x>=max as isize){continue}
            let n=grid.idx(v.map(|x|x as usize));
            if blocks[n]==Block::Air&&out[n]<value{out[n]=value;s.light_raises+=1;enqueue(queue,n,&mut s);}
        }
    }
    Ok(s)
}
/// Faster full baseline: same exact BFS, explicit stride checks rather than
/// signed-coordinate neighbor arrays. Both full implementations are tested
/// against each other; benchmarks use this stronger full baseline.
pub fn full_fast(grid:Grid,blocks:&[Block],out:&mut Vec<u8>,queue:&mut VecDeque<usize>)->Result<WorkStats,&'static str>{
    if blocks.len()!=grid.len(){return Err("block_count")}
    let mut s=WorkStats{cells_reset:grid.len(),..WorkStats::default()};
    out.resize(grid.len(),0);out.fill(0);queue.clear();
    let [w,h,d]=grid.size;let sy=w*d;
    for (i,&b) in blocks.iter().enumerate(){if b==Block::Glowstone{out[i]=MAX_LEVEL;enqueue(queue,i,&mut s);}}
    while let Some(i)=queue.pop_front(){
        s.pops+=1;let v=out[i].saturating_sub(1);if v==0{continue}
        let [x,y,z]=grid.pos(i);
        let mut visit=|n:usize|if blocks[n]==Block::Air&&out[n]<v{out[n]=v;s.light_raises+=1;enqueue(queue,n,&mut s);};
        if x>0{visit(i-1)} if x+1<w{visit(i+1)}
        if y>0{visit(i-sy)} if y+1<h{visit(i+sy)}
        if z>0{visit(i-w)} if z+1<d{visit(i+w)}
    }
    Ok(s)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum UpdatePath{Noop,Full,Dirty}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Update{pub path:UpdatePath,pub stats:WorkStats}
#[derive(Clone,Copy)]
pub struct Edit{pub pos:Pos,pub block:Block}
#[derive(Clone,Copy,Debug)]
struct Bounds{lo:Pos,hi:Pos}
impl Bounds{
    fn include(&mut self,p:Pos){for k in 0..3{self.lo[k]=self.lo[k].min(p[k]);self.hi[k]=self.hi[k].max(p[k]);}}
    fn expand(self,g:Grid)->Self{
        Self{lo:self.lo.map(|x|x.saturating_sub(RADIUS)),
             hi:std::array::from_fn(|k|(self.hi[k]+RADIUS).min(g.size[k]-1))}
    }
    fn len(self)->usize{(0..3).map(|k|self.hi[k]-self.lo[k]+1).product()}
}
pub struct Lighting{
    grid:Grid,blocks:Vec<Block>,values:Vec<u8>,queue:VecDeque<usize>,queued:Vec<u64>,
}
impl Lighting{
    pub fn new(grid:Grid,blocks:Vec<Block>)->Result<Self,&'static str>{
        let mut values=Vec::new();let mut queue=VecDeque::new();
        full(grid,&blocks,&mut values,&mut queue)?;
        Ok(Self{grid,blocks,values,queue,queued:Vec::new()})
    }
    pub fn grid(&self)->Grid{self.grid}
    pub fn blocks(&self)->&[Block]{&self.blocks}
    pub fn values(&self)->&[u8]{&self.values}
    pub fn value(&self,p:Pos)->Option<u8>{self.grid.index(p).map(|i|self.values[i])}
    pub fn queue_capacity_bytes(&self)->usize{self.queue.capacity()*size_of::<usize>()}
    pub fn queued_bitset_bytes(&self)->usize{self.queued.capacity()*size_of::<u64>()}
    /// Atomic validation of all edits, then ordered application. Duplicate
    /// positions are permitted (last supplied block wins). A transient edit
    /// reverted in the same batch may conservatively rebuild an unnecessary box.
    /// A changed cell can only affect positive paths within 14 edges, so
    /// lights outside the expanded bounding box remain exact.
    fn apply_edits(&mut self,edits:&[Edit])->Result<Option<Bounds>,&'static str>{
        if edits.len()>self.grid.len(){return Err("too_many_edits")}
        if edits.iter().any(|e|self.grid.index(e.pos).is_none()){return Err("edit_bounds")}
        let mut b:Option<Bounds>=None;
        for e in edits{
            let i=self.grid.idx(e.pos);
            if self.blocks[i]==e.block{continue}
            self.blocks[i]=e.block;
            if let Some(ref mut x)=b{x.include(e.pos)}else{b=Some(Bounds{lo:e.pos,hi:e.pos});}
        }
        Ok(b.map(|v|v.expand(self.grid)))
    }
    pub fn edit(&mut self,edits:&[Edit])->Result<WorkStats,&'static str>{
        Ok(match self.apply_edits(edits)?{Some(b)=>self.rebuild(b),None=>WorkStats::default()})
    }
    /// Experimental conservative selector. Use the local path only when the
    /// invalidated box occupies at most 1/8 of the grid. Large boxes use the
    /// stronger full BFS directly. The threshold is a benchmark candidate,
    /// not an Android-validated constant or proof of speed on all workloads.
    pub fn edit_adaptive(&mut self,edits:&[Edit])->Result<Update,&'static str>{
        let Some(b)=self.apply_edits(edits)? else{return Ok(Update{path:UpdatePath::Noop,stats:WorkStats::default()})};
        if b.len()<=self.grid.len()/8 {Ok(Update{path:UpdatePath::Dirty,stats:self.rebuild(b)})}
        else {
            debug_assert!(self.queue.is_empty()&&self.queued.iter().all(|&v|v==0));
            let stats=full_fast(self.grid,&self.blocks,&mut self.values,&mut self.queue)?;
            Ok(Update{path:UpdatePath::Full,stats})
        }
    }
    #[inline]fn queue_once(&mut self,i:usize,s:&mut WorkStats){
        let bit=1u64<<(i%64);let word=&mut self.queued[i/64];
        if *word&bit==0{*word|=bit;enqueue(&mut self.queue,i,s);}
    }
    #[inline]fn raise(&mut self,i:usize,value:u8,s:&mut WorkStats){
        if self.blocks[i]==Block::Air&&self.values[i]<value{
            self.values[i]=value;s.light_raises+=1;self.queue_once(i,s);
        }
    }
    fn rebuild(&mut self,b:Bounds)->WorkStats{
        // Full-only selector users need no extra pending bitset. Allocate on
        // first local update, then reuse exactly-sized bounded storage.
        if self.queued.is_empty(){self.queued.resize((self.grid.len()+63)/64,0);}
        debug_assert!(self.queue.is_empty()&&self.queued.iter().all(|&v|v==0));
        let mut s=WorkStats{cells_reset:b.len(),..WorkStats::default()};
        let [w,h,d]=self.grid.size;let stride_y=w*d;
        let [x0,y0,z0]=b.lo;let [x1,y1,z1]=b.hi;
        // Clear all invalidated values, including decreases, before any
        // propagation. Re-seed every emitter inside the region.
        for y in y0..=y1{for z in z0..=z1{
            let start=self.grid.idx([x0,y,z]);
            let end=start+x1-x0+1;self.values[start..end].fill(0);
            for i in start..end{
                if self.blocks[i]==Block::Glowstone{self.values[i]=MAX_LEVEL;self.queue_once(i,&mut s);}
            }
        }}
        // Outside lights are exact and unmodified. Their one-step attenuated
        // values seed only air destination cells on the inside boundary.
        // Enumerate six faces only; duplicated edge/corner candidates are
        // harmless max operations and never duplicate pending queue entries.
        if x0>0{for y in y0..=y1{for z in z0..=z1{
            let i=self.grid.idx([x0,y,z]);let v=self.values[i-1].saturating_sub(1);self.raise(i,v,&mut s);
        }}}
        if x1+1<w{for y in y0..=y1{for z in z0..=z1{
            let i=self.grid.idx([x1,y,z]);let v=self.values[i+1].saturating_sub(1);self.raise(i,v,&mut s);
        }}}
        if y0>0{for z in z0..=z1{for x in x0..=x1{
            let i=self.grid.idx([x,y0,z]);let v=self.values[i-stride_y].saturating_sub(1);self.raise(i,v,&mut s);
        }}}
        if y1+1<h{for z in z0..=z1{for x in x0..=x1{
            let i=self.grid.idx([x,y1,z]);let v=self.values[i+stride_y].saturating_sub(1);self.raise(i,v,&mut s);
        }}}
        if z0>0{for y in y0..=y1{for x in x0..=x1{
            let i=self.grid.idx([x,y,z0]);let v=self.values[i-w].saturating_sub(1);self.raise(i,v,&mut s);
        }}}
        if z1+1<d{for y in y0..=y1{for x in x0..=x1{
            let i=self.grid.idx([x,y,z1]);let v=self.values[i+w].saturating_sub(1);self.raise(i,v,&mut s);
        }}}
        while let Some(i)=self.queue.pop_front(){
            self.queued[i/64]&=!(1u64<<(i%64));s.pops+=1;
            let v=self.values[i].saturating_sub(1);
            if v==0{continue}
            let [x,y,z]=self.grid.pos(i);
            if x>x0{self.raise(i-1,v,&mut s)}
            if x<x1{self.raise(i+1,v,&mut s)}
            if y>y0{self.raise(i-stride_y,v,&mut s)}
            if y<y1{self.raise(i+stride_y,v,&mut s)}
            if z>z0{self.raise(i-w,v,&mut s)}
            if z<z1{self.raise(i+w,v,&mut s)}
        }
        debug_assert!(self.queued.iter().all(|&v|v==0)&&s.queue_peak<=b.len());
        s
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn compare(l:&Lighting){
        let mut a=vec![];let mut q=VecDeque::new();
        full(l.grid(),l.blocks(),&mut a,&mut q).unwrap();assert_eq!(l.values(),a);
        full_fast(l.grid(),l.blocks(),&mut a,&mut q).unwrap();assert_eq!(l.values(),a);
    }
    #[test]fn analytical_and_boundary(){
        let g=Grid::new([33,31,35]).unwrap();let mut l=Lighting::new(g,vec![Block::Air;g.len()]).unwrap();
        for src in [[0,0,0],[15,14,16],[32,30,34]]{
            l.edit(&[Edit{pos:src,block:Block::Glowstone}]).unwrap();
            for i in 0..g.len(){let p=g.pos(i);let dist=(0..3).map(|k|p[k].abs_diff(src[k])).sum::<usize>();assert_eq!(l.values()[i],15usize.saturating_sub(dist)as u8);}
            compare(&l);l.edit(&[Edit{pos:src,block:Block::Air}]).unwrap();assert!(l.values().iter().all(|&v|v==0));
        }
    }
    #[test]fn wall_detours_and_boundary_reseeding(){
        let g=Grid::new([64,48,64]).unwrap();let mut b=vec![Block::Air;g.len()];
        let a=[25,20,25];let c=[44,20,25];b[g.idx(a)]=Block::Glowstone;b[g.idx(c)]=Block::Glowstone;
        let mut l=Lighting::new(g,b).unwrap();
        let wall:Vec<_>=(16..=24).flat_map(|y|(21..=29).map(move|z|Edit{pos:[26,y,z],block:Block::Stone})).collect();
        let s=l.edit(&wall).unwrap();assert!(s.cells_reset<g.len());compare(&l);
        l.edit(&[Edit{pos:a,block:Block::Air}]).unwrap();compare(&l);
        let clear:Vec<_>=wall.iter().map(|e|Edit{pos:e.pos,block:Block::Air}).collect();l.edit(&clear).unwrap();compare(&l);
        l.edit(&[Edit{pos:c,block:Block::Air}]).unwrap();compare(&l);assert!(l.values().iter().all(|&v|v==0));
    }
    #[test]fn mixed_random_batches_and_thin_grids(){
        let mut r=0x41d2_7e05u64;let mut step=||{r^=r<<13;r^=r>>7;r^=r<<17;r};
        for dim in [[1,1,1],[1,47,1],[32,3,31],[19,21,23],[40,41,42]]{
            let g=Grid::new(dim).unwrap();let mut base=vec![Block::Air;g.len()];
            for b in &mut base{let k=step()%20;*b=if k==0{Block::Glowstone}else if k<5{Block::Stone}else{Block::Air};}
            let mut l=Lighting::new(g,base).unwrap();compare(&l);
            for _ in 0..120{
                let n=(step()%7+1)as usize;let mut e=vec![];
                for _ in 0..n.min(g.len()){let i=step()as usize%g.len();let b=[Block::Air,Block::Stone,Block::Glowstone][step()as usize%3];e.push(Edit{pos:g.pos(i),block:b});}
                let s=if step()&1==0{l.edit(&e).unwrap()}else{l.edit_adaptive(&e).unwrap().stats};
                assert!(s.queue_peak<=s.cells_reset);compare(&l);
            }
        }
    }
    #[test]fn invalid_atomic_and_noops(){
        assert!(Grid::new([0,1,1]).is_err());assert!(Grid::new([usize::MAX,1,1]).is_err());
        let g=Grid::new([3,4,5]).unwrap();assert!(Lighting::new(g,vec![]).is_err());
        let mut l=Lighting::new(g,vec![Block::Air;g.len()]).unwrap();let prior=l.values().to_vec();
        assert!(l.edit(&[Edit{pos:[0,0,0],block:Block::Glowstone},Edit{pos:[3,0,0],block:Block::Stone}]).is_err());assert_eq!(l.blocks()[0],Block::Air);assert_eq!(l.values(),prior);
        assert_eq!(l.edit(&[Edit{pos:[0,0,0],block:Block::Air}]),Ok(WorkStats::default()));
        l.edit(&[Edit{pos:[0,0,0],block:Block::Glowstone},Edit{pos:[0,0,0],block:Block::Stone}]).unwrap();assert_eq!(l.blocks()[0],Block::Stone);compare(&l);
    }
    #[test]fn conservative_path_and_atomic_validation(){
        for (n,path) in [(48,UpdatePath::Full),(64,UpdatePath::Dirty),(96,UpdatePath::Dirty)]{
            let g=Grid::new([n,n,n]).unwrap();let mut l=Lighting::new(g,vec![Block::Air;g.len()]).unwrap();
            let p=[n/2;3];let e=Edit{pos:p,block:Block::Glowstone};
            assert_eq!(l.queued_bitset_bytes(),0);
            assert_eq!(l.edit_adaptive(&[e]).unwrap().path,path);compare(&l);
            assert_eq!(l.queued_bitset_bytes()==0,path==UpdatePath::Full);
            assert_eq!(l.edit_adaptive(&[e]).unwrap().path,UpdatePath::Noop);
            assert!(l.edit_adaptive(&[Edit{pos:p,block:Block::Air},Edit{pos:[n,0,0],block:Block::Stone}]).is_err());
            assert_eq!(l.blocks()[g.index(p).unwrap()],Block::Glowstone);
            l.edit_adaptive(&[Edit{pos:p,block:Block::Air}]).unwrap();compare(&l);
        }
    }
    #[test]fn fully_enclosed_glowstone(){
        let g=Grid::new([9,9,9]).unwrap();let mut b=vec![Block::Stone;g.len()];let i=g.idx([4,4,4]);b[i]=Block::Glowstone;
        let mut l=Lighting::new(g,b).unwrap();assert_eq!(l.values().iter().filter(|&&v|v>0).count(),1);
        l.edit(&[Edit{pos:[5,4,4],block:Block::Air}]).unwrap();assert_eq!(l.value([5,4,4]),Some(14));compare(&l);
    }
}
