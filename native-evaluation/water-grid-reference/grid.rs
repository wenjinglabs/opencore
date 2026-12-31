//! Original bounded flat enclosed grid, one source, four-neighbor distance
//! level 0..7. Reference full-clear BFS vs retained touched-set clear BFS.
//! Synthetic mathematical model; no falling, regeneration, slopes or ticks.
pub const WALL:u8=255;
pub const DRY:u8=254;
pub const MAX_LEVEL:u8=7;
pub const MAX_TOUCHED:usize=1+2*MAX_LEVEL as usize*(MAX_LEVEL as usize+1); // L1 radius 7
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{Dimensions,CellBounds,SourceOnWall}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct Work{
    pub clear_checked:usize,pub clear_wet:usize,pub reached:usize,pub queue_peak:usize,
}
pub struct Grid<const SPARSE:bool>{
    width:u16,height:u16,source:Option<u16>,cells:Vec<u8>,touched:[u16;MAX_TOUCHED],len:usize,
}
impl<const SPARSE:bool> Grid<SPARSE>{
    /// Dimensions 1..=256 and bool wall mask in x-fastest row-major order.
    /// At most 65536 cells, every index fits u16. One byte per cell.
    pub fn new(width:u16,height:u16,walls:&[bool])->Result<Self,Error>{
        if !(1..=256).contains(&width)||!(1..=256).contains(&height)||
            walls.len()!=usize::from(width)*usize::from(height){return Err(Error::Dimensions)}
        Ok(Self{width,height,source:None,cells:walls.iter().map(|&w|if w{WALL}else{DRY}).collect(),touched:[0;MAX_TOUCHED],len:0})
    }
    pub fn cells(&self)->&[u8]{&self.cells}
    pub fn source(&self)->Option<(u16,u16)>{self.source.map(|i|(i%self.width,i/self.width))}
    pub fn dimensions(&self)->(u16,u16){(self.width,self.height)}
    fn index(&self,x:u16,z:u16)->Result<u16,Error>{
        if x>=self.width||z>=self.height{return Err(Error::CellBounds)}
        // Validated dims <=256; last index<=65535.
        Ok(z*self.width+x)
    }
    pub fn cell(&self,x:u16,z:u16)->Result<u8,Error>{Ok(self.cells[usize::from(self.index(x,z)?)])}
    fn clear(&mut self)->Work{
        let mut w=Work::default();
        if SPARSE{
            w.clear_checked=self.len;
            for &i in &self.touched[..self.len]{
                let c=&mut self.cells[usize::from(i)];debug_assert!(*c<=MAX_LEVEL);*c=DRY;w.clear_wet+=1;
            }
        }else{
            w.clear_checked=self.cells.len();
            for c in &mut self.cells{if *c<=MAX_LEVEL{*c=DRY;w.clear_wet+=1;}}
        }
        self.len=0;w
    }
    fn fill(&mut self,w:&mut Work){
        let Some(src)=self.source else{return};
        self.cells[usize::from(src)]=0;self.touched[0]=src;self.len=1;w.queue_peak=1;
        let mut head=0;
        while head<self.len{
            let i=usize::from(self.touched[head]);head+=1;
            let level=self.cells[i];if level==MAX_LEVEL{continue}
            let width=usize::from(self.width);let x=i%width;let z=i/width;
            let ns=[if x>0{Some(i-1)}else{None},if x+1<width{Some(i+1)}else{None},
                    if z>0{Some(i-width)}else{None},if z+1<usize::from(self.height){Some(i+width)}else{None}];
            for n in ns.into_iter().flatten(){
                if self.cells[n]==DRY{
                    // Unique discovery; any reached vertex lies within L1
                    // radius7 of source even with obstacles. 113 slots
                    // suffice by combinatorial bound, not measured capacity.
                    self.cells[n]=level+1;self.touched[self.len]=n as u16;self.len+=1;
                }
            }
            w.queue_peak=w.queue_peak.max(self.len-head);
        }
        w.reached=self.len;
    }
    /// Explicit settled source replacement/removal. Source moves are a
    /// synthetic request, not actual world update ordering.
    pub fn set_source(&mut self,p:Option<(u16,u16)>)->Result<Work,Error>{
        let next=if let Some((x,z))=p{
            let i=self.index(x,z)?;if self.cells[usize::from(i)]==WALL{return Err(Error::SourceOnWall)}Some(i)
        }else{None};
        if self.source==next{return Ok(Work::default())}
        let mut w=self.clear();self.source=next;self.fill(&mut w);Ok(w)
    }
    /// Edit one cell wall/open, retain current single source, settle again.
    /// Cannot close source cell, and invalid edits leave all state unchanged.
    pub fn set_wall(&mut self,x:u16,z:u16,wall:bool)->Result<Work,Error>{
        let i=self.index(x,z)?;
        if wall&&self.source==Some(i){return Err(Error::SourceOnWall)}
        if (self.cells[usize::from(i)]==WALL)==wall{return Ok(Work::default())}
        let mut w=self.clear();
        self.cells[usize::from(i)]=if wall{WALL}else{DRY};
        self.fill(&mut w);Ok(w)
    }
    /// Logical backing capacity + inline struct/array, not allocator or RSS.
    pub fn capacity_bytes(&self)->usize{std::mem::size_of::<Self>()+self.cells.capacity()}
}
#[cfg(test)]mod tests{
    use super::*;
    /// Independent full grid relaxation: repeated level waves, all cells,
    /// no index queue or touched state.
    fn oracle(width:usize,height:usize,walls:&[bool],src:Option<(u16,u16)>)->Vec<u8>{
        let mut a=walls.iter().map(|&w|if w{WALL}else{DRY}).collect::<Vec<_>>();
        if let Some((x,z))=src{
            a[usize::from(z)*width+usize::from(x)]=0;
            for level in 0..MAX_LEVEL{
                let old=a.clone();
                for i in 0..a.len(){
                    if old[i]!=DRY{continue}
                    let x=i%width;let z=i/width;
                    if (x>0&&old[i-1]==level)||(x+1<width&&old[i+1]==level)||
                        (z>0&&old[i-width]==level)||(z+1<height&&old[i+width]==level){a[i]=level+1}
                }
            }
        }
        a
    }
    #[test]fn maximal_radius_and_corner_index(){
        let walls=vec![false;256*256];let mut a=Grid::<false>::new(256,256,&walls).unwrap();let mut b=Grid::<true>::new(256,256,&walls).unwrap();
        let x=a.set_source(Some((128,128))).unwrap();let y=b.set_source(Some((128,128))).unwrap();
        assert_eq!(x.reached,113);assert_eq!(y.reached,MAX_TOUCHED);assert!(y.queue_peak<=113);
        assert_eq!(a.cells(),oracle(256,256,&walls,Some((128,128))));assert_eq!(a.cells(),b.cells());
        let y=b.set_source(Some((255,255))).unwrap();a.set_source(Some((255,255))).unwrap();
        assert_eq!(y.clear_checked,113);assert_eq!(y.reached,36);assert_eq!(b.cell(255,255),Ok(0));assert_eq!(a.cells(),b.cells());
        let y=b.set_source(None).unwrap();assert_eq!(y.clear_checked,36);assert_eq!(b.cells(),vec![DRY;65536]);
    }
    #[test]fn random_edit_oracle(){
        let mut rng=0x784135b9a2ed0du64;
        for n in 0..100{
            let w=1+n%31;let h=1+(n*13)%39;let mut walls=vec![false;w*h];
            for p in &mut walls{rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;*p=rng%3==0;}
            let mut a=Grid::<false>::new(w as u16,h as u16,&walls).unwrap();let mut b=Grid::<true>::new(w as u16,h as u16,&walls).unwrap();
            let mut src=None;
            for t in 0..100{
                rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;
                let x=(rng as usize%w)as u16;let z=((rng>>8)as usize%h)as u16;let i=usize::from(z)*w+usize::from(x);
                let before=a.cells().to_vec();
                let (u,v)=match t%4{
                    0=>{let p=Some((x,z));if !walls[i]{src=p;}(a.set_source(p),b.set_source(p))},
                    1=>{src=None;(a.set_source(None),b.set_source(None))},
                    _=>{let on=rng&2==0;if !(on&&src==Some((x,z))){walls[i]=on;}(a.set_wall(x,z,on),b.set_wall(x,z,on))}
                };
                match (u,v){
                    (Ok(x),Ok(y))=>{assert_eq!(x.reached,y.reached);assert_eq!(x.clear_wet,y.clear_wet);assert_eq!(x.queue_peak,y.queue_peak);assert!(y.clear_checked<=MAX_TOUCHED);},
                    (Err(e),Err(f))=>{assert_eq!(e,f);assert_eq!(a.cells(),before);},
                    _=>panic!("parity"),
                }
                assert_eq!(a.source(),src);assert_eq!(a.source(),b.source());assert_eq!(a.cells(),b.cells());assert_eq!(a.cells(),oracle(w,h,&walls,src));
            }
        }
    }
    #[test]fn strict_invalid_and_idempotent(){
        assert!(matches!(Grid::<true>::new(0,1,&[]),Err(Error::Dimensions)));
        assert!(matches!(Grid::<true>::new(257,1,&[]),Err(Error::Dimensions)));
        assert!(matches!(Grid::<true>::new(1,1,&[]),Err(Error::Dimensions)));
        let mut x=Grid::<true>::new(2,2,&[false,true,false,false]).unwrap();x.set_source(Some((0,0))).unwrap();
        let before=x.cells().to_vec();
        assert_eq!(x.set_source(Some((1,0))),Err(Error::SourceOnWall));assert_eq!(x.set_wall(0,0,true),Err(Error::SourceOnWall));
        assert_eq!(x.set_source(Some((2,0))),Err(Error::CellBounds));assert_eq!(x.set_wall(0,2,true),Err(Error::CellBounds));
        assert_eq!(x.set_source(Some((0,0))),Ok(Work::default()));assert_eq!(x.set_wall(1,0,true),Ok(Work::default()));assert_eq!(x.cells(),before);
    }
}
