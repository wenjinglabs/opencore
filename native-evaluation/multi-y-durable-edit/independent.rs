// SPDX-License-Identifier: Apache-2.0
// Independently authored synthetic SWD2 wire/terrain/actual durable oracle.
#[cfg(test)]mod independent_swd2{
 use super::*;use delta::{Delta,Key,Identity,Error};use std::collections::BTreeMap;
 fn reg()->owner::Registry{let mut x=adapter::ORIGINAL.to_vec();x.push(materials::UNSUPPORTED);owner::Registry::new(&x).unwrap()}
 fn terrain(id:Identity,k:Key)->u8{
  let i=k.cell as i32;let coords=[k.x*16+i%16,k.y*16+i/256,k.z*16+(i/16)%16];
  let u=coords[0].rem_euclid(16);let v=coords[1].rem_euclid(32);let w=coords[2].rem_euclid(32);
  let g=(coords[0]as u32).wrapping_mul(0x9e3779b1)^(coords[2]as u32).wrapping_mul(0x85ebca77)^id.seed as u32;
  let steps=w>=10&&w<=14;let h=if steps{13+u/4}else{12+(g%3)as i32};
  if v<h-2{3}else if v<h{2}else if v==h{if steps{4}else{1}}else if !steps&&u==10&&w%8==2&&v<=h+4{7}else if !steps&&u==5&&w==25&&v<=h+3{5}else{0}
 }
 fn crc(a:&[u8])->u32{let mut x=!0u32;for &v in a{x^=u32::from(v);for _ in 0..8{x=if x&1!=0{(x>>1)^0xedb88320}else{x>>1}}}!x}
 fn assert_wire(bytes:&[u8],id:Identity,revision:u64,map:&BTreeMap<Key,u8>){
  let mut expect=b"SWD2\x02\0\0\0".to_vec();expect.extend(id.seed.to_le_bytes());expect.extend(id.generator);expect.extend(id.registry);expect.extend(id.world);expect.extend(revision.to_le_bytes());expect.extend((map.len()as u32).to_le_bytes());
  for (&k,&v)in map{expect.extend(k.x.to_le_bytes());expect.extend(k.y.to_le_bytes());expect.extend(k.z.to_le_bytes());expect.extend(k.cell.to_le_bytes());expect.push(terrain(id,k));expect.push(v)}
  expect.extend(crc(&expect).to_le_bytes());assert_eq!(bytes,expect);
 }
 #[test]fn actual_codec_random_independent(){
  let r=reg();let id=generator::identity(&r,-193721,[0x84;16]).unwrap();let lim=generator::limits(2048).unwrap();
  let sections=[(-1875000,-64,1875000),(-1875000,-63,1875000),(-1,-1,-1),(-1,0,-1),(-1,1,-1),(1875000,62,-1875000),(1875000,63,-1875000)];
  let mut d=Delta::new(id,lim).unwrap();let mut map=BTreeMap::new();let mut rev=1;let mut x=0x42e9fab4u64;let mut ok=0;let mut denied=0;let mut checked=0usize;
  for t in 0..50000{
   x^=x<<13;x^=x>>7;x^=x<<17;let(sx,sy,sz)=sections[(x%7)as usize];let k=Key{x:sx,y:sy,z:sz,cell:((x>>16)%420)as u16};let base=terrain(id,k);assert_eq!(generator::base(id,k),base);
   let now=*map.get(&k).unwrap_or(&base);let v=((x>>24)%8)as u8;
   if t%31==0{let p=d.prepare_edit(rev,k,now,v,&generator::base);if let Ok(p)=p{drop(p)};assert_eq!(d.revision(),rev);assert_eq!(d.get(k,&generator::base).unwrap(),now);}
   else if t%29==0{assert_eq!(d.prepare_edit(rev-1,k,now,v,&generator::base).err(),Some(Error::Stale));denied+=1}
   else if !map.contains_key(&k)&&map.len()==2048&&v!=now{assert_eq!(d.prepare_edit(rev,k,now,v,&generator::base).err(),Some(Error::Budget));denied+=1}
   else{let expect=v!=now;assert_eq!(d.prepare_edit(rev,k,now,v,&generator::base).unwrap().commit(),expect);if expect{rev+=1;ok+=1;if v==base{map.remove(&k);}else{map.insert(k,v);}}}
   assert_eq!(d.revision(),rev);assert_eq!(d.entries().len(),map.len());
   if t%211==0{
    let bytes=d.encode(&generator::base).unwrap();assert_wire(&bytes,id,rev,&map);
    let q=Delta::decode(&bytes,id,lim,&generator::base).unwrap();assert_eq!(q.encode(&generator::base).unwrap(),bytes);
    for &(a,b,c) in &sections{let values=q.materialize(a,b,c,&generator::base).unwrap();for (i,v) in values.into_iter().enumerate(){let k=Key{x:a,y:b,z:c,cell:i as u16};assert_eq!(v,*map.get(&k).unwrap_or(&terrain(id,k)));checked+=1;}}
    if !map.is_empty(){let mut z=bytes.clone();z[108..112].copy_from_slice(&64_i32.to_le_bytes());let n=z.len()-4;let c=crc(&z[..n]);z[n..].copy_from_slice(&c.to_le_bytes());assert_eq!(Delta::decode(&z,id,lim,&generator::base).err(),Some(Error::Bounds));}
   }
  }
  assert_wire(&d.encode(&generator::base).unwrap(),id,rev,&map);println!("independent SWD2 exact {ok} commits/{denied} refusals/50000 attempted edits + aborts, {checked} exact materialized cells and repaired CRC signed Y rejects");
 }
 #[test]fn actual_durable_signed_seam(){
  use std::fs::{self,File,DirBuilder};use std::os::unix::fs::DirBuilderExt;use original::Center;use owner::{BudgetLimits,HOT_BYTES,WIRE_BYTES};
  let root=std::env::temp_dir().join(format!("review-swd2-seam-{}",std::process::id()));DirBuilder::new().mode(0o700).create(&root).unwrap();
  struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}let _c=Cleanup(root.clone());
  let r=reg();let seed=-193721;let world=[0x84;16];let id=generator::identity(&r,seed,world).unwrap();let budget=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
  let center=Center{x:-101,layer:-2,z:99};let feet=[8.2,16.001,12.2];let limits=generator::limits(64).unwrap();
  let mut d=durable::Durable::create(File::open(&root).unwrap(),&r,center,feet,budget,limits,seed,world).unwrap();
  let mut map=BTreeMap::new();let mut cells=0;
  d.look(0.,1.26).unwrap(); // initial pitch -0.24; controller subtracts
  assert!(d.game().pose()[4]< -1.45);
  let info=d.info();let planted=d.edit_ray(info.scene_revision,info.live,1).unwrap().unwrap();assert_eq!(planted.key.y,-2);assert_eq!(planted.key.cell/256,15);assert_eq!(planted.before,terrain(id,planted.key));map.insert(planted.key,planted.after);
  d.teleport_current(d.info().scene_revision,[12.2,17.001,12.2]).unwrap();let info=d.info();let up=d.edit_ray(info.scene_revision,info.live,1).unwrap().unwrap();assert_eq!(up.key.y,-1);assert_eq!(up.key.cell/256,0);assert_eq!(up.before,terrain(id,up.key));map.insert(up.key,up.after);
  let mut check=|d:&durable::Durable<'_>|for k in d.game().frame().keys(){let v=d.game().view(k).unwrap();for i in 0..4096{let p=Key{x:k.x,y:k.y,z:k.z,cell:i as u16};let raw=r.parse_line(adapter::ORIGINAL[*map.get(&p).unwrap_or(&terrain(id,p))as usize]).unwrap().raw();assert_eq!(v.cells[i],raw);cells+=1;}};
  check(&d);assert!(d.begin_teleport(d.info().scene_revision,Center{x:101,layer:62,z:-101},[19.2,14.001,12.2]).is_err());
  let info=d.info();let receipt=d.save(info.live,info.prior_digest).unwrap();assert!(receipt.changed);
  let p=root.join("opencore-swd-private-v2-3d/streaming-world-delta-v2-3d/world.swd2");assert_wire(&fs::read(&p).unwrap(),id,receipt.revision,&map);
  let target=Center{x:101,layer:62,z:-101};let t=d.begin_teleport(d.info().scene_revision,target,[19.2,14.001,12.2]).unwrap();while d.stage_next(t).unwrap(){}d.commit(t).unwrap();check(&d);
  let t=d.begin_teleport(d.info().scene_revision,center,feet).unwrap();while d.stage_next(t).unwrap(){}d.commit(t).unwrap();check(&d);
  assert!(d.close().is_ok());
  let d=durable::Durable::open(File::open(root).unwrap(),&r,center,feet,budget,limits,seed,world).unwrap();check(&d);assert!(d.close().is_ok());
  println!("independent alternate signed X/Z and negative seed actual ray across y−17/−16, dirty move refusal, exact save/far shift/re-entry/reopen {cells} cells");
 }
}
