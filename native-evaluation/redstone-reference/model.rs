//! Original settled-value model for one isolated, supported, flat +X line.
//! Not a redstone tick scheduler, general wire graph, or game engine.
pub const MIN_WIRES:usize=2;
pub const MAX_WIRES:usize=64;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Connection{None,Side}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct WireState{
    pub east:Connection,pub north:Connection,pub south:Connection,pub west:Connection,
    power:u8,
}
impl WireState{
    fn straight(power:u8)->Self{
        Self{east:Connection::Side,north:Connection::None,south:Connection::None,west:Connection::Side,power}
    }
    pub fn power(self)->u8{self.power}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Source{Air,RedstoneBlock}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct StraightLine{source:Source,wires:Vec<WireState>,lamp_lit:bool}
impl StraightLine{
    /// A count alone cannot express branches, curves, slopes, crossed wire,
    /// competing sources, signal consumers or an isolated single dust dot.
    /// Only call for the exact validated geometry in the reference adapter.
    pub fn new(wire_count:usize)->Result<Self,&'static str>{
        if !(MIN_WIRES..=MAX_WIRES).contains(&wire_count){return Err("unsupported_wire_count")}
        Ok(Self{source:Source::Air,wires:vec![WireState::straight(0);wire_count],lamp_lit:false})
    }
    /// Calculate the stable target values, with no representation of time
    /// inside a transition. The final lamp may turn off after a real delay;
    /// this model deliberately makes no prediction about that delay.
    pub fn settle(&mut self,source:Source){
        self.source=source;
        let mut power=if source==Source::RedstoneBlock{15u8}else{0};
        for w in &mut self.wires{
            *w=WireState::straight(power);
            power=power.saturating_sub(1);
        }
        self.lamp_lit=self.wires.last().is_some_and(|w|w.power>0);
    }
    pub fn source(&self)->Source{self.source}
    pub fn wires(&self)->&[WireState]{&self.wires}
    pub fn lamp_lit(&self)->bool{self.lamp_lit}
}
#[cfg(test)]mod tests{
    use super::*;
    use std::collections::VecDeque;
    /// Independent max-power propagation oracle over a simple path.
    fn oracle(n:usize,on:bool)->Vec<u8>{
        let mut p=vec![0u8;n];let mut q=VecDeque::new();
        if on{p[0]=15;q.push_back(0);}
        while let Some(i)=q.pop_front(){
            let next=p[i].saturating_sub(1);
            let neighbors=[i.checked_sub(1),i.checked_add(1).filter(|&v|v<n)];
            for j in neighbors.into_iter().flatten(){if next>p[j]{p[j]=next;q.push_back(j);}}
        }
        p
    }
    #[test]fn all_supported_lengths_and_toggles(){
        for n in MIN_WIRES..=MAX_WIRES{
            let mut line=StraightLine::new(n).unwrap();
            for on in [false,true,true,false,false,true,false,true]{
                let s=if on{Source::RedstoneBlock}else{Source::Air};line.settle(s);
                let expected=oracle(n,on);
                assert_eq!(line.source(),s);
                assert_eq!(line.wires().iter().map(|w|w.power()).collect::<Vec<_>>(),expected);
                assert_eq!(line.lamp_lit(),on&&n<=15);
                for w in line.wires(){assert_eq!((w.east,w.north,w.south,w.west),(Connection::Side,Connection::None,Connection::None,Connection::Side));}
            }
        }
    }
    #[test]fn exact_zero_strength_cutoff(){
        let mut l=StraightLine::new(17).unwrap();l.settle(Source::RedstoneBlock);
        assert_eq!(l.wires()[0].power(),15);assert_eq!(l.wires()[14].power(),1);assert_eq!(l.wires()[15].power(),0);assert_eq!(l.wires()[16].power(),0);assert!(!l.lamp_lit());
    }
    #[test]fn rejects_invalid_topology_count(){
        for n in [0,1,65,usize::MAX]{assert!(StraightLine::new(n).is_err());}
    }
}
