//! Original recurrence fitted to the isolated 1.21.8 furnace observation.
//! Fixed one-shot recipe: one cobblestone + one coal -> one stone.
//! No general recipe registry, XP, stacking, or pending-state import/export.
pub const COOK_TICKS:u16=200;
pub const FUEL_TICKS:u16=1600;
pub const MAX_BATCH:u16=4096;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Item{Cobblestone,Coal,Stone}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Counters{pub cook_spent:u16,pub cook_total:u16,pub fuel_remaining:u16,pub fuel_total:u16}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Observation{pub game_time:u64,pub slots:[Option<Item>;3],pub counters:Counters,pub lit:bool}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{DuplicateInsertion,StepBeforeInsertion,InvalidBatch,TickOverflow}
pub struct Furnace{now:u64,inserted:bool,slots:[Option<Item>;3],c:Counters}
impl Furnace{
    pub fn new(now:u64)->Self{Self{now,inserted:false,slots:[None;3],
        c:Counters{cook_spent:0,cook_total:0,fuel_remaining:0,fuel_total:0}}}
    pub fn observe(&self)->Observation{Observation{game_time:self.now,slots:self.slots,counters:self.c,lit:self.c.fuel_remaining!=0}}
    /// One authorized external insertion, atomically changing the two
    /// dedicated unit slots; other counts/items/edits are unsupported.
    pub fn insert_recipe(&mut self)->Result<Observation,Error>{
        if self.inserted{return Err(Error::DuplicateInsertion)}
        self.slots[0]=Some(Item::Cobblestone);self.slots[1]=Some(Item::Coal);
        self.c.cook_total=COOK_TICKS;self.inserted=true;Ok(self.observe())
    }
    /// One-to-4096 actual discrete model updates, with all fallible
    /// preconditions checked before any tick or inventory mutation.
    pub fn step(&mut self,n:u16)->Result<Observation,Error>{
        if !self.inserted{return Err(Error::StepBeforeInsertion)}
        if !(1..=MAX_BATCH).contains(&n){return Err(Error::InvalidBatch)}
        self.now.checked_add(u64::from(n)).ok_or(Error::TickOverflow)?;
        for _ in 0..n{
            let c=&mut self.c;
            if c.fuel_remaining>0{c.fuel_remaining-=1;}
            if self.slots[0]==Some(Item::Cobblestone) && self.slots[1]==Some(Item::Coal) && c.fuel_remaining==0{
                self.slots[1]=None;c.fuel_remaining=FUEL_TICKS;c.fuel_total=FUEL_TICKS;
            }
            if self.slots[0]==Some(Item::Cobblestone) && c.fuel_remaining>0{
                c.cook_spent+=1;
                if c.cook_spent==COOK_TICKS {
                    self.slots[0]=None;self.slots[2]=Some(Item::Stone);c.cook_spent=0;
                }
            }
            self.now+=1;
            debug_assert_eq!(usize::from(self.slots[0].is_some())+usize::from(self.slots[2].is_some()),1);
        }
        Ok(self.observe())
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn independent_all_ticks(){
        let mut f=Furnace::new(90);let initial=f.observe();assert_eq!(initial.slots,[None;3]);assert_eq!(initial.counters,Counters{cook_spent:0,cook_total:0,fuel_remaining:0,fuel_total:0});
        let a=f.insert_recipe().unwrap();assert_eq!(a.slots,[Some(Item::Cobblestone),Some(Item::Coal),None]);assert_eq!(a.counters.cook_total,200);
        for n in 1u16..=4096{
            let a=f.step(1).unwrap();
            assert_eq!(a.game_time,90+u64::from(n));assert_eq!(a.slots,if n<200{[Some(Item::Cobblestone),None,None]}else{[None,None,Some(Item::Stone)]});
            assert_eq!(a.counters,Counters{cook_spent:if n<200{n}else{0},cook_total:200,fuel_remaining:1601u16.saturating_sub(n),fuel_total:1600});
            assert_eq!(a.lit,n<1601);
        }
    }
    #[test]fn batched_is_exact_single_ticks(){
        for start in [0,90,1_000_000]{
            let mut a=Furnace::new(start);let mut b=Furnace::new(start);
            a.insert_recipe().unwrap();b.insert_recipe().unwrap();
            for n in [1,64,64,64,5,1,1,1,1,1421,200,4096]{
                let expected=a.step(n).unwrap();for _ in 0..n{b.step(1).unwrap();}assert_eq!(expected,b.observe());
            }
        }
    }
    #[test]fn rejected_operations_are_atomic(){
        let mut f=Furnace::new(u64::MAX-1);let start=f.observe();
        assert_eq!(f.step(1),Err(Error::StepBeforeInsertion));assert_eq!(start,f.observe());
        let start=f.insert_recipe().unwrap();
        assert_eq!(f.insert_recipe(),Err(Error::DuplicateInsertion));
        for (n,e) in [(0,Error::InvalidBatch),(MAX_BATCH+1,Error::InvalidBatch),(2,Error::TickOverflow)]{
            assert_eq!(f.step(n),Err(e));assert_eq!(f.observe(),start);
        }
        f.step(1).unwrap();let start=f.observe();assert_eq!(f.step(1),Err(Error::TickOverflow));assert_eq!(f.observe(),start);
    }
}
