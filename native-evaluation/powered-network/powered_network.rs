//! Additive original powered path experiment. Adapted from the frozen
//! unpowered machine-network model without modifying its source/benchmarks.
//! Direct power gates own outgoing movement only; incoming pushes are a
//! defined synthetic rule, not a claim of observed multi-node MC behavior.
use crate::inventory::{Error as IE,ItemId,Stack,Scanned};
use crate::network::{Destination,Error,Schedule,MAX_NODES,COOLDOWN,TickStats};
struct Hopper{inventory:Scanned<5>,cooldown:u8,powered:bool,dst:Destination}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct HopperState{pub slots:[Option<Stack>;5],pub cooldown:u8,pub powered:bool}
pub struct PoweredNetwork<S:Schedule>{
    now:u64,hoppers:Vec<Hopper>,chests:Vec<Scanned<27>>,schedule:S,
}
impl<S:Schedule> PoweredNetwork<S>{
    /// Explicit fixed topology; no backwards/self edges, fan-in, filters,
    /// branch/pull rules or general graph cycles. Chest sink may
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
        for &d in destinations{h.push(Hopper{inventory:Scanned::new()?,cooldown:0,powered:false,dst:d});}
        for _ in 0..chests{c.push(Scanned::new()?);}
        Ok(Self{now,hoppers:h,chests:c,schedule:S::default()})
    }
    pub fn now(&self)->u64{self.now}
    pub fn hopper_count(&self)->usize{self.hoppers.len()}
    pub fn chest_count(&self)->usize{self.chests.len()}
    pub fn hopper(&self,i:usize)->Option<HopperState>{self.hoppers.get(i).map(|h|HopperState{slots:*h.inventory.slots(),cooldown:h.cooldown,powered:h.powered})}
    pub fn chest(&self,i:usize)->Option<[Option<Stack>;27]>{self.chests.get(i).map(|c|*c.slots())}
    /// Explicit external fixture insertion, outside conserving tick transfer.
    pub fn insert_hopper(&mut self,i:usize,id:ItemId,amount:u32)->Result<(),Error>{
        let h=self.hoppers.get_mut(i).ok_or(Error::NodeBounds)?;
        h.inventory.insert_exact(id,amount)?;
        self.schedule.mark(i,h.cooldown!=0||!h.powered);Ok(())
    }
    pub fn insert_chest(&mut self,i:usize,id:ItemId,amount:u32)->Result<(),Error>{
        self.chests.get_mut(i).ok_or(Error::NodeBounds)?.insert_exact(id,amount)?;Ok(())
    }
    pub fn extract_chest(&mut self,i:usize,id:ItemId,amount:u32)->Result<(),Error>{
        self.chests.get_mut(i).ok_or(Error::NodeBounds)?.extract_exact(id,amount)?;Ok(())
    }
    /// Synthetic external direct power state gate, idempotent, no time
    /// advance or transfer. Unsupported arbitrary redstone is not modeled.
    pub fn set_powered(&mut self,i:usize,powered:bool)->Result<(),Error>{
        let h=self.hoppers.get_mut(i).ok_or(Error::NodeBounds)?;
        h.powered=powered;self.schedule.mark(i,h.cooldown!=0||(!powered&&h.inventory.first_occupied().is_some()));Ok(())
    }
    pub fn active_bits(&self)->u64{self.schedule.bits()}
    pub fn total(&self,id:ItemId)->u32{
        self.hoppers.iter().map(|h|h.inventory.total(id)).sum::<u32>()+self.chests.iter().map(|c|c.total(id)).sum::<u32>()
    }
    /// Transfer attempt on deterministic first occupied slot. Unsupported
    /// destination/slots cannot exist after validation; blocked destination
    /// leaves both inventories unchanged and source stays active. If a hopper
    /// was empty and receives one item, assign receiver cooldown=8; because
    /// edges are forward, receiver can execute this same model tick. Incoming
    /// push while powered is an explicit synthetic rule, not measured vanilla.
    fn visit(&mut self,i:usize)->(bool,Option<(usize,bool)>,bool){
        let(left,right)=self.hoppers.split_at_mut(i+1);let h=&mut left[i];
        h.cooldown=h.cooldown.saturating_sub(1);
        if h.cooldown!=0{return (false,None,true)}
        if h.powered{return (false,None,false)}
        let Some(slot)=h.inventory.first_occupied() else{return (false,None,false)};
        let item=h.inventory.slot(slot).expect("validated slot").expect("occupied slot").item();
        let (result,receiver)=match h.dst{
            Destination::Chest(j)=>(h.inventory.transfer_exact(&mut self.chests[usize::from(j)],slot,item,1),None),
            Destination::Hopper(j)=>{
                let j=usize::from(j);let dst=&mut right[j-i-1];
                let empty=dst.inventory.first_occupied().is_none();
                let r=h.inventory.transfer_exact(&mut dst.inventory,slot,item,1);
                if r.is_ok()&&empty{dst.cooldown=COOLDOWN;}
                (r,Some((j,dst.cooldown!=0||!dst.powered)))
            }
        };
        match result{
            Ok(())=>{h.cooldown=COOLDOWN;(true,receiver,true)},
            Err(IE::Full)=>(false,None,true),
            Err(_)=>unreachable!("validated internal transfer"),
        }
    }
    /// Executes exactly one authoritative model tick, including empty
    /// network. Active policy skips cooldown-zero no-ops (powered or empty), visits
    /// all state-changing nodes in the identical ascending order as FullScan, and
    /// recalculates newly receiving downstream activity during the same tick.
    pub fn tick(&mut self)->Result<TickStats,Error>{
        let next=self.now.checked_add(1).ok_or(Error::TickOverflow)?;
        let mut stats=TickStats::default();
        if S::ACTIVE {
            let mut pending=self.schedule.bits();
            while pending!=0{
                let i=pending.trailing_zeros() as usize;pending&=pending-1;stats.visited+=1;
                let (transferred,dst,still_active)=self.visit(i);stats.transferred+=u8::from(transferred);
                self.schedule.mark(i,still_active);
                if let Some((j,active))=dst{self.schedule.mark(j,active);let bit=1u64<<j;if active{pending|=bit}else{pending&=!bit;}}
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
    use super::*;use crate::{network::{FullScan,ActiveSet},powered::Powered};
    fn count(slots:&[Option<Stack>])->u32{slots.iter().flatten().map(|s|u32::from(s.count())).sum()}
    fn equivalent(a:&PoweredNetwork<FullScan>,b:&PoweredNetwork<ActiveSet>){
        assert_eq!(a.now(),b.now());assert_eq!(a.hopper_count(),b.hopper_count());assert_eq!(a.chest_count(),b.chest_count());
        let mut mask=0;
        for i in 0..a.hopper_count(){
            let h=a.hopper(i).unwrap();assert_eq!(Some(h),b.hopper(i));
            if h.cooldown!=0||(!h.powered&&h.slots.iter().any(Option::is_some)){mask|=1u64<<i;}
        }
        for i in 0..a.chest_count(){assert_eq!(a.chest(i),b.chest(i));}assert_eq!(mask,b.active_bits());
    }
    #[test]fn exact_single_actual_model_parity(){
        // The separate single-hopper model was compared against actual
        // official live observations. These are the same controls/steps,
        // not an additional actual server test.
        let mut a=Powered::<true>::new(91);let mut b=PoweredNetwork::<ActiveSet>::new(91,&[Destination::Chest(0)],1).unwrap();
        a.insert_four().unwrap();b.insert_hopper(0,ItemId::Stone,4).unwrap();
        for t in 1..=52{
            if t==2{a.set_powered(true).unwrap();b.set_powered(0,true).unwrap();}
            if t==12{a.set_powered(false).unwrap();b.set_powered(0,false).unwrap();}
            let want=a.tick().unwrap();let got=b.tick().unwrap();
            assert_eq!(got.visited,u8::from(want));
            let state=a.observe();let h=b.hopper(0).unwrap();
            assert_eq!((state.time,state.powered,state.cooldown,state.hopper,state.chest),(b.now(),h.powered,h.cooldown,h.slots,b.chest(0).unwrap()));
        }
    }
    #[test]fn locked_receivers_remain_idle_after_cd_expires(){
        let d=[Destination::Hopper(1),Destination::Chest(0)];
        let mut n=PoweredNetwork::<ActiveSet>::new(0,&d,1).unwrap();
        n.set_powered(1,true).unwrap();n.insert_hopper(0,ItemId::Stone,4).unwrap();
        assert_eq!(n.active_bits(),1);
        assert_eq!(n.tick().unwrap().visited,2);assert_eq!(n.hopper(1).unwrap().cooldown,7);
        for _ in 0..7{n.tick().unwrap();}
        assert_eq!(n.hopper(1).unwrap().cooldown,0);assert_eq!(n.active_bits(),1);
        // Incoming push into a nonempty powered zero-CD receiver changes
        // inventory through the sender only, receiver body is still idle.
        assert_eq!(n.tick().unwrap().visited,1);assert_eq!(count(&n.hopper(1).unwrap().slots),2);
        assert_eq!(n.active_bits(),1);
        for _ in 0..50{n.tick().unwrap();}
        assert_eq!(n.active_bits(),0);assert_eq!(count(&n.hopper(1).unwrap().slots),4);
        n.set_powered(1,false).unwrap();assert_eq!(n.active_bits(),2);
        assert_eq!(n.tick().unwrap().transferred,1);
        assert_eq!(count(&n.chest(0).unwrap()),1);assert_eq!(n.total(ItemId::Stone),4);
    }
    #[test]fn randomized_scalar_path_oracle(){
        // Independent scalar stone-only path simulation. For homogeneous
        // slots total capacity is exact; compare count, cooldown, active
        // mask, transfer totals, time and full inventory parity.
        use Destination::*;
        let d=(0..64).map(|i|if i%4==3{Chest(i/4)}else{Hopper(i+1)}).collect::<Vec<_>>();
        let(mut a,mut b)=(PoweredNetwork::<FullScan>::new(3,&d,16).unwrap(),PoweredNetwork::<ActiveSet>::new(3,&d,16).unwrap());
        let(mut h,mut c,mut cd,mut lock)=([0u32;64],[0u32;16],[0u8;64],[false;64]);
        let mut rng=0x61e7af534d01583u64;
        for t in 0..30000{
            rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;
            let j=(rng as usize)%64;let k=j/4;let n=1+(rng>>19)as u32%100;
            match t%5{
                0=>{let yes=h[j]+n<=320;let x=a.insert_hopper(j,ItemId::Stone,n);let y=b.insert_hopper(j,ItemId::Stone,n);
                    assert_eq!(x,y);assert_eq!(x.is_ok(),yes);if yes{h[j]+=n;}},
                1=>{lock[j]=!lock[j];a.set_powered(j,lock[j]).unwrap();b.set_powered(j,lock[j]).unwrap();},
                2=>{let yes=c[k]+n<=1728;let x=a.insert_chest(k,ItemId::Stone,n);let y=b.insert_chest(k,ItemId::Stone,n);assert_eq!(x,y);assert_eq!(x.is_ok(),yes);if yes{c[k]+=n;}},
                3=>{let yes=c[k]>=n;let x=a.extract_chest(k,ItemId::Stone,n);let y=b.extract_chest(k,ItemId::Stone,n);assert_eq!(x,y);assert_eq!(x.is_ok(),yes);if yes{c[k]-=n;}},
                _=>{},
            }
            equivalent(&a,&b);
            let before=h.iter().sum::<u32>()+c.iter().sum::<u32>();
            let(mut visited,mut tx)=(0u8,0u8);
            for i in 0..64{
                if cd[i]>0||(!lock[i]&&h[i]>0){visited+=1;}
                cd[i]=cd[i].saturating_sub(1);
                if lock[i]||cd[i]!=0||h[i]==0{continue}
                if i%4==3{let k=i/4;if c[k]==1728{continue}c[k]+=1;}
                else {if h[i+1]==320{continue}if h[i+1]==0{cd[i+1]=8;}h[i+1]+=1;}
                h[i]-=1;cd[i]=8;tx+=1;
            }
            let x=a.tick().unwrap();let y=b.tick().unwrap();assert_eq!(x.transferred,tx);assert_eq!(y.transferred,tx);assert_eq!(y.visited,visited);
            equivalent(&a,&b);assert_eq!(a.now(),4+t as u64);
            for i in 0..64{let state=a.hopper(i).unwrap();assert_eq!((count(&state.slots),state.cooldown,state.powered),(h[i],cd[i],lock[i]));}
            for (i,&v) in c.iter().enumerate(){assert_eq!(count(&a.chest(i).unwrap()),v);}
            assert_eq!(a.total(ItemId::Stone),before);
        }
    }
    #[test]fn mixed_item_power_and_full_parity(){
        use Destination::*;
        let d=(0..64).map(|i|if i%2==1{Chest(i/2)}else{Hopper(i+1)}).collect::<Vec<_>>();
        let(mut a,mut b)=(PoweredNetwork::<FullScan>::new(11,&d,32).unwrap(),PoweredNetwork::<ActiveSet>::new(11,&d,32).unwrap());
        let ids=[ItemId::Stone,ItemId::Dirt,ItemId::Test16,ItemId::Test1];
        let mut rng=0xc61da092153d4a1u64;
        for t in 0..12_000{
            rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;
            let j=(rng as usize)%64;let k=j/2;let n=1+(rng>>31)as u32%100;let id=ids[(rng>>7)as usize%4];
            let r=match t%6{
                0=>(a.insert_hopper(j,id,n),b.insert_hopper(j,id,n)),
                1=>(a.set_powered(j,rng&64!=0),b.set_powered(j,rng&64!=0)),
                2=>(a.insert_chest(k,id,n),b.insert_chest(k,id,n)),
                3=>(a.extract_chest(k,id,n),b.extract_chest(k,id,n)),
                _=>(Ok(()),Ok(())),
            };
            assert_eq!(r.0,r.1);equivalent(&a,&b);
            let before=ids.map(|id|a.total(id));
            let x=a.tick().unwrap();let y=b.tick().unwrap();assert_eq!(x.transferred,y.transferred);assert!(y.visited<=x.visited);
            equivalent(&a,&b);assert_eq!(before,ids.map(|id|a.total(id)));
        }
    }
    #[test]fn unknown_node_overflow_and_topology_atomic(){
        use Destination::*;
        let mut n=PoweredNetwork::<ActiveSet>::new(u64::MAX,&[Chest(0)],1).unwrap();let before=n.hopper(0);
        assert_eq!(n.set_powered(1,true),Err(Error::NodeBounds));assert_eq!(n.tick(),Err(Error::TickOverflow));assert_eq!(n.hopper(0),before);
        assert!(matches!(PoweredNetwork::<ActiveSet>::new(0,&[Hopper(0)],1),Err(Error::Topology)));
        assert!(matches!(PoweredNetwork::<ActiveSet>::new(0,&[Chest(0),Chest(0)],1),Err(Error::Topology)));
    }
}
