//! Original isolated one-shot powered hopper model, fitted to observed
//! frozen pause/resume. Only direct power toggle and fixed initial stone
//! stack; independent of the prior graph and persistence experiments.
use crate::inventory::{Error as IE,ItemId,Stack,Scanned};
const COOLDOWN:u8=8;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Inventory(IE),DuplicateInsertion,BeforeInsertion,RedundantPower,TickOverflow}
impl From<IE> for Error{fn from(e:IE)->Self{Self::Inventory(e)}}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Observation{
    pub time:u64,pub powered:bool,pub cooldown:u8,
    pub hopper:[Option<Stack>;5],pub chest:[Option<Stack>;27],
}
/// Full tick baseline or exact active candidate; active flag is used only
/// by ACTIVE=true. Both execute each authoritative time step.
pub struct Powered<const ACTIVE:bool>{
    now:u64,inserted:bool,powered:bool,cooldown:u8,active:bool,
    hopper:Scanned<5>,chest:Scanned<27>,
}
impl<const ACTIVE:bool> Powered<ACTIVE>{
    pub fn new(now:u64)->Self{
        Self{now,inserted:false,powered:false,cooldown:0,active:false,hopper:Scanned::new().unwrap(),chest:Scanned::new().unwrap()}
    }
    pub fn observe(&self)->Observation{
        Observation{time:self.now,powered:self.powered,cooldown:self.cooldown,hopper:*self.hopper.slots(),chest:*self.chest.slots()}
    }
    pub fn now(&self)->u64{self.now}
    pub fn active(&self)->bool{self.active}
    fn refresh(&mut self){
        if ACTIVE {self.active=self.cooldown!=0 || (!self.powered && self.hopper.first_occupied().is_some());}
    }
    /// Exactly one external insertion into initialized empty fixture.
    pub fn insert_four(&mut self)->Result<(),Error>{
        if self.inserted{return Err(Error::DuplicateInsertion)}
        self.hopper.insert_exact(ItemId::Stone,4)?;self.inserted=true;self.refresh();Ok(())
    }
    /// A frozen direct source transition changes only powered/enabled
    /// state, not the inventories, cooldown or clock. Arbitrary sequences
    /// supported only as synthetic model semantics; actual tested schedule
    /// consists of one observed lock, hold and unlock.
    pub fn set_powered(&mut self,powered:bool)->Result<(),Error>{
        if !self.inserted{return Err(Error::BeforeInsertion)}
        if self.powered==powered{return Err(Error::RedundantPower)}
        self.powered=powered;self.refresh();Ok(())
    }
    /// Even powered, positive cooldown decrements. Disabled cooldown-zero
    /// state cannot transfer and is a proven no-op until power changes.
    /// Return whether body visited for active scheduling tests, not FPS.
    pub fn tick(&mut self)->Result<bool,Error>{
        if !self.inserted{return Err(Error::BeforeInsertion)}
        let now=self.now.checked_add(1).ok_or(Error::TickOverflow)?;
        if ACTIVE && !self.active {self.now=now;return Ok(false)}
        let mut cd=self.cooldown.saturating_sub(1);
        if !self.powered && cd==0 {
            if let Some(i)=self.hopper.first_occupied(){
                self.hopper.transfer_exact(&mut self.chest,i,ItemId::Stone,1)?;
                cd=COOLDOWN;
            }
        }
        self.now=now;self.cooldown=cd;self.refresh();
        debug_assert_eq!(self.hopper.total(ItemId::Stone)+self.chest.total(ItemId::Stone),4);
        Ok(true)
    }
}
#[cfg(test)]mod tests{
    use super::*;
    fn count(s:&[Option<Stack>])->u32{s.iter().flatten().map(|s|u32::from(s.count())).sum()}
    fn state<const A:bool>(p:&Powered<A>)->(u32,u32,u8,bool){let a=p.observe();(count(&a.hopper),count(&a.chest),a.cooldown,a.powered)}
    #[test]fn exact_observed_trace_and_skip(){
        let mut p=Powered::<true>::new(91);p.insert_four().unwrap();p.tick().unwrap();
        assert_eq!(state(&p),(3,1,8,false));p.set_powered(true).unwrap();assert_eq!(state(&p),(3,1,8,true));
        for i in 1..=10{assert_eq!(p.tick().unwrap(),i<=8);assert_eq!(state(&p),(3,1,8u8.saturating_sub(i),true));}
        assert!(!p.active());p.set_powered(false).unwrap();assert!(p.active());assert_eq!(state(&p),(3,1,0,false));
        for i in 1..=40{
            p.tick().unwrap();let n=[1,9,17].iter().filter(|&&n|n<=i).count() as u32;
            let last=[1,9,17].iter().copied().filter(|&n|n<=i).max().unwrap();
            assert_eq!(state(&p),(3-n,1+n,8u8.saturating_sub(i-last),false));
        }
        assert!(!p.active());assert_eq!(p.now(),142);
    }
    #[test]fn synthetic_power_sequences_independent_oracle(){
        let mut rng=0x7d24903f9c54u64;
        for trial in 0..1000{
            let mut a=Powered::<false>::new(trial);let mut b=Powered::<true>::new(trial);
            a.insert_four().unwrap();b.insert_four().unwrap();
            let(mut h,mut c,mut cd,mut lock)=(4u32,0u32,0u8,false);
            for _ in 0..300{
                rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;
                if rng%5==0{lock=!lock;a.set_powered(lock).unwrap();b.set_powered(lock).unwrap();}
                let act=cd>0||(!lock&&h>0);
                cd=cd.saturating_sub(1);if !lock&&cd==0&&h!=0{h-=1;c+=1;cd=8;}
                assert!(a.tick().unwrap());assert_eq!(b.tick().unwrap(),act);
                assert_eq!(state(&a),(h,c,cd,lock));assert_eq!(a.observe(),b.observe());assert_eq!(b.active(),cd>0||(!lock&&h>0));
            }
        }
    }
    #[test]fn errors_atomic(){
        let mut p=Powered::<true>::new(u64::MAX-1);let a=p.observe();
        assert_eq!(p.tick(),Err(Error::BeforeInsertion));assert_eq!(p.set_powered(true),Err(Error::BeforeInsertion));assert_eq!(p.observe(),a);
        p.insert_four().unwrap();let a=p.observe();
        assert_eq!(p.insert_four(),Err(Error::DuplicateInsertion));assert_eq!(p.set_powered(false),Err(Error::RedundantPower));assert_eq!(p.observe(),a);
        p.tick().unwrap();let a=p.observe();assert_eq!(p.tick(),Err(Error::TickOverflow));assert_eq!(p.observe(),a);
        p.set_powered(true).unwrap();let a=p.observe();assert_eq!(p.set_powered(true),Err(Error::RedundantPower));assert_eq!(p.observe(),a);
    }
}
