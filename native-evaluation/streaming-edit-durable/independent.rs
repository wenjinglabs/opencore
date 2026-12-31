// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
#[path="../streaming-playable-host/mesh.rs"]mod mesh;
#[path="../streaming-playable-host/renderer.rs"]mod renderer;
#[path="../streaming-playable-host/reference.rs"]mod reference;
#[path="../voxel-opt/native/render.rs"]mod render;
use durable::{DurableSession,Error,sha256};
use section_play::{Frame,ORIGINAL,MoveMode};
use owner::{Key,Limits,Registry,HOT_BYTES,codec::MAX_BYTES,CELLS};
use std::{collections::BTreeMap,fs::{self,File,DirBuilder},path::{Path,PathBuf},os::unix::fs::{DirBuilderExt,PermissionsExt}};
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
fn compare(s:&DurableSession<'_>,m:&BTreeMap<delta::Key,u8>,reg:&Registry,rev:u64)->usize{
 let game=s.game();assert_eq!(game.delta_revision(),rev);assert_eq!(game.delta_entries(),m.iter().map(|(k,v)|delta::Entry{key:*k,base:base(game.delta_identity().seed,*k),value:*v}).collect::<Vec<_>>());
 let mut n=0;let c=game.frame().center();let r=game.frame().radius()as i32;
 for x in c.x-r..=c.x+r{for z in c.z-r..=c.z+r{let key=Key{x,z};let v=game.view(key).unwrap();for i in 0..CELLS{let k=delta::Key{x,z,cell:i as u16};let expect=m.get(&k).copied().unwrap_or_else(||base(game.delta_identity().seed,k));assert_eq!(reg.canonical(reg.from_raw(v.cells[i]).unwrap()),Some(ORIGINAL[expect as usize]));n+=1;}}}
 game.verify_resident().unwrap();n
}
struct Temp(PathBuf);impl Temp{fn new(i:u8)->Self{let p=std::env::temp_dir().join(format!("durable-independent-{}-{i}",std::process::id()));DirBuilder::new().mode(0o700).create(&p).unwrap();fs::set_permissions(&p,fs::Permissions::from_mode(0o771)).unwrap();Self(p)}fn fd(&self)->File{File::open(&self.0).unwrap()}fn file(&self,name:&str)->PathBuf{self.0.join(filesdir::PRIVATE_CHILD).join("streaming-world-delta-v1").join(name)}}
impl Drop for Temp{fn drop(&mut self){fs::remove_dir_all(&self.0).unwrap();}}
fn main(){
 let reg=Registry::new(&ORIGINAL).unwrap();let mut rand=0xc5f1b248dc729ab3;let mut edits=0;let mut saves=0;let mut cells=0;let mut dirty_ref=0;let mut moves=0;let mut misses=0;
 for i in 0..8u8{
  let t=Temp::new(i);let seed=if i%3==0{i32::MIN}else{i as i32*501};let world=[i+21;16];let center=Key{x:-1,z:-1};let f=Frame::new(center,1,0).unwrap();let ol=limit(1);let dl=generator::saveable_limits(2048).unwrap();
  let mut s=DurableSession::create(t.fd(),&reg,f,ol,dl,seed,world,[8.5,1.01,8.5]).unwrap();
  let id=s.game().delta_identity();let mut m=BTreeMap::new();let mut rev=1;let mut disk_rev=1;let mut disk=wire(id,1,&m);
  assert_eq!(fs::read(t.file("world.swd1")).unwrap(),disk);assert_eq!(s.info().last_verified_digest,sha256(&disk));
  assert!(matches!(DurableSession::open(t.fd(),&reg,f,ol,dl,seed,world,[8.5,1.01,8.5]),Err(Error::Adapter(filesdir::AdapterError::Store(store::Error::Busy)))));
  for j in 0..200{
   s.movement(0.,0.,0.,((rng(&mut rand)%7)as i32-3)as f32*0.12,0.2,false).unwrap();let g=s.info();s.select(1+(rng(&mut rand)%7)as i32).unwrap();
   let action=if rng(&mut rand)%4==0{2}else{1};
   match s.edit_ray(g.live_revision,action).unwrap(){
    Some(r)=>{assert_eq!(r.delta_revision,rev+1);let prev=m.get(&r.key).copied().unwrap_or_else(||base(seed,r.key));assert_eq!(prev,r.before);if r.after==base(seed,r.key){m.remove(&r.key);}else{m.insert(r.key,r.after);}rev+=1;edits+=1;},
    None=>misses+=1,
   }
   assert_eq!(s.info().live_revision,rev);assert_eq!(s.info().saved_revision,disk_rev);
   if disk_rev!=rev{assert!(s.can_close().is_err());assert_eq!(s.move_window(center,MoveMode::Teleport([8.5,1.01,8.5])),Err(Error::Game(section_play::Error::Dirty)));dirty_ref+=1;}
   assert_eq!(fs::read(t.file("world.swd1")).unwrap(),disk);
   if j%13==0{
    let expect=wire(id,rev,&m);let info=s.info();assert_eq!(s.save(rev, [0;32]),Err(Error::Stale));
    let receipt=s.save(rev,info.last_verified_digest).unwrap();assert_eq!(receipt.readback_bytes,expect.len());assert_eq!(receipt.digest,sha256(&expect));assert_eq!(receipt.changed,disk!=expect);assert_eq!(receipt.total_ack_logical_bound,receipt.bridge_bound.total_logical_bound+receipt.prior_capacity+receipt.loaded_capacity-receipt.readback_bytes);
    assert_eq!(fs::read(t.file("world.swd1")).unwrap(),expect);
    if disk!=expect{assert_eq!(fs::read(t.file(".world.swd1.previous")).unwrap(),disk);}
    disk=expect;disk_rev=rev;saves+=1;assert!(s.can_close().is_ok());cells+=compare(&s,&m,&reg,rev);
    let target=if j%26==0{Key{x:1_874_999,z:-1_874_999}}else{center};
    s.move_window(target,MoveMode::Teleport([8.5,1.01,8.5])).unwrap();moves+=1;cells+=compare(&s,&m,&reg,rev);
   }
  }
  let info=s.info();let expected=wire(id,rev,&m);s.save(rev,info.last_verified_digest).unwrap();assert_eq!(fs::read(t.file("world.swd1")).unwrap(),expected);
  let pose=s.game().frame();let lease=s.info().lease;assert!(s.try_close().is_ok());
  let reopened=DurableSession::open(t.fd(),&reg,pose,ol,dl,seed,world,[8.5,1.01,8.5]).unwrap();assert_ne!(reopened.info().lease,lease);assert_eq!(reopened.info().saved_revision,rev);cells+=compare(&reopened,&m,&reg,rev);assert!(reopened.try_close().is_ok());
 }
 // Full-cap exact valid generated SWD canonical wire, actual Store reads
 // capacity MAX+1; no-op durable save, close and reopen all remain legal.
 let t=Temp::new(9);let seed=123;let world=[0x88;16];let id=generator::identity(&reg,seed,world).unwrap();let dl=generator::saveable_limits(delta::MAX_ENTRIES).unwrap();let empty=wire(id,1,&BTreeMap::new());
 let mut m=BTreeMap::new();for i in 0..delta::MAX_ENTRIES{let k=delta::Key{x:100+(i/4096)as i32,z:100,cell:(i%4096)as u16};m.insert(k,(base(seed,k)+1)%8);}
 let full=wire(id,delta::MAX_ENTRIES as u64+1,&m);assert_eq!(full.len(),store::MAX_BYTES);
 let mut st=filesdir::open_app_files_dir(t.fd(),id,dl,generator::base as fn(delta::Identity,delta::Key)->u8).unwrap();st.create(&empty).unwrap();st.update(&empty,&full).unwrap();assert_eq!(st.load().unwrap().bytes.capacity(),store::MAX_BYTES+1);drop(st);
 let f=Frame::new(Key{x:-1,z:-1},1,0).unwrap();let mut s=DurableSession::open(t.fd(),&reg,f,limit(1),dl,seed,world,[8.5,1.01,8.5]).unwrap();let i=s.info();let rr=s.save(i.live_revision,i.last_verified_digest).unwrap();assert!(!rr.changed);assert_eq!(rr.loaded_capacity,store::MAX_BYTES+1);assert_eq!(rr.readback_bytes,store::MAX_BYTES);assert!(s.try_close().is_ok());
 println!("PASS independent actual durable SWD {edits} ray edits/{misses} misses/{dirty_ref} dirty window refusals, {saves} actual fsynced exact CAS saves, {moves} signed/far moves, {cells} exact resident cells per independent model/CRC and 8 actual reopen leases; full16384 MAX+1 capacity actual reopen/no-op/close");
}
