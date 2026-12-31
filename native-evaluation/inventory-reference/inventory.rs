//! Original bounded deterministic stack inventory, separate from Minecraft
//! game code. Exact transactions, stable declared item IDs and limits.
//! No NBT/components, item durability, slot filters, sided IO, or mods.
use std::ops::Range;
pub const MAX_SLOTS:usize=64;
#[repr(u16)]
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub enum ItemId { Stone=1,Dirt=2,Test16=3,Test1=4 }
impl ItemId{
    pub fn from_raw(id:u16)->Option<Self>{match id{1=>Some(Self::Stone),2=>Some(Self::Dirt),3=>Some(Self::Test16),4=>Some(Self::Test1),_=>None}}
    pub fn raw(self)->u16{self as u16}
    pub fn limit(self)->u8{match self{Self::Stone|Self::Dirt=>64,Self::Test16=>16,Self::Test1=>1}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Stack{item:ItemId,count:u8}
impl Stack{
    pub fn new(item:ItemId,count:u32)->Result<Self,Error>{
        if count==0||count>u32::from(item.limit()){return Err(Error::InvalidStack)}
        Ok(Self{item,count:count as u8})
    }
    pub fn item(self)->ItemId{self.item}
    pub fn count(self)->u8{self.count}
}
type Slot=Option<Stack>;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{SlotCount,SlotBounds,InvalidStack,ZeroAmount,Full,Insufficient,ItemMismatch}
mod sealed{pub trait Sealed{}}
/// Search policy sealed to the two verified implementations.
pub trait Search:sealed::Sealed+Default+Copy{
    const MASKED:bool;
    fn mask(&self)->u64;
    fn set(&mut self,i:usize,occupied:bool);
}
#[derive(Clone,Copy,Debug,Default)]
pub struct Scan;
impl sealed::Sealed for Scan{}
impl Search for Scan{
    const MASKED:bool=false;
    fn mask(&self)->u64{0}
    fn set(&mut self,_:usize,_:bool){}
}
#[derive(Clone,Copy,Debug,Default)]
pub struct Masked(u64);
impl sealed::Sealed for Masked{}
impl Search for Masked{
    const MASKED:bool=true;
    fn mask(&self)->u64{self.0}
    fn set(&mut self,i:usize,occupied:bool){
        let bit=1u64<<i;if occupied{self.0|=bit}else{self.0&=!bit}
    }
}
enum Indices{Scan(Range<usize>),Bits(u64)}
impl Iterator for Indices{
    type Item=usize;
    #[inline]fn next(&mut self)->Option<Self::Item>{
        match self{Self::Scan(it)=>it.next(),Self::Bits(bits)=>{if *bits==0{return None}let i=bits.trailing_zeros()as usize;*bits&=*bits-1;Some(i)}}
    }
}
#[inline]fn valid_mask(n:usize)->u64{if n==64{u64::MAX}else{(1u64<<n)-1}}
/// Inline fixed-size slots, no heap allocations during normal operations.
/// N is a trusted compile-time configuration, validated to 1..64.
/// Search never changes slot semantics: ascending slot order, merge existing
/// matching stacks before using empty slots; extract ascending matching slots.
pub struct Inventory<const N:usize,S:Search>{
    slots:[Slot;N],search:S,
}
impl<const N:usize,S:Search> Inventory<N,S>{
    pub fn new()->Result<Self,Error>{
        if N==0||N>MAX_SLOTS{return Err(Error::SlotCount)}
        Ok(Self{slots:[None;N],search:S::default()})
    }
    pub fn slots(&self)->&[Slot;N]{&self.slots}
    pub fn slot(&self,i:usize)->Result<Slot,Error>{self.slots.get(i).copied().ok_or(Error::SlotBounds)}
    #[inline]fn put(&mut self,i:usize,s:Slot){self.slots[i]=s;self.search.set(i,s.is_some());}
    /// Explicit external slot replacement (e.g. fixture initialization), not
    /// a conserving transfer. A valid Stack cannot contain an illegal count.
    pub fn replace_slot(&mut self,i:usize,s:Slot)->Result<(),Error>{
        if i>=N{return Err(Error::SlotBounds)}
        self.put(i,s);Ok(())
    }
    #[inline]fn indices(&self,occupied:bool)->Indices{
        if S::MASKED{let b=self.search.mask();Indices::Bits(if occupied{b}else{valid_mask(N)&!b})}
        else{Indices::Scan(0..N)}
    }
    pub fn first_occupied(&self)->Option<usize>{self.indices(true).find(|&i|self.slots[i].is_some())}
    pub fn occupied_count(&self)->usize{
        if S::MASKED{self.search.mask().count_ones()as usize}else{self.slots.iter().filter(|x|x.is_some()).count()}
    }
    pub fn total(&self,item:ItemId)->u32{
        self.indices(true).filter_map(|i|self.slots[i]).filter(|s|s.item==item).map(|s|u32::from(s.count)).sum()
    }
    pub fn room(&self,item:ItemId)->u32{
        let max=u32::from(item.limit());
        // All sums at most 64*64=4096; no input-derived arithmetic can wrap.
        if S::MASKED{
            let matching:u32=self.indices(true).filter_map(|i|self.slots[i]).filter(|s|s.item==item).map(|s|max-u32::from(s.count)).sum();
            matching+(N-self.occupied_count())as u32*max
        }else{
            self.slots.iter().map(|s|match s{None=>max,Some(s)if s.item==item=>max-u32::from(s.count),_=>0}).sum()
        }
    }
    fn insert_known(&mut self,item:ItemId,mut amount:u32){
        let max=u32::from(item.limit());
        for i in self.indices(true){
            if amount==0{break}
            if let Some(s)=self.slots[i]{if s.item==item{
                let n=amount.min(max-u32::from(s.count));
                if n!=0{self.put(i,Some(Stack{item,count:s.count+n as u8}));amount-=n;}
            }}
        }
        for i in self.indices(false){
            if amount==0{break}
            if self.slots[i].is_none(){
                let n=amount.min(max);self.put(i,Some(Stack{item,count:n as u8}));amount-=n;
            }
        }
        debug_assert_eq!(amount,0);
    }
    pub fn insert_exact(&mut self,item:ItemId,amount:u32)->Result<(),Error>{
        if amount==0{return Err(Error::ZeroAmount)}
        if amount>self.room(item){return Err(Error::Full)}
        self.insert_known(item,amount);Ok(())
    }
    fn extract_known(&mut self,item:ItemId,mut amount:u32){
        for i in self.indices(true){
            if amount==0{break}
            if let Some(s)=self.slots[i]{if s.item==item{
                let n=amount.min(u32::from(s.count));let left=s.count-n as u8;
                self.put(i,if left==0{None}else{Some(Stack{item,count:left})});amount-=n;
            }}
        }
        debug_assert_eq!(amount,0);
    }
    pub fn extract_exact(&mut self,item:ItemId,amount:u32)->Result<(),Error>{
        if amount==0{return Err(Error::ZeroAmount)}
        if amount>self.total(item){return Err(Error::Insufficient)}
        self.extract_known(item,amount);Ok(())
    }
    /// Exact transfer from a specified source slot and required identity.
    /// Validate source slot/item/count and complete destination room before
    /// writing either inventory. A full/mismatch/insufficient/invalid request
    /// returns an error without any state change. Safe Rust prevents aliasing
    /// source and destination; this is single-threaded logical atomicity.
    pub fn transfer_exact<const M:usize,T:Search>(&mut self,dst:&mut Inventory<M,T>,slot:usize,item:ItemId,amount:u32)->Result<(),Error>{
        if amount==0{return Err(Error::ZeroAmount)}
        let s=self.slot(slot)?.ok_or(Error::Insufficient)?;
        if s.item!=item{return Err(Error::ItemMismatch)}
        if amount>u32::from(s.count){return Err(Error::Insufficient)}
        if amount>dst.room(item){return Err(Error::Full)}
        dst.insert_known(item,amount);
        let left=s.count-amount as u8;
        self.put(slot,if left==0{None}else{Some(Stack{item,count:left})});
        Ok(())
    }
}
pub type Scanned<const N:usize>=Inventory<N,Scan>;
pub type BitInventory<const N:usize>=Inventory<N,Masked>;

