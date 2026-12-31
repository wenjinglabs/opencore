// SPDX-License-Identifier: Apache-2.0
// Independent synthetic review: exact public bridge, never a real disk receipt.
include!("modules.rs");
use section_play::{Session,Frame,MoveMode,Error,ORIGINAL};
use owner::{Key,Limits,Registry,HOT_BYTES,codec::MAX_BYTES,CELLS};
use std::collections::BTreeMap;
fn rng(r:&mut u64)->u64{*r^=*r<<13;*r^=*r>>7;*r^=*r<<17;*r}
fn base(seed:i32,k:delta::Key)->u8{
 let i=k.cell as i32;let x=k.x*16+i%16;let y=i/256;let z=k.z*16+i/16%16;
 fn h(seed:i32,x:i32,z:i32)->u32{let mut a=seed as u32^(x as u32).wrapping_mul(0x9e3779b1)^(z as u32).wrapping_mul(0x85ebca77);a^=a>>16;a=a.wrapping_mul(0x7feb352d);a^=a>>15;a=a.wrapping_mul(0x846ca68b);a^=a>>16;a}
 if y==0{return 1+(h(seed,x.div_euclid(4),z.div_euclid(4))%6)as u8;}
 let l=(x.rem_euclid(16),z.rem_euclid(16));if (l.0==2||l.0==7||l.0==13)&&(l.1==2||l.1==7||l.1==13)&&l!=(7,7){let n=(h(seed,x,z)%4+1)as i32;if y<n{return 5;}if y==n{return 6+(h(seed^0x1753,x,z)&1)as u8;}}0
}
fn crc(b:&[u8])->u32{let mut r=!0;for &x in b{for j in 0..8{let bit=(r^(x>>j)as u32)&1;r>>=1;if bit==1{r^=0xedb88320}}}!r}
fn wire(id:delta::Identity,rev:u64,m:&BTreeMap<delta::Key,u8>)->Vec<u8>{let mut b=b"SWD1\x01\x00\x00\x00".to_vec();b.extend(id.seed.to_le_bytes());b.extend(id.generator);b.extend(id.registry);b.extend(id.world);b.extend(rev.to_le_bytes());b.extend((m.len()as u32).to_le_bytes());for(k,v)in m{b.extend(k.x.to_le_bytes());b.extend(k.z.to_le_bytes());b.extend(k.cell.to_le_bytes());b.push(base(id.seed,*k));b.push(*v);}b.extend(crc(&b).to_le_bytes());b}
fn limit(r:u8)->Limits{let n=(2*r as usize+1).pow(2);Limits{max_owned_payloads:2*n+1,max_owned_payload_bytes:2*n*HOT_BYTES+MAX_BYTES}}
fn pose(s:&Session<'_,true>)->[u32;6]{let(p,y,q,v)=s.pose();[p[0],p[1],p[2],y,q,v].map(f32::to_bits)}
fn compare(s:&Session<'_,true>,m:&BTreeMap<delta::Key,u8>,reg:&Registry,rev:u64)->usize{
 assert_eq!(s.delta_revision(),rev);assert_eq!(s.delta_entries(),m.iter().map(|(k,v)|delta::Entry{key:*k,base:base(s.delta_identity().seed,*k),value:*v}).collect::<Vec<_>>());
 let mut n=0;let c=s.frame().center();let d=s.frame().radius()as i32;
 for x in c.x-d..=c.x+d{for z in c.z-d..=c.z+d{let key=Key{x,z};let raw=s.view(key).unwrap();let local=s.materialize(key).unwrap();
  for i in 0..CELLS{let k=delta::Key{x,z,cell:i as u16};let expect=m.get(&k).copied().unwrap_or_else(||base(s.delta_identity().seed,k));assert_eq!(reg.canonical(reg.from_raw(raw.cells[i]).unwrap()),Some(ORIGINAL[expect as usize]));assert_eq!(local[i],expect);n+=1;}
 }}
 s.verify_resident().unwrap();n
}
fn main(){
 let reg=Registry::new(&ORIGINAL).unwrap();let mut rand=0x916c39c28ec4f1a7;
 let mut edits=0;let mut misses=0;let mut rejects=0;let mut cells=0;let mut saves=0;let mut moves=0;
 for i in 0..10u8{
  let seed=match i%4{0=>i32::MIN,1=>i32::MAX,_=>1983*(i as i32)};
  let center=Key{x:-1,z:if i%2==0{-1}else{1}};let f=Frame::new(center,1,0).unwrap();
  let ds=generator::saveable_limits(if i==0{0}else if i==1{3}else{2048}).unwrap();
  let mut s=Session::<true>::create(&reg,f,limit(1),ds,seed,[i+1;16],[8.5,1.01,8.5]).unwrap();
  let id=s.delta_identity();let mut m=BTreeMap::new();let mut rev=1;let mut save_rev=1;
  assert_eq!(s.saved_revision(),1);
  // Exact tiny negative angle case, successful/nohit/refusal pose bits.
  s.movement(0.,0.,0.,-f32::from_bits(1),1.3,false).unwrap();assert_eq!(s.pose().1.to_bits(),std::f32::consts::TAU.to_bits());
  for j in 0..350{
   if j%31==0 {
    cells+=compare(&s,&m,&reg,rev);
    let plan=s.prepare_save(rev).unwrap();let expect=wire(id,rev,&m);assert_eq!(plan.bytes(),expect);
    let mut bad=expect.clone();bad[0]^=1;
    assert_eq!(s.acknowledge_synthetic_readback(&plan,&bad),Err(Error::SaveReceipt));assert_eq!(s.saved_revision(),save_rev);
    assert!(s.can_close().is_err()||save_rev==rev);
    s.acknowledge_synthetic_readback(&plan,&expect).unwrap();save_rev=rev;assert_eq!(s.saved_revision(),rev);saves+=1;
    let old=s.frame().center();let p=if j%62==0{Key{x:if j%124==0{1_874_999}else{-1_874_999},z:if j%124==0{-1_874_999}else{1_874_999}}}else{center};
    s.move_window(p,MoveMode::Teleport([8.5,1.01,8.5])).unwrap();assert_eq!(s.frame().center(),p);moves+=1;
    // Reopen from independently authored exact SWD on same generated window, then compare.
    let n=Session::<true>::open_checked_readback(&reg,s.frame(),limit(1),ds,id,&expect,[8.5,1.01,8.5]).unwrap();
    cells+=compare(&n,&m,&reg,rev);assert_eq!(n.saved_revision(),rev);
    // foreign owner sealed plan cannot clear or alter.
    let mut other=n;assert_eq!(other.acknowledge_synthetic_readback(&plan,&expect),Err(Error::SaveReceipt));let _=old;
   }
   let p=pose(&s);let before=s.delta_revision();let k=1+(rng(&mut rand)%7)as i32;s.select(k).unwrap();assert_eq!(pose(&s),p);assert_eq!(s.delta_revision(),before);
   let action=if rng(&mut rand)%3==0{2}else{1};
   let result=s.edit_ray(if j%37==0{rev-1}else{rev},action);
   assert_eq!(pose(&s),p);
   match result{
    Ok(Some(r))=>{assert_eq!(r.delta_revision,rev+1);assert_eq!(r.key.x,r.owner_stamp.key.x);assert_eq!(r.key.z,r.owner_stamp.key.z);let prior=m.get(&r.key).copied().unwrap_or_else(||base(seed,r.key));assert_eq!(prior,r.before);assert_ne!(r.before,r.after);if action==1{assert_eq!(r.after,0);assert_ne!(r.before,0);}else{assert_eq!(r.before,0);assert_eq!(r.after,k as u8);}if r.after==base(seed,r.key){m.remove(&r.key);}else{m.insert(r.key,r.after);}rev+=1;edits+=1;assert_eq!(s.entry(r.owner_stamp.key).unwrap().stamp,r.owner_stamp);assert!(s.entry(r.owner_stamp.key).unwrap().dirty);}
    Ok(None)=>{assert_eq!(s.delta_revision(),rev);misses+=1;}
    Err(_)=>{assert_eq!(s.delta_revision(),rev);rejects+=1;}
   }
   if save_rev!=rev {let old=s.frame();assert_eq!(s.move_window(center,MoveMode::Teleport([8.5,1.01,8.5])),Err(Error::Dirty));assert_eq!(s.frame(),old);assert_eq!(pose(&s),p);}
   // Real controller movement separate, random small look and normalized controls.
   s.movement(0.025,((rng(&mut rand)%3)as i32-1)as f32*0.3,((rng(&mut rand)%3)as i32-1)as f32*0.4,((rng(&mut rand)%21)as i32-10)as f32*0.035,((rng(&mut rand)%21)as i32-10)as f32*0.035,false).unwrap();assert!(s.clear_body());
  }
  cells+=compare(&s,&m,&reg,rev);
 }
 println!("PASS independent actual SWD Owner bridge {edits} edits, {misses} ray misses, {rejects} rejected, {saves} synthetic exact save acknowledgements, {moves} signed/far shifts, {cells} exact independent generated+delta materialized resident cells and wire across reopened owner, action-only pose invariance");
}
