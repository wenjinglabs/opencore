//! Original bounded deterministic push-only machine graph, not a general
//! hopper simulator. Directed disjoint paths in ascending node order.
//! Per-tick transfer and empty-receiver cooldown rules explicitly defined.
use crate::inventory::{Error as IE,ItemId,Stack,Scanned};
pub const MAX_NODES:usize=64;
pub const COOLDOWN:u8=8;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Destination{Hopper(u8),Chest(u8)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Topology,NodeBounds,Inventory(IE),TickOverflow}
impl From<IE> for Error{fn from(e:IE)->Self{Self::Inventory(e)}}
mod sealed{pub trait Sealed{}}
pub trait Schedule:sealed::Sealed+Default{
    const ACTIVE:bool;
    fn bits(&self)->u64;
    fn mark(&mut self,i:usize,active:bool);
}
#[derive(Default)]pub struct FullScan;
impl sealed::Sealed for FullScan{}
impl Schedule for FullScan{
    const ACTIVE:bool=false;fn bits(&self)->u64{0}fn mark(&mut self,_:usize,_:bool){}
}
#[derive(Default)]pub struct ActiveSet(u64);
impl sealed::Sealed for ActiveSet{}
impl Schedule for ActiveSet{
    const ACTIVE:bool=true;fn bits(&self)->u64{self.0}
    fn mark(&mut self,i:usize,active:bool){let b=1u64<<i;if active{self.0|=b}else{self.0&=!b}}
}
struct Hopper{inventory:Scanned<5>,cooldown:u8,dst:Destination}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct HopperState{pub slots:[Option<Stack>;5],pub cooldown:u8}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct TickStats{pub visited:u8,pub transferred:u8}
pub struct Network<S:Schedule>{
    now:u64,hoppers:Vec<Hopper>,chests:Vec<Scanned<27>>,schedule:S,
}
impl<S:Schedule> Network<S>{
    /// Explicit fixed topology; no backwards/self edges, fan-in, filters,
    /// powered blocks, pull rules, or general graph cycles. Chest sink may
    /// be unused. Creation validates topology before allocating inventories.
    pub fn new(now:u64,destinations:&[Destination],chests:usize)->Result<Self,Error>{
        let n=destinations.len();
        if !(1..=MAX_NODES).contains(&n)||!(1..=MAX_NODES).contains(&chests){return Err(Error::Topology)}
        let(mut seen_h,mut seen_c)=(0u64,0u64);
        for (i,&d) in destinations.iter().enumerate(){
            let (seen,k)=match d{Destination::Hopper(k)if usize::from(k)>i && usize::from(k)<n=>(&mut seen_h,k),
                Destination::Chest(k)if usize::from(k)<chests=>(&mut seen_c,k),_=>return Err(Error::Topology)};
            let b=1u64<<k;if *seen&b!=0{return Err(Error::Topology)}*seen|=b;
        }
        let mut h=Vec::with_capacity(n);let mut c=Vec::with_capacity(chests);
        for &d in destinations{h.push(Hopper{inventory:Scanned::new()?,cooldown:0,dst:d});}
        for _ in 0..chests{c.push(Scanned::new()?);}
        Ok(Self{now,hoppers:h,chests:c,schedule:S::default()})
    }
    pub fn now(&self)->u64{self.now}
    pub fn hopper_count(&self)->usize{self.hoppers.len()}
    pub fn chest_count(&self)->usize{self.chests.len()}
    pub fn hopper(&self,i:usize)->Option<HopperState>{self.hoppers.get(i).map(|h|HopperState{slots:*h.inventory.slots(),cooldown:h.cooldown})}
    pub fn chest(&self,i:usize)->Option<[Option<Stack>;27]>{self.chests.get(i).map(|c|*c.slots())}
    /// Explicit external fixture insertion, outside conserving tick transfer.
    pub fn insert_hopper(&mut self,i:usize,id:ItemId,amount:u32)->Result<(),Error>{
        self.hoppers.get_mut(i).ok_or(Error::NodeBounds)?.inventory.insert_exact(id,amount)?;
        self.schedule.mark(i,true);Ok(())
    }
    pub fn insert_chest(&mut self,i:usize,id:ItemId,amount:u32)->Result<(),Error>{
        self.chests.get_mut(i).ok_or(Error::NodeBounds)?.insert_exact(id,amount)?;Ok(())
    }
    pub fn extract_chest(&mut self,i:usize,id:ItemId,amount:u32)->Result<(),Error>{
        self.chests.get_mut(i).ok_or(Error::NodeBounds)?.extract_exact(id,amount)?;Ok(())
    }
    pub fn total(&self,id:ItemId)->u32{
        self.hoppers.iter().map(|h|h.inventory.total(id)).sum::<u32>()+self.chests.iter().map(|c|c.total(id)).sum::<u32>()
    }
    /// Transfer attempt on deterministic first occupied slot. Unsupported
    /// destination/slots cannot exist after validation; blocked destination
    /// leaves both inventories unchanged and source stays active. If a hopper
    /// was empty and receives one item, assign receiver cooldown=8; because
    /// edges are forward, receiver still executes this same model tick.
    fn visit(&mut self,i:usize)->(bool,Option<usize>,bool){
        let(left,right)=self.hoppers.split_at_mut(i+1);let h=&mut left[i];
        h.cooldown=h.cooldown.saturating_sub(1);
        if h.cooldown!=0{return (false,None,true)}
        let Some(slot)=h.inventory.first_occupied() else{return (false,None,false)};
        let item=h.inventory.slot(slot).expect("validated slot").expect("occupied slot").item();
        let (result,receiver)=match h.dst{
            Destination::Chest(j)=>(h.inventory.transfer_exact(&mut self.chests[usize::from(j)],slot,item,1),None),
            Destination::Hopper(j)=>{
                let j=usize::from(j);let dst=&mut right[j-i-1];
                let empty=dst.inventory.first_occupied().is_none();
                let r=h.inventory.transfer_exact(&mut dst.inventory,slot,item,1);
                if r.is_ok()&&empty{dst.cooldown=COOLDOWN;}
                (r,Some(j))
            }
        };
        match result{
            Ok(())=>{h.cooldown=COOLDOWN;(true,receiver,true)},
            Err(IE::Full)=>(false,None,true),
            Err(_)=>unreachable!("validated internal transfer"),
        }
    }
    /// Executes exactly one authoritative model tick, including empty
    /// network. Active policy skips only no-item/cooldown-zero no-ops, visits
    /// all due nodes in the identical ascending order as FullScan, and
    /// activates newly receiving downstream nodes during the same tick.
    pub fn tick(&mut self)->Result<TickStats,Error>{
        let next=self.now.checked_add(1).ok_or(Error::TickOverflow)?;
        let mut stats=TickStats::default();
        if S::ACTIVE {
            let mut pending=self.schedule.bits();
            while pending!=0{
                let i=pending.trailing_zeros() as usize;pending&=pending-1;stats.visited+=1;
                let (transferred,dst,still_active)=self.visit(i);stats.transferred+=u8::from(transferred);
                self.schedule.mark(i,still_active);
                if let Some(j)=dst{self.schedule.mark(j,true);pending|=1u64<<j;}
            }
        }else{
            for i in 0..self.hoppers.len(){stats.visited+=1;stats.transferred+=u8::from(self.visit(i).0);}
        }
        self.now=next;Ok(stats)
    }
    /// Capacity model only: vector backing bytes + inline struct bytes.
    /// No allocator headers/RSS claims.
    pub fn capacity_bytes(&self)->usize{
        std::mem::size_of::<Self>()+self.hoppers.capacity()*std::mem::size_of::<Hopper>()+
        self.chests.capacity()*std::mem::size_of::<Scanned<27>>()
    }
}
#[cfg(test)]mod tests{
    use super::*;
    fn parity(a:&Network<FullScan>,b:&Network<ActiveSet>){
        assert_eq!(a.now(),b.now());assert_eq!(a.chest_count(),b.chest_count());assert_eq!(a.hopper_count(),b.hopper_count());
        for i in 0..a.hopper_count(){assert_eq!(a.hopper(i),b.hopper(i));}
        for i in 0..a.chest_count(){assert_eq!(a.chest(i),b.chest(i));}
        let mut want=0u64;
        for i in 0..b.hopper_count(){let h=b.hopper(i).unwrap();if h.cooldown!=0||h.slots.iter().any(Option::is_some){want|=1u64<<i;}}
        assert_eq!(b.schedule.bits(),want);
    }
    #[test]fn exact_two_hopper_trace(){
        let d=[Destination::Hopper(1),Destination::Chest(0)];let mut a=Network::<FullScan>::new(96,&d,1).unwrap();let mut b=Network::<ActiveSet>::new(96,&d,1).unwrap();
        a.insert_hopper(0,ItemId::Stone,4).unwrap();b.insert_hopper(0,ItemId::Stone,4).unwrap();
        for t in 1..=48{
            let x=a.tick().unwrap();let y=b.tick().unwrap();assert_eq!(x.transferred,y.transferred);parity(&a,&b);
            let sent=[1,9,17,25].iter().filter(|&&k|k<=t).count();
            let received=[8,16,24,32].iter().filter(|&&k|k<=t).count();
            let count=|s:&[Option<Stack>]|s.iter().flatten().map(|x|usize::from(x.count())).sum::<usize>();
            assert_eq!(count(&a.hopper(0).unwrap().slots),4-sent);assert_eq!(count(&a.hopper(1).unwrap().slots),sent-received);assert_eq!(count(&a.chest(0).unwrap()),received);
            assert_eq!(a.total(ItemId::Stone),4);
        }
        assert_eq!(b.schedule.bits(),0);assert_eq!(b.tick().unwrap().visited,0);assert_eq!(b.now(),145);
    }
    #[test]fn reject_topology_and_invalid_transactions(){
        use Destination::*;
        for (d,c) in [(vec![],1),(vec![Hopper(0)],1),(vec![Hopper(1),Hopper(0)],1),
            (vec![Hopper(2),Hopper(2),Chest(0)],1),(vec![Chest(0),Chest(0)],1),(vec![Chest(1)],1),(vec![Chest(0)],0)]{
            assert!(matches!(Network::<ActiveSet>::new(0,&d,c),Err(Error::Topology)));
        }
        let mut b=Network::<ActiveSet>::new(u64::MAX,&[Chest(0)],1).unwrap();let before=b.hopper(0);
        assert_eq!(b.insert_hopper(1,ItemId::Stone,1),Err(Error::NodeBounds));
        assert_eq!(b.insert_hopper(0,ItemId::Stone,321),Err(Error::Inventory(IE::Full)));
        assert_eq!(b.tick(),Err(Error::TickOverflow));assert_eq!(b.hopper(0),before);assert_eq!(b.schedule.bits(),0);
    }
    #[test]fn blocked_destination_retries(){
        use Destination::*;let mut b=Network::<ActiveSet>::new(0,&[Hopper(1),Chest(0)],1).unwrap();
        b.insert_chest(0,ItemId::Dirt,27*64).unwrap();b.insert_hopper(0,ItemId::Stone,1).unwrap();
        for _ in 0..24{b.tick().unwrap();}
        assert_eq!(b.hopper(1).unwrap().slots[0].unwrap().item(),ItemId::Stone);assert_ne!(b.schedule.bits(),0);
        b.extract_chest(0,ItemId::Dirt,64).unwrap();assert_eq!(b.tick().unwrap().transferred,1);
        assert_eq!(b.total(ItemId::Stone),1);assert_eq!(b.chest(0).unwrap()[0].unwrap().item(),ItemId::Stone);
    }
    #[test]fn randomized_full_vs_active_exact(){
        use Destination::*;
        let d=(0..64).map(|i|if i%4!=3{Hopper(i+1)}else{Chest(i/4)}).collect::<Vec<_>>();
        let mut a=Network::<FullScan>::new(77,&d,16).unwrap();let mut b=Network::<ActiveSet>::new(77,&d,16).unwrap();
        let items=[ItemId::Stone,ItemId::Dirt,ItemId::Test16,ItemId::Test1];let mut rng=0x61b28a279103bdeu64;
        for step in 0..20000{
            rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;let id=items[(rng%4)as usize];let amount=1+((rng>>32)%92)as u32;
            let n=(rng>>8) as usize%64;let c=n/4;
            let (x,y)=match step%7{0=>(a.insert_hopper(n,id,amount),b.insert_hopper(n,id,amount)),2=>(a.insert_chest(c,id,amount),b.insert_chest(c,id,amount)),4=>(a.extract_chest(c,id,amount),b.extract_chest(c,id,amount)),_=>(Ok(()),Ok(()))};
            assert_eq!(x,y);parity(&a,&b);
            let pre=items.map(|x|a.total(x));let x=a.tick().unwrap();let y=b.tick().unwrap();assert_eq!(x.transferred,y.transferred);assert!(y.visited<=x.visited);parity(&a,&b);
            assert_eq!(pre,items.map(|x|a.total(x)));
        }
    }
}
