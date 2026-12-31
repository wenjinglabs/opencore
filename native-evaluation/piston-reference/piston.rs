//! Original one-shot ordinary east-facing piston state machine fitted only
//! to observed controlled stone push and retract. No general push algorithm,
//! entities, collisions, sticky piston, reactivation, or pending persistence.
pub const POSITIONS:[[i32;3];3]=[[8,201,8],[9,201,8],[10,201,8]];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum State{Air,Stone,Retracted,Extended,Moving,HeadFull}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Progress{Start,Half}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Moving{pub extending:bool,pub source:bool,pub progress:Progress,pub moved:State}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Cell{pub state:State,pub moving:Option<Moving>}
impl Cell{
    fn block(state:State)->Self{Self{state,moving:None}}
    fn moved(moved:State,extending:bool,source:bool,progress:Progress)->Self{
        Self{state:State::Moving,moving:Some(Moving{extending,source,progress,moved})}
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Stage{Initial,ExtendPending,Extending(Progress),Extended,RetractPending,Retracting(Progress),Done}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{UnsupportedPowerTransition,InvalidBatch,TickOverflow}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Observation{pub time:u64,pub powered:bool,pub cells:[Cell;3]}
pub struct Piston{now:u64,powered:bool,stage:Stage}
impl Piston{
    pub fn new(now:u64)->Self{Self{now,powered:false,stage:Stage::Initial}}
    pub fn observe(&self)->Observation{
        use State::*;
        let fixed=Cell::block;
        let cells=match self.stage{
            Stage::Initial|Stage::ExtendPending=>[fixed(Retracted),fixed(Stone),fixed(Air)],
            Stage::Extending(p)=>[fixed(Extended),Cell::moved(HeadFull,true,true,p),Cell::moved(Stone,true,false,p)],
            Stage::Extended|Stage::RetractPending=>[fixed(Extended),fixed(HeadFull),fixed(Stone)],
            Stage::Retracting(p)=>[Cell::moved(Retracted,false,true,p),fixed(Air),fixed(Stone)],
            Stage::Done=>[fixed(Retracted),fixed(Air),fixed(Stone)],
        };
        debug_assert_eq!(cells.iter().filter(|c|c.state==Stone||c.moving.is_some_and(|m|m.moved==Stone)).count(),1);
        Observation{time:self.now,powered:self.powered,cells}
    }
    /// Only the tested first extension and one retract after settled
    /// extension are allowed. No interrupted/repeated cycle. Frozen source
    /// toggle itself leaves the three block states unchanged.
    pub fn power(&mut self,on:bool)->Result<Observation,Error>{
        let stage=match(self.stage,on){
            (Stage::Initial,true)=>Stage::ExtendPending,
            (Stage::Extended,false)=>Stage::RetractPending,
            _=>return Err(Error::UnsupportedPowerTransition),
        };
        self.powered=on;self.stage=stage;Ok(self.observe())
    }
    /// Each tick changes stage as observed at offsets 1/2/3, preserving
    /// one stone (static or moving payload). Batch is a checked loop, not
    /// a tick skip. Unsupported/overflowing requests leave state untouched.
    pub fn step(&mut self,n:u16)->Result<Observation,Error>{
        if !(1..=4096).contains(&n){return Err(Error::InvalidBatch)}
        self.now.checked_add(u64::from(n)).ok_or(Error::TickOverflow)?;
        for _ in 0..n{
            self.stage=match self.stage{
                Stage::ExtendPending=>Stage::Extending(Progress::Start),
                Stage::Extending(Progress::Start)=>Stage::Extending(Progress::Half),
                Stage::Extending(Progress::Half)=>Stage::Extended,
                Stage::RetractPending=>Stage::Retracting(Progress::Start),
                Stage::Retracting(Progress::Start)=>Stage::Retracting(Progress::Half),
                Stage::Retracting(Progress::Half)=>Stage::Done,
                idle=>idle,
            };
            self.now+=1;
        }
        Ok(self.observe())
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn exact_typed_transition_trace(){
        use State::*;use Progress::*;
        let mut n=Piston::new(89);let a=n.observe();let x=n.power(true).unwrap();assert_eq!(x.cells,a.cells);assert_eq!(x.time,a.time);
        let one=n.step(1).unwrap();assert_eq!(one.cells,[Cell::block(Extended),Cell::moved(HeadFull,true,true,Start),Cell::moved(Stone,true,false,Start)]);
        let two=n.step(1).unwrap();assert_eq!(two.cells,[Cell::block(Extended),Cell::moved(HeadFull,true,true,Half),Cell::moved(Stone,true,false,Half)]);
        let ext=n.step(3).unwrap();assert_eq!(ext.cells.map(|c|c.state),[Extended,HeadFull,Stone]);assert_eq!(ext.time,94);
        let off=n.power(false).unwrap();assert_eq!(off.cells,ext.cells);assert_eq!(off.time,ext.time);
        assert_eq!(n.step(1).unwrap().cells,[Cell::moved(Retracted,false,true,Start),Cell::block(Air),Cell::block(Stone)]);
        assert_eq!(n.step(1).unwrap().cells,[Cell::moved(Retracted,false,true,Half),Cell::block(Air),Cell::block(Stone)]);
        let done=n.step(3).unwrap();assert_eq!(done.cells,[Cell::block(Retracted),Cell::block(Air),Cell::block(Stone)]);
        let final_=n.step(23).unwrap();assert_eq!(final_.time,122);assert_eq!(final_.cells,done.cells);
    }
    #[test]fn waiting_synthetic_and_batch_parity(){
        for wait in 0..1024u16{
            let(mut a,mut b)=(Piston::new(7),Piston::new(7));
            a.power(true).unwrap();b.power(true).unwrap();
            let x=a.step(3+wait).unwrap();for _ in 0..3+wait{b.step(1).unwrap();}assert_eq!(x,b.observe());
            a.power(false).unwrap();b.power(false).unwrap();let x=a.step(3+wait).unwrap();for _ in 0..3+wait{b.step(1).unwrap();}assert_eq!(x,b.observe());
        }
    }
    #[test]fn every_rejection_is_atomic(){
        let mut a=Piston::new(u64::MAX-6);let pre=a.observe();
        assert_eq!(a.power(false),Err(Error::UnsupportedPowerTransition));assert_eq!(a.step(0),Err(Error::InvalidBatch));assert_eq!(a.step(4097),Err(Error::InvalidBatch));assert_eq!(a.observe(),pre);
        a.power(true).unwrap();
        for _ in 0..3{let pre=a.observe();assert_eq!(a.power(true),Err(Error::UnsupportedPowerTransition));assert_eq!(a.power(false),Err(Error::UnsupportedPowerTransition));assert_eq!(a.observe(),pre);a.step(1).unwrap();}
        a.power(false).unwrap();
        for _ in 0..3{let pre=a.observe();assert_eq!(a.power(true),Err(Error::UnsupportedPowerTransition));assert_eq!(a.power(false),Err(Error::UnsupportedPowerTransition));assert_eq!(a.observe(),pre);a.step(1).unwrap();}
        let pre=a.observe();assert_eq!(a.step(1),Err(Error::TickOverflow));assert_eq!(a.power(true),Err(Error::UnsupportedPowerTransition));assert_eq!(a.observe(),pre);
    }
}
