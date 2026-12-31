// SPDX-License-Identifier: Apache-2.0
//! Exact specialized materialization vs original generic Delta oracle,
//! including authored wrong base under alternate generator and output
//! sentinel on every refusal. No actual user data or file mutation.
use crate::{owner::{Key,Registry,HOT_CELLS},delta::{self,Delta,Identity},generator};
fn reg()->Registry{let mut a=crate::adapter::ORIGINAL.to_vec();a.push(crate::materials::UNSUPPORTED);Registry::new(&a).unwrap()}
fn id(r:&Registry,seed:i32)->Identity{generator::identity(r,seed,*b"material-probe01").unwrap()}
fn r(x:&mut u32)->u32{*x^=*x<<13;*x^=*x>>17;*x^=*x<<5;*x}
fn one(d:&Delta,k:Key,ids:&[u16;8],out:&mut[u16;HOT_CELLS])->bool{
 let before=*out;let expected=d.materialize(k.x,k.y,k.z,&generator::base);
 let got=generator::materialized(d,k,ids,out);
 match expected{
  Ok(v)=>{assert_eq!(got,Ok(()));for i in 0..HOT_CELLS{assert_eq!(out[i],ids[v[i]as usize])}true}
  Err(e)=>{assert_eq!(got,Err(e));assert_eq!(*out,before);false}
 }
}
#[test]fn exact_signed_sparse_dense_and_remote(){
 let reg=reg();let l=generator::limits(delta::MAX_ENTRIES).unwrap();let mut rng=0x712cfed2u32;
 let mut tests=0;let mut cells=0;let mut out=[0xaffeu16;HOT_CELLS];
 for seed in [i32::MIN,-1,0,41,2027,i32::MAX]{
  let id=id(&reg,seed);let mut d=Delta::new(id,l).unwrap();
  let fixed=[
   Key{x:-1_875_000,y:-64,z:1_875_000},Key{x:1_875_000,y:63,z:-1_875_000},
   Key{x:-1,y:-2,z:-1},Key{x:-1,y:-1,z:-1},Key{x:0,y:0,z:0},Key{x:99,y:-33,z:98}];
  // Full 4096-entry dense, plus sparse and seams, authored values across
  // ALL8 valid material IDs (generic original materializer semantics).
  for (j,k) in fixed.into_iter().enumerate(){
   for i in (0..HOT_CELLS).step_by(if j==2{1}else{17+j}){
    let key=delta::Key{x:k.x,y:k.y,z:k.z,cell:i as u16};let b=generator::base(id,key);
    assert!(d.edit(d.revision(),key,b,(b+1)%8,&generator::base).unwrap());
   }
  }
  for i in 0..256{
   let k=if i%3==0{fixed[i%fixed.len()]}else{Key{x:((r(&mut rng)%3_750_001)as i32)-1_875_000,y:(r(&mut rng)%128)as i32-64,z:((r(&mut rng)%3_750_001)as i32)-1_875_000}};
   let ids:[u16;8]=std::array::from_fn(|_|r(&mut rng)as u16);
   assert!(one(&d,k,&ids,&mut out));tests+=1;cells+=HOT_CELLS;
   // Explicit exact revert and changed material; retest same full array.
   if i%7==0{let q=delta::Key{x:k.x,y:k.y,z:k.z,cell:(r(&mut rng)%4096)as u16};
    let before=d.get(q,&generator::base).unwrap();let value=generator::base(id,q);
    let _=d.edit(d.revision(),q,before,value,&generator::base).unwrap();
    assert!(one(&d,k,&ids,&mut out));tests+=1;cells+=HOT_CELLS;
   }
  }
  // Same exact actual checked canonical original MCC1 bytes for valid IDs;
  // raw ids arbitrary in tests above, no coercion into canonical codec.
  let ids:[u16;8]=std::array::from_fn(|i|reg.parse_line(crate::adapter::ORIGINAL[i]).unwrap().raw());
  for k in fixed{assert!(one(&d,k,&ids,&mut out));let exp=d.materialize(k.x,k.y,k.z,&generator::base).unwrap().map(|v|ids[v as usize]);
   let encode=|a:&[u16;HOT_CELLS]|crate::owner::codec::ColdSection::encode(&reg,reg.fingerprint(),[k.x*16,k.y*16,k.z*16],a).unwrap();
   assert_eq!(encode(&out).bytes(),encode(&exp).bytes());tests+=1;cells+=HOT_CELLS;
  }
 }
 println!("PASS {tests} complete specialized/generic signed-section outputs/{cells} exact mapped u16 cells including dense/full local, sparse, distant, reverting edits and literal canonical MCC1 byte parity");
}
#[test]fn refusal_order_and_late_base_no_partial_output(){
 let reg=reg();let id=id(&reg,-901);let l=generator::limits(delta::MAX_ENTRIES).unwrap();let k=Key{x:-1,y:-2,z:3};
 let mut out=std::array::from_fn(|i|0xa000^(i as u16));let ids=[1,123,9,65535,5,3,42,23];
 for bad in [Key{x:i32::MIN,..k},Key{x:1_875_001,..k},Key{x:-1_875_001,..k},Key{y:-65,..k},Key{y:64,..k},Key{z:i32::MAX,..k}]{
  let d=Delta::new(id,l).unwrap();assert!(!one(&d,bad,&ids,&mut out));
  let d=Delta::new(Identity{generator:[9;32],..id},l).unwrap();assert_eq!(d.materialize(bad.x,bad.y,bad.z,&generator::base).err(),Some(delta::Error::Bounds));assert!(!one(&d,bad,&ids,&mut out));
 }
 let foreign=Delta::new(Identity{generator:[7;32],..id},l).unwrap();assert_eq!(foreign.materialize(k.x,k.y,k.z,&generator::base).err(),Some(delta::Error::Base));assert!(!one(&foreign,k,&ids,&mut out));
 // A Delta authored under alternate caller-declared generator is accepted
 // by that generic API; original specialization must NOT claim it valid.
 // Valid earlier edits followed by an actual last mismatched base.
 let mut d=Delta::new(id,l).unwrap();
 for j in 0..4095u16{let q=delta::Key{x:k.x,y:k.y,z:k.z,cell:j};let v=generator::base(id,q);d.edit(d.revision(),q,v,(v+1)%8,&generator::base).unwrap();}
 let q=delta::Key{x:k.x,y:k.y,z:k.z,cell:4095};let wrong=(generator::base(id,q)+1)%8;
 let other=|i,key|if key==q{wrong}else{generator::base(i,key)};
 assert!(d.edit(d.revision(),q,wrong,(wrong+1)%8,&other).unwrap());
 assert_eq!(d.materialize(k.x,k.y,k.z,&generator::base).err(),Some(delta::Error::Base));assert!(!one(&d,k,&ids,&mut out));
 // Wrong base in a *different* section does not change the generic API's
 // exact section-local validation scope; no global acceptance shortcut.
 let other_k=Key{x:k.x+1,..k};assert!(one(&d,other_k,&ids,&mut out));
 // Registry/world identity bytes are deliberately not interpreted by this
 // generator-specific pure materialization API (constructor checks them).
 let d=Delta::new(Identity{registry:[6;32],world:[7;16],..id},l).unwrap();assert!(one(&d,k,&ids,&mut out));
 println!("PASS exact signed bounds/foreign generator error precedence, late 4096th wrong-base refusal preserves every prefilled output cell, unrelated section and opaque identity behavior unchanged");
}
