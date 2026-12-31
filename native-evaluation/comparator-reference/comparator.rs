//! Original settled one-chest homogeneous-stone model fitted to sampled
//! actual fullness outputs. No generalized comparator or tick behavior.
use crate::inventory::{Error as IE,ItemId,Stack,Scanned};
pub const SLOTS:usize=27;
pub const CAPACITY:u16=SLOTS as u16*64;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{InvalidTotal,UnsupportedItem,Inventory(IE)}
impl From<IE> for Error{fn from(e:IE)->Self{Self::Inventory(e)}}
/// Mathematical interpolation for one plain-stone chest only. General
/// item components/slot limits/containers/behavior not inferred.
pub fn signal_for_total(total:u16)->Result<u8,Error>{
    if total>CAPACITY{return Err(Error::InvalidTotal)}
    Ok(if total==0{0}else{1+((14*u32::from(total))/u32::from(CAPACITY)) as u8})
}
mod sealed{pub trait Sealed{}}
pub trait Tally:sealed::Sealed+Default{
    fn total(&self,inventory:&Scanned<SLOTS>)->u16;
    fn replace(&mut self,old:u8,new:u8);
}
#[derive(Default)]pub struct ScanTotal;
impl sealed::Sealed for ScanTotal{}
impl Tally for ScanTotal{
    fn total(&self,i:&Scanned<SLOTS>)->u16{i.total(ItemId::Stone) as u16}
    fn replace(&mut self,_:u8,_:u8){}
}
#[derive(Default)]pub struct CachedTotal(u16);
impl sealed::Sealed for CachedTotal{}
impl Tally for CachedTotal{
    fn total(&self,_:&Scanned<SLOTS>)->u16{self.0}
    fn replace(&mut self,old:u8,new:u8){self.0=self.0-u16::from(old)+u16::from(new);}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Observation{
    pub slots:[Option<Stack>;SLOTS],pub total:u16,pub comparator_output:u8,pub dust_power:u8,pub comparator_powered:bool,pub lamp_lit:bool,
}
pub struct Chest<T:Tally>{inventory:Scanned<SLOTS>,tally:T}
impl<T:Tally> Chest<T>{
    pub fn new()->Self{Self{inventory:Scanned::new().unwrap(),tally:T::default()}}
    pub fn total(&self)->u16{self.tally.total(&self.inventory)}
    pub fn signal(&self)->u8{signal_for_total(self.total()).expect("validated homogeneous chest")}
    pub fn observe(&self)->Observation{
        let n=self.total();let sig=signal_for_total(n).unwrap();
        Observation{slots:*self.inventory.slots(),total:n,comparator_output:sig,dust_power:sig,comparator_powered:sig>0,lamp_lit:sig>0}
    }
    /// Explicit synthetic external slot edit (not conserving transaction).
    /// Reject mixed items/out-of-bounds before changing inventory or tally.
    pub fn replace_slot(&mut self,i:usize,new:Option<Stack>)->Result<(),Error>{
        if new.is_some_and(|s|s.item()!=ItemId::Stone){return Err(Error::UnsupportedItem)}
        let old=self.inventory.slot(i)?;
        if old==new{return Ok(())}
        self.inventory.replace_slot(i,new)?;
        self.tally.replace(old.map(Stack::count).unwrap_or(0),new.map(Stack::count).unwrap_or(0));
        debug_assert_eq!(self.total()as u32,self.inventory.total(ItemId::Stone));
        Ok(())
    }
    /// Canonical full slots followed by partial slot and empty suffix,
    /// exactly the controlled actual fixture's external authored totals.
    /// All target slots validated by total bound before any write.
    pub fn set_total(&mut self,n:u32)->Result<(),Error>{
        if n>u32::from(CAPACITY){return Err(Error::InvalidTotal)}
        let mut rem=n;
        for i in 0..SLOTS{
            let amount=rem.min(64);rem-=amount;
            let stack=if amount==0{None}else{Some(Stack::new(ItemId::Stone,amount).expect("bounded amount"))};
            self.replace_slot(i,stack).expect("validated slot/item");
        }
        Ok(())
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn exhaustive_homogeneous_totals(){
        let(mut a,mut b)=(Chest::<ScanTotal>::new(),Chest::<CachedTotal>::new());
        for n in 0..=CAPACITY{
            a.set_total(u32::from(n)).unwrap();b.set_total(u32::from(n)).unwrap();assert_eq!(a.observe(),b.observe());
            let expected=if n==0{0}else{1+(1..=14).filter(|k|u32::from(n)*14>=k*u32::from(CAPACITY)).count()as u8};
            assert_eq!(a.signal(),expected);
            assert_eq!(a.total(),n);
            for (i,s) in a.observe().slots.iter().enumerate(){
                let k=n.saturating_sub(i as u16*64).min(64);
                assert_eq!(s.map(Stack::count).unwrap_or(0),k as u8);
            }
        }
        assert_eq!([0,1,64,123,124,864,1727,1728,0,124].map(|n|signal_for_total(n).unwrap()),[0,1,1,1,2,8,14,15,0,2]);
    }
    #[test]fn randomized_cached_total_and_exact_slots(){
        let(mut a,mut b)=(Chest::<ScanTotal>::new(),Chest::<CachedTotal>::new());let mut oracle=[0u8;SLOTS];let mut rng=0x71e13924abfe1u64;
        for t in 0..100_000{
            rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;let i=(rng as usize)%29;let n=((rng>>16)%65)as u8;
            let stack=if n==0{None}else{Some(Stack::new(if t%31==0{ItemId::Dirt}else{ItemId::Stone},u32::from(n)).unwrap())};
            let before=a.observe();let x=a.replace_slot(i,stack);let y=b.replace_slot(i,stack);assert_eq!(x,y);
            if x.is_ok(){oracle[i]=n;}else{assert_eq!(a.observe(),before);}
            let expected=oracle.iter().map(|&x|u16::from(x)).sum::<u16>();assert_eq!(a.total(),expected);assert_eq!(b.total(),expected);assert_eq!(a.observe(),b.observe());
            assert_eq!(a.observe().slots.map(|s|s.map(Stack::count).unwrap_or(0)),oracle);
        }
    }
    #[test]fn overflow_and_unknown_item_atomic(){
        let mut b=Chest::<CachedTotal>::new();b.set_total(1728).unwrap();let before=b.observe();
        assert_eq!(b.set_total(1729),Err(Error::InvalidTotal));assert_eq!(b.set_total(u32::MAX),Err(Error::InvalidTotal));
        assert_eq!(b.replace_slot(0,Some(Stack::new(ItemId::Dirt,1).unwrap())),Err(Error::UnsupportedItem));
        assert_eq!(b.replace_slot(27,None),Err(Error::Inventory(IE::SlotBounds)));assert_eq!(b.observe(),before);
        b.set_total(0).unwrap();assert_eq!(b.total(),0);
    }
}
