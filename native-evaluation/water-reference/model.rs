//! Original settled-value subset for a single horizontal stone channel.
//! No falling water, branches, holes, source regeneration, multiple sources,
//! flow direction, waterlogging, fluids interacting, or tick timing.
pub const MAX_HORIZONTAL_LEVEL:u8=7;
pub const MAX_CHANNEL_CELLS:usize=64;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct WaterLevel(u8);
impl WaterLevel{
    pub fn new(value:u8)->Option<Self>{(value<=MAX_HORIZONTAL_LEVEL).then_some(Self(value))}
    pub fn value(self)->u8{self.0}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Cell{Air,Water(WaterLevel)}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct HorizontalChannel{source:bool,cells:Vec<Cell>}
impl HorizontalChannel{
    /// Only a fully supported, enclosed flat +X channel with source slot at
    /// its first cell. Geometry is verified by the private reference adapter.
    /// A length alone cannot represent holes, crossings or other fluid inputs.
    pub fn new(length:usize)->Result<Self,&'static str>{
        if length==0||length>MAX_CHANNEL_CELLS{return Err("unsupported_channel_length")}
        Ok(Self{source:false,cells:vec![Cell::Air;length]})
    }
    /// Compute the stable target values, not the elapsed time or scheduled
    /// order of fluid updates. No source regeneration after removal.
    pub fn settle(&mut self,source_present:bool){
        self.source=source_present;
        self.cells.fill(Cell::Air);
        if source_present{
            for (i,cell) in self.cells.iter_mut().take(usize::from(MAX_HORIZONTAL_LEVEL)+1).enumerate(){
                *cell=Cell::Water(WaterLevel(i as u8));
            }
        }
    }
    pub fn source_present(&self)->bool{self.source}
    pub fn cells(&self)->&[Cell]{&self.cells}
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::collections::VecDeque;
    // Independent minimum-distance reachability on the supported path; no
    // statement about actual update chronology or a general fluid graph.
    fn oracle(n:usize,on:bool)->Vec<Cell>{
        let mut dist=vec![None::<u8>;n];let mut q=VecDeque::new();
        if on{dist[0]=Some(0);q.push_back(0);}
        while let Some(i)=q.pop_front(){
            let v=dist[i].unwrap();if v==MAX_HORIZONTAL_LEVEL{continue;}
            for j in [i.checked_sub(1),i.checked_add(1).filter(|&j|j<n)].into_iter().flatten(){
                if dist[j].is_none(){dist[j]=Some(v+1);q.push_back(j);}
            }
        }
        dist.into_iter().map(|v|v.map(|x|Cell::Water(WaterLevel(x))).unwrap_or(Cell::Air)).collect()
    }
    #[test]fn all_lengths_and_drains(){
        for n in 1..=MAX_CHANNEL_CELLS{
            let mut ch=HorizontalChannel::new(n).unwrap();
            for on in [false,true,true,false,false,true,false]{
                ch.settle(on);assert_eq!(ch.source_present(),on);assert_eq!(ch.cells(),oracle(n,on));
            }
        }
    }
    #[test]fn exact_falloff_and_cutoff(){
        let mut ch=HorizontalChannel::new(12).unwrap();ch.settle(true);
        for i in 0..8{assert_eq!(ch.cells()[i],Cell::Water(WaterLevel(i as u8)));}
        assert_eq!(&ch.cells()[8..],&[Cell::Air;4]);
        ch.settle(false);assert_eq!(ch.cells(),&[Cell::Air;12]);
    }
    #[test]fn bounds_and_no_falling_level(){
        for n in [0,65,usize::MAX]{assert!(HorizontalChannel::new(n).is_err());}
        for level in 0..=255u8{assert_eq!(WaterLevel::new(level).is_some(),level<=7);}
    }
}
