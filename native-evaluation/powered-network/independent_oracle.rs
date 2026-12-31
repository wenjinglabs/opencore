#![allow(dead_code)]
#[path="../inventory-reference/inventory.rs"]mod inventory;
#[path="../machine-network/network.rs"]mod network;
use inventory::{ItemId,Error as IE};
#[path="powered_network.rs"]mod powered_network;
use powered_network::PoweredNetwork as Network;
use network::{Destination as D,FullScan,ActiveSet,Error};
type Slot=Option<(ItemId,u8)>;
const ITEM:[ItemId;4]=[ItemId::Stone,ItemId::Dirt,ItemId::Test16,ItemId::Test1];
fn rng(x:&mut u64)->u64{*x^=*x<<13;*x^=*x>>7;*x^=*x<<17;*x}
fn insert(v:&mut[Slot],item:ItemId,mut n:u32)->Result<(),Error>{
 if n==0{return Err(Error::Inventory(IE::ZeroAmount))}
 let room:u32=v.iter().map(|s|match s{None=>u32::from(item.limit()),Some((i,c)) if *i==item=>u32::from(item.limit()-c),_=>0}).sum();
 if n>room{return Err(Error::Inventory(IE::Full))}
 for s in v.iter_mut(){if let Some((id,c))=s{if *id==item{let q=n.min(u32::from(item.limit()-*c));*c+=q as u8;n-=q}}}
 for s in v.iter_mut(){if n>0 && s.is_none(){let q=n.min(u32::from(item.limit()));*s=Some((item,q as u8));n-=q}}
 assert_eq!(n,0);Ok(())
}
fn extract(v:&mut[Slot],item:ItemId,mut n:u32)->Result<(),Error>{
 if n==0{return Err(Error::Inventory(IE::ZeroAmount))}
 let total:u32=v.iter().filter_map(|x|x.filter(|i|i.0==item)).map(|s|u32::from(s.1)).sum();
 if n>total{return Err(Error::Inventory(IE::Insufficient))}
 for s in v.iter_mut(){if let Some((id,c))=s{if *id==item{let q=n.min(u32::from(*c));*c-=q as u8;n-=q;if *c==0{*s=None}}}}
 assert_eq!(n,0);Ok(())
}
fn check<S:network::Schedule>(n:&Network<S>,h:&[[Slot;5]],c:&[[Slot;27]],cd:&[u8],lock:&[bool],t:u64){
 assert_eq!(n.now(),t);assert_eq!(n.hopper_count(),h.len());assert_eq!(n.chest_count(),c.len());
 for i in 0..h.len(){let g=n.hopper(i).unwrap();assert_eq!(g.cooldown,cd[i]);assert_eq!(g.powered,lock[i]);assert_eq!(g.slots.map(|s|s.map(|x|(x.item(),x.count()))),h[i]);}
 if S::ACTIVE{assert_eq!(n.active_bits(),(0..h.len()).filter(|&i|cd[i]>0||(!lock[i]&&h[i].iter().any(Option::is_some))).fold(0u64,|x,i|x|(1<<i)));}
 for i in 0..c.len(){assert_eq!(n.chest(i).unwrap().map(|s|s.map(|x|(x.item(),x.count()))),c[i]);}
}
fn main(){
 let mut r=0x2167ac91de136b_u64;let mut ticks=0;let mut transfers=0u64;let mut reject=0;
 for round in 0..48{
  let n=if round%4==0{64}else{1+(rng(&mut r)%64)as usize};let p=if round%4==0{1}else{1+(rng(&mut r)%n as u64)as usize};
  let grp:Vec<usize>=(0..n).map(|i|if i<p{i}else{(rng(&mut r)%p as u64)as usize}).collect();
  let d=(0..n).map(|i|match(i+1..n).find(|&j|grp[j]==grp[i]){Some(j)=>D::Hopper(j as u8),None=>D::Chest(grp[i]as u8)}).collect::<Vec<_>>();
  let mut scan=Network::<FullScan>::new(100,&d,p).unwrap();let mut active=Network::<ActiveSet>::new(100,&d,p).unwrap();
  let mut h=vec![[None;5];n];let mut c=vec![[None;27];p];let mut cd=vec![0u8;n];let mut lock=vec![false;n];
  for t in 0..3500u64{
   let i=(rng(&mut r)%n as u64)as usize;let k=(rng(&mut r)%p as u64)as usize;let item=ITEM[(rng(&mut r)%4)as usize];let amount=if t%71==0{u32::MAX}else{(rng(&mut r)%90)as u32};
   match rng(&mut r)%8{
    0|1=>{let e=insert(&mut h[i],item,amount);assert_eq!(scan.insert_hopper(i,item,amount),e);assert_eq!(active.insert_hopper(i,item,amount),e);reject+=usize::from(e.is_err());},
    2=>{let e=insert(&mut c[k],item,amount);assert_eq!(scan.insert_chest(k,item,amount),e);assert_eq!(active.insert_chest(k,item,amount),e);reject+=usize::from(e.is_err());},
    3=>{let e=extract(&mut c[k],item,amount);assert_eq!(scan.extract_chest(k,item,amount),e);assert_eq!(active.extract_chest(k,item,amount),e);reject+=usize::from(e.is_err());},
    4|5=>{let v=rng(&mut r)%3!=0;lock[i]=v;assert_eq!(scan.set_powered(i,v),Ok(()));assert_eq!(active.set_powered(i,v),Ok(()));},
    _=>{}
   }
   check(&scan,&h,&c,&cd,&lock,100+t);check(&active,&h,&c,&cd,&lock,100+t);
   let mut visited=0;let mut moved=0;
   for i in 0..n{
    if cd[i]==0 && (lock[i]||h[i].iter().all(Option::is_none)){continue}
    visited+=1;cd[i]=cd[i].saturating_sub(1);if cd[i]!=0||lock[i]{continue}
    let Some(k)=h[i].iter().position(Option::is_some) else{continue};let(item,count)=h[i][k].unwrap();
    let ok=match d[i]{
     D::Chest(j)=>insert(&mut c[j as usize],item,1).is_ok(),
     D::Hopper(j)=>{let j=j as usize;let empty=h[j].iter().all(Option::is_none);let ok=insert(&mut h[j],item,1).is_ok();if empty&&ok{cd[j]=8}ok}
    };
    if ok{h[i][k]=if count==1{None}else{Some((item,count-1))};cd[i]=8;moved+=1}
   }
   let sa=scan.tick().unwrap();let ac=active.tick().unwrap();
   assert_eq!(sa.visited,n as u8);assert_eq!(ac.visited,visited);assert_eq!(sa.transferred,moved);assert_eq!(ac.transferred,moved);
   transfers+=u64::from(moved);ticks+=1;
   check(&scan,&h,&c,&cd,&lock,101+t);check(&active,&h,&c,&cd,&lock,101+t);
  }
 }
 for (d,c) in [(vec![],1),(vec![D::Hopper(0)],1),(vec![D::Chest(1)],1),(vec![D::Chest(0),D::Chest(0)],1),(vec![D::Hopper(2),D::Hopper(2),D::Chest(0)],1),(vec![D::Chest(0);65],65),(vec![D::Chest(0)],65)]{
  assert!(matches!(Network::<ActiveSet>::new(0,&d,c),Err(Error::Topology)));
 }
 let mut n=Network::<ActiveSet>::new(u64::MAX-1,&[D::Chest(0)],1).unwrap();n.insert_hopper(0,ItemId::Stone,1).unwrap();n.tick().unwrap();let h=n.hopper(0);let c=n.chest(0);assert_eq!(n.tick(),Err(Error::TickOverflow));assert_eq!(n.hopper(0),h);assert_eq!(n.chest(0),c);
 println!("PASS {ticks} independent authoritative powered graph ticks, {transfers} transfers, {reject} exact external rejections, 48 arbitrary disjoint path topologies incl 12 long 64-hop chains, exact active visited counts/slots/cooldowns and overflow atomicity");
}
