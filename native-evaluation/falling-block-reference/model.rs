//! Original fitted model for one observed isolated falling-sand column.
//! Constants are inferred from actual trajectory observations, NOT imported
//! game code or a general physics implementation. No horizontal forces,
//! intermediate collisions, block interactions, fluids, or other entities.
use crate::queue::{TickQueue,Token,Schedule,Error as QueueError};
const KEY:u32=0;
const SPAWN_DELAY:u64=2; // observed first entity after support loss
const START_Y:f64=205.0;
const LANDING_Y:f64=201.0;
const ACCEL:f64=0.04; // fitted first displacement / recurrence
const DRAG:f64=0.98; // fitted first post-move motion / displacement
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Entity{pub position:[f64;3],pub motion:[f64;3]}
#[derive(Clone,Copy,Debug,PartialEq)]
enum State{Original,Falling{y:f64,vy:f64},Landed}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Observation{
    pub game_time:u64,pub support_present:bool,pub original_sand:bool,pub landing_sand:bool,pub entity:Option<Entity>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Queue(QueueError),NonemptyQueue,UnsupportedEdit,UnsupportedStep}
impl From<QueueError> for Error{fn from(v:QueueError)->Self{Self::Queue(v)}}
pub struct FallingSand<Q:TickQueue<u32>>{queue:Q,state:State,support:bool,pending:Option<Token<u32>>}
impl<Q:TickQueue<u32>> FallingSand<Q>{
    pub fn new(queue:Q)->Result<Self,Error>{
        if queue.len()!=0{return Err(Error::NonemptyQueue)}
        Ok(Self{queue,state:State::Original,support:true,pending:None})
    }
    pub fn observe(&self)->Observation{
        Observation{game_time:self.queue.now(),support_present:self.support,original_sand:self.state==State::Original,
            landing_sand:self.state==State::Landed,
            entity:match self.state{State::Falling{y,vy}=>Some(Entity{position:[8.5,y,8.5],motion:[0.0,vy,0.0]}),_=>None}}
    }
    /// One permitted frozen edit: remove temporary support while sand is
    /// still the original block. No repeated removal or midair edits.
    pub fn remove_support(&mut self)->Result<Observation,Error>{
        if !self.support||self.state!=State::Original{return Err(Error::UnsupportedEdit)}
        let result=self.queue.schedule_after(KEY,SPAWN_DELAY,0)?;
        self.pending=Some(match result{Schedule::Inserted(t)=>t,Schedule::Duplicate(_)=>unreachable!("single pending spawn")});
        self.support=false;Ok(self.observe())
    }
    /// Exactly one tick. At the first observed entity tick the model creates
    /// the falling state and takes its first fitted step. This does not
    /// establish the actual server's internal order within that tick.
    pub fn step(&mut self)->Result<Observation,Error>{
        if self.support{return Err(Error::UnsupportedStep)}
        self.queue.advance()?;
        while let Some(e)=self.queue.pop_due(){
            assert_eq!(e.key,KEY);assert_eq!(Some(e.token()),self.pending);assert_eq!(self.state,State::Original);
            self.pending=None;self.state=State::Falling{y:START_Y,vy:0.0};
        }
        if let State::Falling{y,vy}=self.state{
            // Deliberately distinct non-fused f64 operations. Compare exact
            // binary64 samples against the observed decimal roundtrips.
            let v=vy-ACCEL;
            let next=y+v;
            if next<=LANDING_Y{self.state=State::Landed;}
            else{self.state=State::Falling{y:next,vy:v*DRAG};}
        }
        Ok(self.observe())
    }
}
#[cfg(test)]mod tests{
    use super::*;use crate::queue::{Sorted,Wheel};
    fn trace<Q:TickQueue<u32>>(q:Q)->Vec<Observation>{
        let mut s=FallingSand::new(q).unwrap();let mut out=vec![s.observe(),s.remove_support().unwrap()];
        for _ in 1..=18{out.push(s.step().unwrap());}out
    }
    #[test]fn exact_measured_endpoints_and_phases(){
        let a=trace(Sorted::new(88,1).unwrap());let b=trace(Wheel::new(88,1).unwrap());assert_eq!(a,b);
        assert!(a[0].support_present&&a[0].original_sand);
        for o in &a[1..3]{assert!(o.original_sand&&!o.support_present&&o.entity.is_none());}
        let first=a[3].entity.unwrap();assert_eq!(first.position[1].to_bits(),204.96f64.to_bits());assert_eq!(first.motion[1].to_bits(),(-0.0392f64).to_bits());
        let second=a[4].entity.unwrap();assert_eq!(second.position[1].to_bits(),204.88080000000002f64.to_bits());assert_eq!(second.motion[1].to_bits(),(-0.07761599999999999f64).to_bits());
        let last=a[16].entity.unwrap();assert_eq!(last.position[1].to_bits(),201.14308973545965f64.to_bits());assert_eq!(last.motion[1].to_bits(),(-0.48286179470919194f64).to_bits());
        for o in &a[17..]{assert!(o.landing_sand&&!o.original_sand&&o.entity.is_none());}
        assert_eq!(a.last().unwrap().game_time,106);
    }
    #[test]fn atomic_and_unobserved_actions(){
        let mut s=FallingSand::new(Sorted::new(u64::MAX-1,1).unwrap()).unwrap();let before=s.observe();
        assert_eq!(s.step(),Err(Error::UnsupportedStep));assert_eq!(s.remove_support(),Err(Error::Queue(QueueError::TickOverflow)));assert_eq!(s.observe(),before);
        let mut s=FallingSand::new(Wheel::new(3,1).unwrap()).unwrap();s.remove_support().unwrap();let before=s.observe();assert_eq!(s.remove_support(),Err(Error::UnsupportedEdit));assert_eq!(s.observe(),before);
    }
}
