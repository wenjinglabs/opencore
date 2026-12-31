// SPDX-License-Identifier: Apache-2.0
#[path="inventory.rs"]mod inventory;
use inventory::*;
type RSlot=Option<(u16,u32)>;
const ITEMS:[ItemId;4]=[ItemId::Stone,ItemId::Dirt,ItemId::Test16,ItemId::Test1];
fn rnd(r:&mut u64)->u64{*r^=*r<<13;*r^=*r>>7;*r^=*r<<17;*r}
fn lim(k:u16)->u32{match k{1|2=>64,3=>16,4=>1,_=>panic!()}}
fn map<const N:usize,S:Search>(x:&Inventory<N,S>)->Vec<RSlot>{x.slots().iter().map(|v|v.map(|s|(s.item().raw(),u32::from(s.count())))).collect()}
fn room(s:&[RSlot],k:u16)->u32{s.iter().fold(0,|a,v|a+match v{None=>lim(k),Some((key,n))if *key==k=>lim(k)-n,_=>0})}
fn total(s:&[RSlot],k:u16)->u32{s.iter().fold(0,|a,v|a+match v{Some((key,n))if *key==k=>*n,_=>0})}
fn insert(s:&mut[RSlot],k:u16,n:u32)->Result<(),Error>{
 if n==0{return Err(Error::ZeroAmount)}if room(s,k)<n{return Err(Error::Full)}
 let mut remain=n;for slot in s.iter_mut(){if let Some((key,old))=slot{if *key==k{let d=(lim(k)-*old).min(remain);*old+=d;remain-=d;}}}
 for slot in s.iter_mut(){if remain==0{break}if slot.is_none(){let d=lim(k).min(remain);*slot=Some((k,d));remain-=d;}}
 assert_eq!(remain,0);Ok(())
}
fn extract(s:&mut[RSlot],k:u16,n:u32)->Result<(),Error>{
 if n==0{return Err(Error::ZeroAmount)}if total(s,k)<n{return Err(Error::Insufficient)}
 let mut remain=n;for slot in s.iter_mut(){
  if remain==0{break}if let Some((key,old))=*slot{if key==k{let d=old.min(remain);*slot=if old==d{None}else{Some((k,old-d))};remain-=d;}}
 }assert_eq!(remain,0);Ok(())
}
fn transfer(src:&mut[RSlot],dst:&mut[RSlot],i:usize,k:u16,n:u32)->Result<(),Error>{
 if n==0{return Err(Error::ZeroAmount)}
 let (key,old)=src.get(i).ok_or(Error::SlotBounds)?.ok_or(Error::Insufficient)?;
 if key!=k{return Err(Error::ItemMismatch)}if old<n{return Err(Error::Insufficient)}
 insert(dst,k,n)?;
 src[i]=if old==n{None}else{Some((k,old-n))};Ok(())
}
fn check<const N:usize,S:Search>(x:&Inventory<N,S>,refdata:&[RSlot]){
 assert_eq!(map(x),refdata);assert_eq!(x.occupied_count(),refdata.iter().filter(|p|p.is_some()).count());assert_eq!(x.first_occupied(),refdata.iter().position(|p|p.is_some()));
 for k in ITEMS{assert_eq!(x.room(k),room(refdata,k.raw()));assert_eq!(x.total(k),total(refdata,k.raw()));}
 assert_eq!(x.slot(N),Err(Error::SlotBounds));assert_eq!(x.slot(usize::MAX),Err(Error::SlotBounds));
}
fn run<const N:usize,const M:usize>(seed:&mut u64)->(usize,usize){
 let(mut ascan,mut amask)=(Scanned::<N>::new().unwrap(),BitInventory::<N>::new().unwrap());
 let(mut bscan,mut bmask)=(Scanned::<M>::new().unwrap(),BitInventory::<M>::new().unwrap());
 let mut ar=vec![None;N];let mut br=vec![None;M];let mut rejections=0;
 for step in 0..100000{
   let item=ITEMS[(rnd(seed)%4)as usize];let k=item.raw();
   let n=match step%17{0=>0,1=>u32::MAX,2=>4096,_=>(rnd(seed)%110)as u32};
   let i=if step%19==0{usize::MAX}else{(rnd(seed)%(N+2)as u64)as usize};
   let j=if step%23==0{usize::MAX}else{(rnd(seed)%(M+2)as u64)as usize};
   let before_a=ar.clone();let before_b=br.clone();
   let (e,x,y)=match rnd(seed)%8{
      0=>(insert(&mut ar,k,n),ascan.insert_exact(item,n),amask.insert_exact(item,n)),
      1=>(extract(&mut ar,k,n),ascan.extract_exact(item,n),amask.extract_exact(item,n)),
      2=>(insert(&mut br,k,n),bscan.insert_exact(item,n),bmask.insert_exact(item,n)),
      3=>(extract(&mut br,k,n),bscan.extract_exact(item,n),bmask.extract_exact(item,n)),
      4=>(transfer(&mut ar,&mut br,i,k,n),ascan.transfer_exact(&mut bscan,i,item,n),amask.transfer_exact(&mut bmask,i,item,n)),
      5=>(transfer(&mut br,&mut ar,j,k,n),bscan.transfer_exact(&mut ascan,j,item,n),bmask.transfer_exact(&mut amask,j,item,n)),
      6=>{
        let s=if step%3==0{None}else{Some(Stack::new(item,1+(rnd(seed)%lim(k)as u64)as u32).unwrap())};
        let e=if i<N{ar[i]=s.map(|x|(k,x.count()as u32));Ok(())}else{Err(Error::SlotBounds)};
        (e,ascan.replace_slot(i,s),amask.replace_slot(i,s))
      },
      _=>{
        let s=if step%3==0{None}else{Some(Stack::new(item,1+(rnd(seed)%lim(k)as u64)as u32).unwrap())};
        let e=if j<M{br[j]=s.map(|x|(k,x.count()as u32));Ok(())}else{Err(Error::SlotBounds)};
        (e,bscan.replace_slot(j,s),bmask.replace_slot(j,s))
      }
   };
   assert_eq!(x,e);assert_eq!(y,e);
   if e.is_err(){assert_eq!(ar,before_a);assert_eq!(br,before_b);rejections+=1;}
   check(&ascan,&ar);check(&amask,&ar);check(&bscan,&br);check(&bmask,&br);
 }
 (100000,rejections)
}
fn main(){
 let mut r=0x917354fca33;let mut total=0;let mut rejected=0;
 for (n,e) in [run::<1,64>(&mut r),run::<5,27>(&mut r),run::<64,64>(&mut r),run::<27,1>(&mut r)]{total+=n;rejected+=e;}
 for raw in 0..=u16::MAX{assert_eq!(ItemId::from_raw(raw).is_some(),(1..=4).contains(&raw));}
 for item in ITEMS{for n in [0,lim(item.raw())+1,u32::MAX]{assert_eq!(Stack::new(item,n),Err(Error::InvalidStack));}assert_eq!(Stack::new(item,lim(item.raw())).unwrap().count()as u32,lim(item.raw()));}
 assert!(Inventory::<0,Scan>::new().is_err());assert!(Inventory::<65,Masked>::new().is_err());
 println!("PASS {total} independent dual-inventory transactions, {rejected} no-change rejects, exact slot order/search/mask/counts, all u16 item IDs");
}
