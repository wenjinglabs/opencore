//! Original model for the observed, single enabled east-facing hopper feeding
//! one isolated empty chest. Only the fixed four-stone external insertion is
//! supported. Observed transfer cadence, not a general hopper implementation.
use crate::inventory::{Inventory,Search,ItemId,Stack,Error as InventoryError};
pub const OBSERVED_COOLDOWN:u8=8;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Inventory(InventoryError),TickOverflow,UnsupportedInsert,UnsupportedStep}
impl From<InventoryError> for Error{fn from(e:InventoryError)->Self{Self::Inventory(e)}}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Observation{
    pub game_time:u64,pub cooldown:u8,pub hopper:[Option<Stack>;5],pub chest:[Option<Stack>;27],
    pub hopper_count:u32,pub chest_count:u32,
}
pub struct Hopper<S:Search>{
    now:u64,cooldown:u8,inserted:bool,hopper:Inventory<5,S>,chest:Inventory<27,S>,
}
impl<S:Search> Hopper<S>{
    pub fn new(now:u64)->Result<Self,Error>{
        Ok(Self{now,cooldown:0,inserted:false,hopper:Inventory::new()?,chest:Inventory::new()?})
    }
    pub fn observe(&self)->Observation{
        Observation{game_time:self.now,cooldown:self.cooldown,hopper:*self.hopper.slots(),chest:*self.chest.slots(),
            hopper_count:self.hopper.total(ItemId::Stone),chest_count:self.chest.total(ItemId::Stone)}
    }
    /// Exactly one authorized external fixture insertion while frozen.
    /// No general command parser or insertion-from-above behavior.
    pub fn insert_four(&mut self)->Result<Observation,Error>{
        if self.inserted||self.cooldown!=0||self.hopper.occupied_count()!=0||self.chest.occupied_count()!=0{return Err(Error::UnsupportedInsert)}
        self.hopper.replace_slot(0,Some(Stack::new(ItemId::Stone,4)?))?;
        self.inserted=true;Ok(self.observe())
    }
    /// Observed rule: decrement positive cooldown by one, attempt one item
    /// only when resulting cooldown is zero, reset to 8 on success. This
    /// reproduces the measured cadence for supported, always-space target.
    /// Transfer validation precedes writes and tick/cooldown commit.
    pub fn step(&mut self)->Result<Observation,Error>{
        if !self.inserted{return Err(Error::UnsupportedStep)}
        let next=self.now.checked_add(1).ok_or(Error::TickOverflow)?;
        let mut cd=self.cooldown.saturating_sub(1);
        if cd==0{
            if let Some(i)=self.hopper.first_occupied(){
                self.hopper.transfer_exact(&mut self.chest,i,ItemId::Stone,1)?;
                cd=OBSERVED_COOLDOWN;
            }
        }
        self.now=next;self.cooldown=cd;
        debug_assert_eq!(self.hopper.total(ItemId::Stone)+self.chest.total(ItemId::Stone),4);
        Ok(self.observe())
    }
}
#[cfg(test)]mod tests{
    use super::*;use crate::inventory::{Scan,Masked};
    fn timeline<S:Search>()->Vec<Observation>{
        let mut h=Hopper::<S>::new(90).unwrap();let mut r=vec![h.observe(),h.insert_four().unwrap()];
        for _ in 1..=40{r.push(h.step().unwrap());}r
    }
    #[test]fn exact_observed_cadence_and_conservation(){
        let a=timeline::<Scan>();let b=timeline::<Masked>();assert_eq!(a,b);
        assert_eq!(a[0].hopper_count,0);assert_eq!(a[1].hopper_count,4);assert_eq!(a[1].cooldown,0);
        let transfers=[1u64,9,17,25];let mut previous=0;
        for o in &a[2..]{
            let i=o.game_time-90;
            let count=transfers.iter().filter(|&&v|v<=i).count()as u32;
            assert_eq!(o.hopper_count,4-count);assert_eq!(o.chest_count,count);assert_eq!(o.hopper_count+o.chest_count,4);
            if count!=previous{assert_eq!(o.cooldown,8);previous=count;}
            let last=transfers.iter().copied().filter(|&t|t<=i).max().unwrap();
            assert_eq!(o.cooldown,8u64.saturating_sub(i-last)as u8);
        }
        assert_eq!(a.last().unwrap().cooldown,0);assert_eq!(a.last().unwrap().chest[0].unwrap().count(),4);
    }
    #[test]fn reject_unobserved_insert_step_and_overflow(){
        let mut h=Hopper::<Scan>::new(u64::MAX).unwrap();let start=h.observe();
        assert_eq!(h.step(),Err(Error::UnsupportedStep));assert_eq!(h.observe(),start);
        h.insert_four().unwrap();let start=h.observe();assert_eq!(h.insert_four(),Err(Error::UnsupportedInsert));
        assert_eq!(h.step(),Err(Error::TickOverflow));assert_eq!(h.observe(),start);
    }
}
