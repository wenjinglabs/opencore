// SPDX-License-Identifier: Apache-2.0
#[path="layout.rs"]mod layout;
use layout::*;
fn rnd(r:&mut u64)->u64{*r^=*r<<13;*r^=*r>>7;*r^=*r<<17;*r}
fn hr(p:i32,v:i32,ground:bool)->(i32,i32){
 let product=v as i64*(if ground{224}else{250});
 let reduced=if product>=0{product/256}else{-((-product)/256)};
 let result=p as i64+reduced;
 if result< -1_000_000{(-1_000_000,0)}else if result>1_000_000{(1_000_000,0)}else{(result as i32,reduced as i32)}
}
fn oracle(mut e:Entity)->Entity{
 let grounded=e.grounded!=0;
 (e.x,e.vx)=hr(e.x,e.vx,grounded);(e.z,e.vz)=hr(e.z,e.vz,grounded);
 if grounded {e.vy=0;}
 else{
  let v=(e.vy as i64-8).max(-2048);let y=e.y as i64+v;
  (e.y,e.vy,e.grounded)=if y<=0{(0,0,1)}else if y>1_000_000{(1_000_000,0,0)}else{(y as i32,v as i32,0)};
 }
 if e.age!=u32::MAX{e.age+=1;}e
}
fn make(seed:&mut u64,i:usize)->Entity{
 let point=|seed:&mut u64|match rnd(seed)%7{0=>-1_000_000,1=>1_000_000,2=>-999_999,3=>999_999,_=>(rnd(seed)%2_000_001)as i32-1_000_000};
 let speed=|seed:&mut u64|match rnd(seed)%5{0=>-2048,1=>2048,_=>(rnd(seed)%4097)as i32-2048};
 let grounded=i%4==0;
 Entity{x:point(seed),y:if grounded{0}else{match i%6{0=>0,1=>1,2=>999_999,3=>1_000_000,_=>(rnd(seed)%1_000_001)as i32}},
 z:point(seed),vx:speed(seed),vy:if grounded{0}else{speed(seed)},vz:speed(seed),
 age:if i%7==0{u32::MAX-(i%64)as u32}else{rnd(seed)as u32},grounded:u8::from(grounded),
 cold:Cold{id:i as u32,owner:rnd(seed)as u32,kind:rnd(seed)as u16,variant:rnd(seed)as u16,flags:rnd(seed)as u32,tag:rnd(seed)}}
}
fn main(){
 let mut r=0xf73591c93u64;let mut total=0usize;
 for n in [0,1,17,64,257,4096,131072]{
   let base:Vec<_>=(0..n).map(|i|make(&mut r,i)).collect();let mut refdata=base.clone();
   let mut a=AoS::from_entities(&base).unwrap();let mut b=SoA::from_entities(&base).unwrap();let mut c=SoA::from_entities(&base).unwrap();
   for _ in 0..48{
     for e in &mut refdata{*e=oracle(*e);}
     a.step();b.step_fused();c.step_split();
     assert_eq!(a.entities(),&refdata);for (i,&e) in refdata.iter().enumerate(){assert_eq!(b.entity(i),Some(e));assert_eq!(c.entity(i),Some(e));assert_eq!(e.cold,base[i].cold);}
     assert_eq!(b.entity(n),None);assert_eq!(c.entity(usize::MAX),None);total+=n;
   }
   let ba=AoS::from_entities(&base).unwrap();let bs=SoA::from_entities(&base).unwrap();let old=(a.capacity_bytes(),b.capacity_bytes(),c.capacity_bytes());
   a.reset(&ba).unwrap();b.reset(&bs).unwrap();c.reset(&bs).unwrap();
   assert_eq!(a.entities(),&base);for (i,&e)in base.iter().enumerate(){assert_eq!(b.entity(i),Some(e));assert_eq!(c.entity(i),Some(e));}
   assert_eq!(old,(a.capacity_bytes(),b.capacity_bytes(),c.capacity_bytes()));
 }
 let one=make(&mut r,1);for mode in 0..8{
   let mut e=one;match mode{0=>e.x=i32::MIN,1=>e.y=-1,2=>e.z=1_000_001,3=>e.vx=2049,4=>e.vy=-2049,5=>e.vz=i32::MAX,6=>e.grounded=2,_=>{e.grounded=1;e.y=1;}}
   assert!(AoS::from_entities(&[e]).is_err());assert!(SoA::from_entities(&[e]).is_err());
 }
 let mut a=AoS::from_entities(&[one]).unwrap();let b=AoS::from_entities(&[]).unwrap();
 assert!(a.reset(&b).is_err());assert_eq!(a.entities(),&[one]);
 let mut c=SoA::from_entities(&[one]).unwrap();let d=SoA::from_entities(&[]).unwrap();
 assert!(c.reset(&d).is_err());assert_eq!(c.entity(0),Some(one));
 println!("PASS {total} independent exact full entity step checks for AoS/SoA fused/split, fixed integer bounds/drag/age/cold metadata, reset and malformed inputs");
}
