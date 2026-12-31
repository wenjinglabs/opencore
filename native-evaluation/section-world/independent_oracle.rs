// SPDX-License-Identifier: Apache-2.0
#[path="world.rs"]mod world;
use world::*;
use std::collections::{BTreeMap,HashSet};
fn id(v:u8)->StateId{StateId::from_byte(v).unwrap()}
fn rng(r:&mut u64)->u64{*r^=*r<<13;*r^=*r>>7;*r^=*r<<17;*r}
fn crc(bytes:&[u8])->u32{
    // Distinct table-based reflected CRC32 oracle.
    let table:[u32;256]=std::array::from_fn(|i|{let mut x=i as u32;for _ in 0..8{x=if x&1!=0{(x>>1)^0xedb88320}else{x>>1}};x});
    !bytes.iter().fold(!0u32,|v,&b|(v>>8)^table[((v&255)as u8^b)as usize])
}
fn oracle_loc(p:[i32;3])->Option<([i32;3],usize)>{
    let mut o=[0;3];for i in 0..3{
        let raw=p[i]as i64;let aligned=raw&!15;
        if aligned.abs()>30_000_000{return None}
        o[i]=aligned as i32;
    }
    let x=p[0]-o[0];let y=p[1]-o[1];let z=p[2]-o[2];Some((o,(y*256+z*16+x)as usize))
}
fn expected_snapshot(m:&BTreeMap<[i32;3],Box<[u8;SECTION_CELLS]>>)->Vec<u8>{
 let mut b=b"MCSW\x01\x01\0\0".to_vec();b.extend_from_slice(&(m.len()as u32).to_le_bytes());
 for (&o,states) in m{
    for v in o{b.extend_from_slice(&v.to_le_bytes());}
    if states.iter().all(|&s|s==states[0]){b.push(0);b.push(states[0]);}
    else{b.push(1);b.extend_from_slice(states.as_slice());}
 }
 let sum=crc(&b);b.extend_from_slice(&sum.to_le_bytes());b
}
fn compare(w:&SparseWorld,m:&BTreeMap<[i32;3],Box<[u8;SECTION_CELLS]>>)->u64{
 assert_eq!(w.save().unwrap(),expected_snapshot(m));
 let mut total=0;
 for (&o,states) in m{
    let v=w.export_mcsr(o).unwrap();assert_eq!(v.len(),4120);assert_eq!(&v[..8],b"MCSR\x01\x01\0\0");
    for k in 0..3{assert_eq!(&v[8+4*k..12+4*k],&o[k].to_le_bytes());}
    assert_eq!(&v[20..4116],states.as_slice());assert_eq!(&v[4116..],&crc(&v[..4116]).to_le_bytes());
    for (i,&s) in states.iter().enumerate(){
        let p=[o[0]+(i%16)as i32,o[1]+(i/256)as i32,o[2]+((i/16)%16)as i32];
        assert_eq!(w.get(p),Ok(Some(id(s))));total+=1;
    }
 }
 assert_eq!(w.memory().sections,m.len());
 assert_eq!(w.memory().payload_bytes,w.memory().dense_sections*4096);
 assert!(w.memory().peak_payload_bytes>=w.memory().payload_bytes);
 assert!(w.memory().peak_resident_backing_bytes>=w.memory().payload_bytes+w.memory().metadata_capacity_bytes);
 total
}
fn main(){
 let mut r=0x1235ac7891;
 let points=[i32::MIN,i32::MAX,-30_000_017,-30_000_001,-30_000_000,-29_999_999,-17,-16,-15,-1,0,1,15,16,17,29_999_999,30_000_000,30_000_015,30_000_016];
 let mut coords=0;for x in points{for y in points{for z in points{
    let p=[x,y,z];assert_eq!(locate(p).ok(),oracle_loc(p));coords+=1;
 }}}
 for _ in 0..100000{let p=std::array::from_fn(|_|rng(&mut r)as i32);assert_eq!(locate(p).ok(),oracle_loc(p));coords+=1;}
 let section_limit=37;let dense_limit=9;
 let mut w=SparseWorld::with_limits(section_limit,dense_limit).unwrap();
 let mut m=BTreeMap::new();let mut dense=HashSet::new();
 let mut origins=Vec::new();while origins.len()<section_limit{
    let o=std::array::from_fn(|_|match rng(&mut r)%5{0=>-30_000_000,1=>30_000_000,2=>-16,3=>0,_=>16});
    if origins.contains(&o){continue}
    origins.push(o);let v=(rng(&mut r)%72)as u8;
    w.insert_uniform(o,id(v)).unwrap();m.insert(o,Box::new([v;SECTION_CELLS]));
 }
 let baseline=w.save().unwrap();let before=w.revision();
 assert_eq!(w.insert_uniform([32,0,0],id(0)),Err(Error::SectionBudget));assert_eq!(w.save().unwrap(),baseline);assert_eq!(w.revision(),before);
 let mut checks=0;let mut rejects=0;
 for step in 0..70000{
    let o=origins[(rng(&mut r)%origins.len()as u64)as usize];
    let i=rng(&mut r) as usize%SECTION_CELLS;
    let p=[o[0]+(i%16)as i32,o[1]+(i/256)as i32,o[2]+((i/16)%16)as i32];
    let v=(rng(&mut r)%72)as u8;let states=m.get_mut(&o).unwrap();
    let rev=w.revision();let mem=w.memory();
    let wanted=if states[i]==v{Ok(false)}else if !dense.contains(&o)&&dense.len()>=dense_limit{Err(Error::DenseBudget)}
        else{states[i]=v;dense.insert(o);Ok(true)};
    assert_eq!(w.set(p,id(v)),wanted);
    match wanted{Ok(true)=>assert_eq!(w.revision(),rev.wrapping_add(1)),_=>{assert_eq!(w.revision(),rev);assert_eq!(w.memory(),mem);rejects+=usize::from(wanted.is_err());}}
    assert_eq!(w.get(p),Ok(Some(id(states[i]))));
    assert_eq!(w.get([32,0,0]),Ok(None));assert_eq!(w.set([32,0,0],id(0)),Err(Error::Missing));
    if step%7000==6999{
      checks+=compare(&w,&m);
      let bytes=w.save().unwrap();
      let canonical_dense=m.iter().filter(|(_,v)|!v.iter().all(|id|id==&v[0])).map(|(&o,_)|o).collect::<HashSet<_>>();
      dense=canonical_dense;
      let mut fresh=SparseWorld::load(&bytes,section_limit,dense_limit).unwrap();
      assert_eq!(fresh.save().unwrap(),bytes);
      let o=origins[(rng(&mut r)%origins.len()as u64)as usize];
      let old=std::mem::replace(&mut w,fresh);
      assert!(old.get(o).unwrap().is_some());assert!(w.get(o).unwrap().is_some());
      // Explicit cold compaction in one dense section, preserving typed kind.
      if let Some(&target)=dense.iter().next(){
       let chosen=id(((step/7000)%3)as u8); // distinct air, cave, void.
       for i in 0..SECTION_CELLS{
        let p=[target[0]+(i%16)as i32,target[1]+(i/256)as i32,target[2]+((i/16)%16)as i32];
        w.set(p,chosen).unwrap();
       }
       m.get_mut(&target).unwrap().fill(chosen.byte());let ver=w.revision();assert!(w.compact_uniform(target).unwrap());
       assert_eq!(w.revision(),ver);dense.remove(&target);assert_eq!(w.get(target),Ok(Some(chosen)));
      }
    }
 }
 checks+=compare(&w,&m);
 let bytes=w.save().unwrap();
 // Mutate each semantic header field and canonical record tags with valid checksum.
 for idx in [0,4,5,6,7,8,12,24]{
   let mut bad=bytes.clone();bad[idx]=255;let n=bad.len()-4;let c=crc(&bad[..n]);bad[n..].copy_from_slice(&c.to_le_bytes());
   assert!(SparseWorld::load(&bad,section_limit,dense_limit).is_err());
 }
 let mut bad=bytes.clone();bad[25]=255;let n=bad.len()-4;let c=crc(&bad[..n]);bad[n..].copy_from_slice(&c.to_le_bytes());
 assert!(SparseWorld::load(&bad,section_limit,dense_limit).is_err());
 for n in [0,1,8,12,15,16,bytes.len()-4,bytes.len()-1]{assert!(SparseWorld::load(&bytes[..n],section_limit,dense_limit).is_err());}
 assert_eq!(w.save().unwrap(),bytes);
 // Duplicate and out-of-order canonical origins (CRC-valid) must reject.
 let mut two=BTreeMap::new();two.insert([-16,0,0],Box::new([0;SECTION_CELLS]));two.insert([0,0,0],Box::new([1;SECTION_CELLS]));
 let good=expected_snapshot(&two);
 let mut dup=good.clone();let temp=dup[12..24].to_vec();dup[26..38].copy_from_slice(&temp);let n=dup.len()-4;let c=crc(&dup[..n]);dup[n..].copy_from_slice(&c.to_le_bytes());assert!(matches!(SparseWorld::load(&dup,2,0),Err(Error::Order)));
 let mut swap=good.clone();let tmp=swap[12..26].to_vec();let second=swap[26..40].to_vec();swap[12..26].copy_from_slice(&second);swap[26..40].copy_from_slice(&tmp);let n=swap.len()-4;let c=crc(&swap[..n]);swap[n..].copy_from_slice(&c.to_le_bytes());assert!(matches!(SparseWorld::load(&swap,2,0),Err(Error::Order)));
 println!("PASS {coords} independent extreme/signed coordinate cases, {checks} full typed cell checks, {rejects} dense-limit refusals without change; exact independent MCSW/MCSR bytes/CRC");
}
