#![allow(dead_code)]
#[path="../inventory-reference/inventory.rs"]mod inventory;
#[path="powered.rs"]mod powered;
use powered::{Powered,Error};
use inventory::ItemId;
fn verify<const A:bool>(a:&Powered<A>,t:u64,h:u8,c:u8,cd:u8,p:bool){
 let s=a.observe();assert_eq!(s.time,t);assert_eq!(s.powered,p);assert_eq!(s.cooldown,cd);
 assert_eq!(s.hopper[0].map(|s|(s.item(),s.count())),if h>0{Some((ItemId::Stone,h))}else{None});
 assert_eq!(s.chest[0].map(|s|(s.item(),s.count())),if c>0{Some((ItemId::Stone,c))}else{None});assert!(s.hopper[1..].iter().all(Option::is_none)&&s.chest[1..].iter().all(Option::is_none));
 if A{assert_eq!(a.active(),cd>0||(!p&&h>0));}
}
fn main(){
 let(mut ticks,mut toggles,mut skips)=(0usize,0usize,0usize);
 for mask in 0u32..65536{
  let mut a=Powered::<false>::new(90);let mut b=Powered::<true>::new(90);
  assert_eq!(a.tick(),Err(Error::BeforeInsertion));assert_eq!(b.set_powered(true),Err(Error::BeforeInsertion));
  a.insert_four().unwrap();b.insert_four().unwrap();let(mut h,mut c,mut cd,mut lock)=(4u8,0u8,0u8,false);
  for t in 0..64u64{
   let want=t<16&&(mask&(1<<t))!=0;
   if lock!=want{a.set_powered(want).unwrap();b.set_powered(want).unwrap();lock=want;toggles+=1}
   else{assert_eq!(b.set_powered(want),Err(Error::RedundantPower));}
   verify(&a,90+t,h,c,cd,lock);verify(&b,90+t,h,c,cd,lock);
   let visits=cd!=0||(!lock&&h>0);assert_eq!(a.tick(),Ok(true));assert_eq!(b.tick(),Ok(visits));if !visits{skips+=1}
   cd=cd.saturating_sub(1);if !lock&&h>0&&cd==0{h-=1;c+=1;cd=8}
   verify(&a,91+t,h,c,cd,lock);verify(&b,91+t,h,c,cd,lock);ticks+=1;
  }
  assert_eq!((h,c,cd),(0,4,0));
 }
 let mut a=Powered::<true>::new(u64::MAX);a.insert_four().unwrap();let s=a.observe();assert_eq!(a.tick(),Err(Error::TickOverflow));assert_eq!(a.observe(),s);
 println!("PASS {ticks} independent authoritative powered ticks across all 65536 16-bit schedules + settle, {toggles} frozen transitions, {skips} no-op skips; exact state/slots/cooldowns and overflow");
}
