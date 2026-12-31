//! Original settled comparator projection for exactly three plain item
//! identities with declared stack limits. Local enum, not the prior ItemId.
//! Common denominator64 maps rational slot occupancies to exact integers.
//! No arbitrary items/components, side signals, comparator timing or mods.
pub const SLOTS:usize=27;
pub const MAX_UNITS:u16=64*SLOTS as u16;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{InvalidCount,SlotBounds,Units}
#[repr(u8)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Item{Stone=1,Egg=2,WoodenShovel=3}
impl Item{
    pub fn name(self)->&'static str{match self{Self::Stone=>"minecraft:stone",Self::Egg=>"minecraft:egg",Self::WoodenShovel=>"minecraft:wooden_shovel"}}
    pub fn from_name(s:&str)->Option<Self>{match s{"minecraft:stone"=>Some(Self::Stone),"minecraft:egg"=>Some(Self::Egg),"minecraft:wooden_shovel"=>Some(Self::WoodenShovel),_=>None}}
    pub fn limit(self)->u8{match self{Self::Stone=>64,Self::Egg=>16,Self::WoodenShovel=>1}}
    fn scale(self)->u16{match self{Self::Stone=>1,Self::Egg=>4,Self::WoodenShovel=>64}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Stack{item:Item,count:u8}
impl Stack{
    pub fn new(item:Item,count:u32)->Result<Self,Error>{
        if count==0||count>u32::from(item.limit()){return Err(Error::InvalidCount)}
        Ok(Self{item,count:count as u8})
    }
    pub fn item(self)->Item{self.item}
    pub fn count(self)->u8{self.count}
    pub fn units(self)->u16{u16::from(self.count)*self.item.scale()}
}
pub type Slots=[Option<Stack>;SLOTS];
/// Observed subset formula interpolation, not all actual states verified.
/// Max 14*1728 comfortably fits u32, no floating rounding/platform drift.
pub fn signal_for_units(units:u16)->Result<u8,Error>{
    if units>MAX_UNITS{return Err(Error::Units)}
    Ok(if units==0{0}else{1+((14*u32::from(units))/u32::from(MAX_UNITS)) as u8})
}
mod sealed{pub trait Sealed{}}
pub trait Tally:sealed::Sealed+Default{
    fn units(&self,slots:&Slots)->u16;
    fn replace(&mut self,old:u16,new:u16);
}
#[derive(Default)]pub struct ScanUnits;
impl sealed::Sealed for ScanUnits{}
impl Tally for ScanUnits{
    fn units(&self,s:&Slots)->u16{s.iter().flatten().map(|x|x.units()).sum()}
    fn replace(&mut self,_:u16,_:u16){}
}
#[derive(Default)]pub struct CachedUnits(u16);
impl sealed::Sealed for CachedUnits{}
impl Tally for CachedUnits{
    fn units(&self,_:&Slots)->u16{self.0}
    fn replace(&mut self,old:u16,new:u16){self.0=self.0-old+new;}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Observation{
    pub slots:Slots,pub item_count:u16,pub stack_count:u8,pub units:u16,
    pub comparator_output:u8,pub dust_power:u8,pub comparator_powered:bool,pub lamp_lit:bool,
}
pub struct Chest<T:Tally>{slots:Slots,tally:T}
impl<T:Tally> Chest<T>{
    pub fn new()->Self{Self{slots:[None;SLOTS],tally:T::default()}}
    pub fn slots(&self)->&Slots{&self.slots}
    pub fn units(&self)->u16{self.tally.units(&self.slots)}
    pub fn signal(&self)->u8{signal_for_units(self.units()).expect("bounded typed slots")}
    pub fn observe(&self)->Observation{
        let units=self.units();let sig=signal_for_units(units).unwrap();
        Observation{slots:self.slots,item_count:self.slots.iter().flatten().map(|s|u16::from(s.count())).sum(),
            stack_count:self.slots.iter().flatten().count()as u8,units,
            comparator_output:sig,dust_power:sig,comparator_powered:sig>0,lamp_lit:sig>0}
    }
    /// Explicit external slot replacement, not a conserving transaction.
    /// Validated private stack type; slot bounds checked before mutation.
    pub fn replace_slot(&mut self,i:usize,new:Option<Stack>)->Result<(),Error>{
        let old=*self.slots.get(i).ok_or(Error::SlotBounds)?;
        if old==new{return Ok(())}
        self.slots[i]=new;self.tally.replace(old.map(Stack::units).unwrap_or(0),new.map(Stack::units).unwrap_or(0));
        debug_assert_eq!(self.units(),self.slots.iter().flatten().map(|s|s.units()).sum());
        Ok(())
    }
    /// Entire typed stage array accepted atomically (no invalid Stack can
    /// be constructed through public API); only changed slots written.
    pub fn set_slots(&mut self,new:Slots){
        for (i,s) in new.into_iter().enumerate(){self.replace_slot(i,s).expect("array bounds");}
    }
}
#[cfg(test)]mod tests{
    use super::*;
    const IDS:[Item;3]=[Item::Stone,Item::Egg,Item::WoodenShovel];
    fn s(i:Item,n:u32)->Option<Stack>{Some(Stack::new(i,n).unwrap())}
    #[test]fn independently_derived_thresholds_and_limits(){
        for u in 0..=MAX_UNITS{
            let expected=if u==0{0}else{1+(1..=14).filter(|k|u32::from(u)*14>=k*u32::from(MAX_UNITS)).count()as u8};
            assert_eq!(signal_for_units(u),Ok(expected));
        }
        assert_eq!(signal_for_units(MAX_UNITS+1),Err(Error::Units));
        for i in IDS{
            for n in 1..=i.limit(){
                let s=Stack::new(i,u32::from(n)).unwrap();
                // Independent exact rationals, common denominator 64.
                assert_eq!(u32::from(s.units())*u32::from(i.limit()),u32::from(n)*64);
            }
            assert_eq!(Stack::new(i,0),Err(Error::InvalidCount));assert_eq!(Stack::new(i,u32::from(i.limit())+1),Err(Error::InvalidCount));
        }
        assert!(Item::from_name("minecraft:dirt").is_none());
    }
    #[test]fn actual_authored_stage_projection(){
        let(mut a,mut b)=(Chest::<ScanUnits>::new(),Chest::<CachedUnits>::new());
        let mut slots=[None;SLOTS];let mut output=vec![a.signal()];
        slots[0]=s(Item::Stone,2);a.set_slots(slots);b.set_slots(slots);output.push(a.signal());assert_eq!(a.observe(),b.observe());
        slots[0]=s(Item::Egg,2);a.set_slots(slots);b.set_slots(slots);output.push(a.signal());assert_eq!(a.observe(),b.observe());
        slots[0]=s(Item::WoodenShovel,1);slots[1]=s(Item::WoodenShovel,1);a.set_slots(slots);b.set_slots(slots);output.push(a.signal());assert_eq!(a.observe(),b.observe());
        slots[0]=s(Item::Stone,64);slots[1]=s(Item::Egg,14);a.set_slots(slots);b.set_slots(slots);output.push(a.signal());assert_eq!(a.observe(),b.observe());
        slots[1]=s(Item::Egg,15);a.set_slots(slots);b.set_slots(slots);output.push(a.signal());assert_eq!(a.observe(),b.observe());
        slots[1]=s(Item::Egg,16);slots[2]=s(Item::WoodenShovel,1);let triple=slots;a.set_slots(slots);b.set_slots(slots);output.push(a.signal());assert_eq!(a.observe(),b.observe());
        for (i,x) in slots.iter_mut().enumerate(){let id=IDS[i%3];*x=s(id,u32::from(id.limit()));}
        slots[1]=s(Item::Egg,15);a.set_slots(slots);b.set_slots(slots);output.push(a.signal());assert_eq!(a.observe(),b.observe());
        slots[1]=s(Item::Egg,16);a.set_slots(slots);b.set_slots(slots);output.push(a.signal());assert_eq!(a.observe(),b.observe());
        a.set_slots([None;SLOTS]);b.set_slots([None;SLOTS]);output.push(a.signal());assert_eq!(a.observe(),b.observe());
        a.set_slots(triple);b.set_slots(triple);output.push(a.signal());assert_eq!(a.observe(),b.observe());
        assert_eq!(output,[0,1,1,2,1,2,2,14,15,0,2]);assert_eq!(a.observe().item_count,81);
    }
    #[test]fn random_cache_exact_and_invalid_atomic(){
        let(mut a,mut b)=(Chest::<ScanUnits>::new(),Chest::<CachedUnits>::new());let mut oracle=[None;SLOTS];let mut rng=0x63c1fe023891u64;
        for _ in 0..100_000{
            rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;
            let id=IDS[(rng%3)as usize];let n=((rng>>16)%u64::from(id.limit()+1))as u32;let i=((rng>>32)%29)as usize;
            let st=if n==0{None}else{s(id,n)};let before=a.observe();
            let x=a.replace_slot(i,st);let y=b.replace_slot(i,st);assert_eq!(x,y);
            if i<SLOTS{assert!(x.is_ok());oracle[i]=st;}else{assert_eq!(x,Err(Error::SlotBounds));assert_eq!(a.observe(),before);}
            let weighted=oracle.iter().flatten().map(|s|64*u32::from(s.count())/u32::from(s.item().limit())).sum::<u32>();
            assert_eq!(a.units()as u32,weighted);assert_eq!(b.units(),a.units());assert_eq!(a.observe(),b.observe());assert_eq!(a.slots(),&oracle);
        }
    }
}