#[cfg(test)]mod tests{
    use super::*;
    const ITEMS:[ItemId;4]=[ItemId::Stone,ItemId::Dirt,ItemId::Test16,ItemId::Test1];
    // Independent slow oracle applies one item at a time into a cloned slot
    // array, discarding the clone on transactional failure.
    fn oracle_insert(mut a:Vec<Slot>,item:ItemId,n:u32)->Result<Vec<Slot>,Error>{
        if n==0{return Err(Error::ZeroAmount)}
        if n>a.len()as u32*64{return Err(Error::Full)}
        for _ in 0..n{
            if let Some(i)=a.iter().position(|s|s.is_some_and(|v|v.item==item&&v.count<item.limit())){a[i]=Some(Stack::new(item,u32::from(a[i].unwrap().count)+1).unwrap());}
            else if let Some(i)=a.iter().position(Option::is_none){a[i]=Some(Stack::new(item,1).unwrap());}
            else{return Err(Error::Full)}
        }Ok(a)
    }
    fn oracle_extract(mut a:Vec<Slot>,item:ItemId,n:u32)->Result<Vec<Slot>,Error>{
        if n==0{return Err(Error::ZeroAmount)}
        if n>a.len()as u32*64{return Err(Error::Insufficient)}
        for _ in 0..n{
            let i=a.iter().position(|s|s.is_some_and(|v|v.item==item)).ok_or(Error::Insufficient)?;
            let count=a[i].unwrap().count-1;a[i]=if count==0{None}else{Some(Stack::new(item,count as u32).unwrap())};
        }Ok(a)
    }
    fn run<const N:usize>(){
        let(mut a,mut b)=(Scanned::<N>::new().unwrap(),BitInventory::<N>::new().unwrap());let mut oracle=vec![None;N];
        let mut r=0x7319_27b5_5a12_9d02u64;let mut rnd=||{r^=r<<13;r^=r>>7;r^=r<<17;r};
        for i in 0..20_000{
            let v=rnd();let item=ITEMS[(v%4)as usize];let n=if i%101==0{u32::MAX}else{(v>>16)as u32%97};
            let insert=v&8==0;
            let expected=if insert{oracle_insert(oracle.clone(),item,n)}else{oracle_extract(oracle.clone(),item,n)};
            let x=if insert{a.insert_exact(item,n)}else{a.extract_exact(item,n)};
            let y=if insert{b.insert_exact(item,n)}else{b.extract_exact(item,n)};
            assert_eq!(x,y);
            match expected{Ok(o)=>{assert_eq!(x,Ok(()));oracle=o;}Err(e)=>assert_eq!(x,Err(e))}
            assert_eq!(a.slots().as_slice(),oracle);assert_eq!(a.slots(),b.slots());
            assert_eq!(a.first_occupied(),b.first_occupied());assert_eq!(a.occupied_count(),b.occupied_count());
            for item in ITEMS{assert_eq!(a.room(item),b.room(item));assert_eq!(a.total(item),b.total(item));}
        }
    }
    #[test]fn random_exact_oracle(){run::<1>();run::<5>();run::<27>();run::<64>();}
    #[test]fn declared_limits_and_bounds(){
        assert!(Scanned::<0>::new().is_err());assert!(BitInventory::<65>::new().is_err());
        for i in 5..=u16::MAX{assert_eq!(ItemId::from_raw(i),None);}
        for item in ITEMS{assert_eq!(Stack::new(item,0),Err(Error::InvalidStack));assert_eq!(Stack::new(item,u32::from(item.limit())+1),Err(Error::InvalidStack));}
        let mut a=BitInventory::<64>::new().unwrap();assert_eq!(a.replace_slot(64,None),Err(Error::SlotBounds));assert_eq!(a.slot(64),Err(Error::SlotBounds));
        a.replace_slot(63,Some(Stack::new(ItemId::Stone,64).unwrap())).unwrap();assert_eq!(a.first_occupied(),Some(63));assert_eq!(a.room(ItemId::Stone),63*64);
        assert_eq!(a.insert_exact(ItemId::Stone,u32::MAX),Err(Error::Full));assert_eq!(a.extract_exact(ItemId::Stone,u32::MAX),Err(Error::Insufficient));
        assert_eq!(a.slot(63).unwrap().unwrap().count(),64);
    }
    #[test]fn deterministic_merge_slot_order(){
        let mut a=BitInventory::<5>::new().unwrap();a.replace_slot(3,Some(Stack::new(ItemId::Stone,60).unwrap())).unwrap();
        a.replace_slot(1,Some(Stack::new(ItemId::Stone,62).unwrap())).unwrap();a.insert_exact(ItemId::Stone,8).unwrap();
        assert_eq!(a.slot(1).unwrap().unwrap().count(),64);assert_eq!(a.slot(3).unwrap().unwrap().count(),64);assert_eq!(a.slot(0).unwrap().unwrap().count(),2);
        a.extract_exact(ItemId::Stone,3).unwrap();assert!(a.slot(0).unwrap().is_none());assert_eq!(a.slot(1).unwrap().unwrap().count(),63);
    }
    #[test]fn random_transfer_transactions(){
        let mut r=0x6148_9ad2_3175_eb01u64;let mut rnd=||{r^=r<<13;r^=r>>7;r^=r<<17;r};
        for t in 0..10_000{
            let(mut src_a,mut src_b)=(Scanned::<5>::new().unwrap(),BitInventory::<5>::new().unwrap());
            let(mut dst_a,mut dst_b)=(Scanned::<27>::new().unwrap(),BitInventory::<27>::new().unwrap());
            for i in 0..32{let v=rnd();let item=ITEMS[(v%4)as usize];
                let stack=if v%5==0{None}else{Some(Stack::new(item,1+(v>>16)as u32%u32::from(item.limit())).unwrap())};
                if i<5{src_a.replace_slot(i,stack).unwrap();src_b.replace_slot(i,stack).unwrap();}
                else{dst_a.replace_slot(i-5,stack).unwrap();dst_b.replace_slot(i-5,stack).unwrap();}
            }
            let v=rnd();let slot=(v%7)as usize;let item=ITEMS[((v>>3)%4)as usize];
            let n=if t%61==0{u32::MAX}else{((v>>9)%80)as u32};
            let mut a=src_a.slots().to_vec();let mut b=dst_a.slots().to_vec();
            let before:Vec<_>=ITEMS.iter().map(|&id|src_a.total(id)+dst_a.total(id)).collect();
            let result=(||{
                if n==0{return Err(Error::ZeroAmount)}
                let stack=a.get(slot).ok_or(Error::SlotBounds)?.ok_or(Error::Insufficient)?;
                if stack.item!=item{return Err(Error::ItemMismatch)}
                if n>u32::from(stack.count){return Err(Error::Insufficient)}
                let next=oracle_insert(b.clone(),item,n)?;
                let left=stack.count-n as u8;
                a[slot]=if left==0{None}else{Some(Stack::new(item,u32::from(left)).unwrap())};
                b=next;Ok(())
            })();
            assert_eq!(src_a.transfer_exact(&mut dst_a,slot,item,n),result);
            assert_eq!(src_b.transfer_exact(&mut dst_b,slot,item,n),result);
            assert_eq!(src_a.slots().as_slice(),a);assert_eq!(dst_a.slots().as_slice(),b);
            assert_eq!(src_a.slots(),src_b.slots());assert_eq!(dst_a.slots(),dst_b.slots());
            assert_eq!(before,ITEMS.iter().map(|&id|src_a.total(id)+dst_a.total(id)).collect::<Vec<_>>());
        }
    }
    #[test]fn atomic_transfers_and_conservation(){
        let(mut a,mut b)=(Scanned::<5>::new().unwrap(),BitInventory::<27>::new().unwrap());
        a.replace_slot(0,Some(Stack::new(ItemId::Stone,4).unwrap())).unwrap();b.insert_exact(ItemId::Dirt,27*64).unwrap();
        let prev_a=*a.slots();let prev_b=*b.slots();
        for (slot,item,n,e) in [(0,ItemId::Stone,1,Error::Full),(0,ItemId::Dirt,1,Error::ItemMismatch),(0,ItemId::Stone,5,Error::Insufficient),
            (5,ItemId::Stone,1,Error::SlotBounds),(0,ItemId::Stone,0,Error::ZeroAmount),(0,ItemId::Stone,u32::MAX,Error::Insufficient)]{
            assert_eq!(a.transfer_exact(&mut b,slot,item,n),Err(e));assert_eq!(a.slots(),&prev_a);assert_eq!(b.slots(),&prev_b);
        }
        b.extract_exact(ItemId::Dirt,64).unwrap();let before=a.total(ItemId::Stone)+b.total(ItemId::Stone);
        for _ in 0..4{a.transfer_exact(&mut b,0,ItemId::Stone,1).unwrap();assert_eq!(before,a.total(ItemId::Stone)+b.total(ItemId::Stone));}
        assert!(a.first_occupied().is_none());assert_eq!(b.slot(0).unwrap().unwrap().count(),4);
    }
}
