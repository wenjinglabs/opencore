#![allow(dead_code)]
include!("modules.rs");
#[cfg(test)]mod gates{
 use super::*;use owner::{BudgetedOwner,Shape,Frame,OwnerError,BudgetError,codec::{ColdSection,Error}};
 fn origin(k:Key)->[i32;3]{[k.x*16,k.y*16,k.z*16]}
 fn repair(b:&mut [u8]){let e=b.len()-4;let crc=owner::codec::crc32(&b[..e]);b[e..].copy_from_slice(&crc.to_le_bytes());}
 fn known(r:&Registry,line:&str)->u16{r.parse_line(line).unwrap().raw()}
 fn run(path:ExperimentPath)->Vec<(Key,[u16;HOT_CELLS])>{
  let r=registry(false);let a=known(&r,"opencore:air");let b=known(&r,"opencore:gray_rock");
  let frame=Frame::new(Shape::new(1,2).unwrap(),0,0,0).unwrap();let target=Frame::new(Shape::new(1,2).unwrap(),1,0,0).unwrap();
  let mut o=BudgetedOwner::new_experiment(&r,frame,PAYLOAD,path,|_,x|x.fill(a)).unwrap();let t=o.begin(target).unwrap();let incoming=o.incoming(t).unwrap().to_vec();let k=incoming[0];
  let raw=[b;HOT_CELLS];let good=ColdSection::encode(&r,r.fingerprint(),origin(k),&raw).unwrap();
  let mut bad_crc=good.bytes().to_vec();let e=bad_crc.len()-1;bad_crc[e]^=1;
  let mut bad_unknown=good.bytes().to_vec();bad_unknown[56..58].copy_from_slice(&65535u16.to_le_bytes());repair(&mut bad_unknown);
  let foreign=Registry::new(&["test:foreign"]).unwrap();let fr=[foreign.parse_line("test:foreign").unwrap().raw();HOT_CELLS];let wrong_reg=ColdSection::encode(&foreign,foreign.fingerprint(),origin(k),&fr).unwrap();
  let mut wrong_origin=origin(k);wrong_origin[1]+=16;let wrong_o=ColdSection::encode(&r,r.fingerprint(),wrong_origin,&raw).unwrap();
  let c=known(&r,"opencore:brown_fill");let packed=std::array::from_fn(|i|[a,b,c][i%3]);let packed=ColdSection::encode(&r,r.fingerprint(),origin(k),&packed).unwrap();let mut bad_index=packed.bytes().to_vec();bad_index[56+6]=0xff;repair(&mut bad_index);
  let old_stamp=o.entry(frame.keys().next().unwrap()).unwrap();let budget=o.budget();
  for (wire,err) in [
   (bad_crc.as_slice(),OwnerError::Codec(Error::Checksum)),(bad_unknown.as_slice(),OwnerError::Codec(Error::UnknownCode)),
   (wrong_reg.bytes(),OwnerError::Codec(Error::RegistryMismatch)),(wrong_o.bytes(),OwnerError::Origin),(bad_index.as_slice(),OwnerError::Codec(Error::Index)),
  ]{
   let mut j=o.reserve_job(t,k).unwrap();j.fill_bytes(wire).unwrap();assert_eq!(o.stage(&j),Err(BudgetError::Owner(err)));drop(j);
   assert_eq!(o.owner_memory().staged_payloads,0);assert_eq!(o.entry(old_stamp.key),Some(old_stamp));assert_eq!(o.budget().current_bytes,budget.current_bytes);
  }
  let mut other=BudgetedOwner::new_experiment(&r,frame,PAYLOAD,if path==ExperimentPath::A{ExperimentPath::F}else{ExperimentPath::A},|_,x|x.fill(a)).unwrap();let ot=other.begin(target).unwrap();let mut foreign_job=other.reserve_job(ot,k).unwrap();foreign_job.fill_bytes(good.bytes()).unwrap();assert_eq!(o.stage(&foreign_job),Err(BudgetError::ForeignJob));drop(foreign_job);drop(other);
  for k in incoming{
   let wire=ColdSection::encode(&r,r.fingerprint(),origin(k),&raw).unwrap();
   let mut j=o.reserve_job(t,k).unwrap();j.fill_bytes(wire.bytes()).unwrap();o.stage(&j).unwrap();assert_eq!(o.stage(&j),Err(BudgetError::Owner(OwnerError::Duplicate)));drop(j);
  }
  o.commit(t).unwrap();let mut views=Vec::new();for k in target.keys(){let v=o.view(k).unwrap();assert_eq!(*v.cells,if frame.contains(k){[a;HOT_CELLS]}else{[b;HOT_CELLS]});views.push((k,*v.cells));}
  assert!(o.cancel(t).is_err());views
 }
 #[test]fn actual_raw_ingress_both_scope_strategies_fail_closed_then_commit_exactly(){
  assert_eq!(run(ExperimentPath::A),run(ExperimentPath::F));
 }
}
