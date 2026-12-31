// SPDX-License-Identifier: Apache-2.0
//! Directed exact metadata/complete decoder comparison, including deep CRC-
//! repaired malformed wires and allocation refusal. Synthetic data only.
use crate::{alloc,delta::{self,Delta,Identity,Limits},manifest::{self,Pack},crafting::{Inventory,Stack},owner::{Registry,HOT_CELLS},pair::{self,Policy},pair_filesdir,filesdir,generator};
use std::{fs::{self,File,DirBuilder},path::PathBuf,os::unix::fs::{DirBuilderExt,PermissionsExt},sync::atomic::{AtomicUsize,Ordering::Relaxed}};
const WORLD:[u8;16]=*b"wire-validate-v1";const SEED:i32=41;
static NEXT:AtomicUsize=AtomicUsize::new(1);
struct Temp(PathBuf);
impl Temp{fn new()->Self{let q=std::env::temp_dir().join(format!("wire-validator-test-{}-{}",std::process::id(),NEXT.fetch_add(1,Relaxed)));
 DirBuilder::new().mode(0o771).create(&q).unwrap();fs::set_permissions(&q,fs::Permissions::from_mode(0o771)).unwrap();Self(q)}
 fn fd(&self)->File{File::open(&self.0).unwrap()}}
impl Drop for Temp{fn drop(&mut self){fs::remove_dir_all(&self.0).unwrap();}}
fn reg()->Registry{let mut a=crate::adapter::ORIGINAL.to_vec();a.push(crate::materials::UNSUPPORTED);Registry::new(&a).unwrap()}
fn pack()->Pack{manifest::assemble(&[include_str!("native-mod-manifest/samples/native-demo.nmod")]).unwrap()}
fn inventory(p:&Pack)->Inventory{let mut a=[None;8];a[0]=Some(Stack{item:p.item_by_name("native_demo:slate_chunk").unwrap(),count:8});Inventory::from_slots(p,&a).unwrap()}
fn delta(id:Identity,l:Limits,n:usize)->Delta{
 let mut d=Delta::new(id,l).unwrap();
 for i in 0..n{let k=delta::Key{x:-1_875_000+(i/HOT_CELLS)as i32,y:-64+i as i32%128,z:1_875_000,cell:(i%HOT_CELLS)as u16};
 let b=generator::base(id,k);assert!(d.edit(d.revision(),k,b,(b+1)%8,&generator::base).unwrap());}d
}
fn crc(b:&[u8])->u32{let mut c=!0u32;for &v in b{c^=u32::from(v);for _ in 0..8{c=(c>>1)^(0xedb88320&0u32.wrapping_sub(c&1))}}!c}
fn repair(b:&mut[u8]){let n=b.len();let c=crc(&b[..n-4]);b[n-4..].copy_from_slice(&c.to_le_bytes())}
fn r(x:&mut u32)->u32{*x^=*x<<13;*x^=*x>>17;*x^=*x<<5;*x}
fn swd(r:&Registry,t:&Temp,l:Limits)->crate::store::DeltaStore<fn(Identity,delta::Key)->u8>{
 filesdir::open_app_files_dir(t.fd(),generator::identity(r,SEED,WORLD).unwrap(),l,generator::base as fn(Identity,delta::Key)->u8).unwrap()
}
fn nwp<'a>(r:&Registry,p:&'a Pack,t:&Temp,l:Limits)->crate::pair_store::PairStore<'a>{pair_filesdir::open_app_files_dir(t.fd(),p,r,SEED,WORLD,l).unwrap()}
fn exact_s(s:&crate::store::DeltaStore<fn(Identity,delta::Key)->u8>,b:&[u8],id:Identity,l:Limits)->bool{
 let a=s.validation_probe(b).map(|v|(v.identity,v.revision,v.entries));
 let z=Delta::decode(b,id,l,&generator::base).map(|d|(d.identity(),d.revision(),d.entries().len()));
 assert_eq!(a,z);a.is_ok()
}
fn exact_p(s:&crate::pair_store::PairStore<'_>,p:&Pack,r:&Registry,l:Limits,b:&[u8])->bool{
 // Existing full decoder validation includes exact canonical policy, both
 // inner formats, stock slot semantics, generated base and decode budget.
 let a=s.validation_probe(b);let z=pair::validate(p,r,SEED,WORLD,l,b);assert_eq!(a,z);a.is_ok()
}
#[test]fn exact_full_validator_error_parity(){
 let reg=reg();let p=pack();let id=generator::identity(&reg,SEED,WORLD).unwrap();let l=generator::limits(delta::MAX_ENTRIES).unwrap();let t=Temp::new();let s=swd(&reg,&t,l);let q=nwp(&reg,&p,&t,l);
 let policy=Policy::new(&p,&reg).unwrap();let inv=inventory(&p);let mut cases=0;let mut valid=0;let mut seed=0x1828_7aa1;
 for n in [0,1,2,7,64,511,4096,16384]{
  let d=delta(id,l,n);let sw=d.encode(&generator::base).unwrap();let np=pair::encode(&p,&policy,d.revision(),&d,&inv).unwrap().0;
  assert!(exact_s(&s,&sw,id,l));assert!(exact_p(&q,&p,&reg,l,&np));cases+=2;valid+=2;
  // Complete field coverage of small wires, narrow directed last-entry
  // changes on large: a repaired CRC must not bypass deep checks.
  let indices:Vec<usize>=if n<=64{(0..sw.len()).collect()}else{
   (0..104).chain((sw.len()-20)..sw.len()).collect()
  };
  for i in indices{let mut b=sw.clone();b[i]^=1;
   if i<sw.len()-4{repair(&mut b)}valid+=usize::from(exact_s(&s,&b,id,l));cases+=1;}
  let indices:Vec<usize>=if n<=7{(0..np.len()).collect()}else{
   (0..212).chain(212+sw.len()-20..212+sw.len()).chain(212+sw.len()..np.len()).collect()
  };
  for i in indices{let mut b=np.clone();b[i]^=1;
   // Repair only existing component checksum at original exact offsets
   // plus outer checksum, leaving changed record shape/length checks live.
   if (212..212+sw.len()-4).contains(&i){repair(&mut b[212..212+sw.len()]);}
   let inv_start=212+sw.len()+16;let inv_end=np.len()-4;
   if (inv_start..inv_end-4).contains(&i){repair(&mut b[inv_start..inv_end]);}
   if i<np.len()-4{repair(&mut b)}
   valid+=usize::from(exact_p(&q,&p,&reg,l,&b));cases+=1;
  }
  for i in 0..64{let mut a=sw.clone();let j=r(&mut seed)as usize%a.len();a[j]^=(r(&mut seed)as u8)|1;
   if i%2==0{repair(&mut a)}valid+=usize::from(exact_s(&s,&a,id,l));cases+=1;
   let mut b=np.clone();let j=r(&mut seed)as usize%b.len();b[j]^=(r(&mut seed)as u8)|1;
   if i%2==0{repair(&mut b)}valid+=usize::from(exact_p(&q,&p,&reg,l,&b));cases+=1;
  }
  for cut in [0,1,107,108,sw.len().saturating_sub(1)]{if cut<=sw.len(){valid+=usize::from(exact_s(&s,&sw[..cut],id,l));cases+=1}}
  for cut in [0,1,383,384,np.len().saturating_sub(1)]{if cut<=np.len(){valid+=usize::from(exact_p(&q,&p,&reg,l,&np[..cut]));cases+=1}}
  let mut bad=sw.clone();bad.extend_from_slice(&[0]);assert!(!exact_s(&s,&bad,id,l));cases+=1;
  let mut bad=np.clone();bad.extend_from_slice(&[0]);assert!(!exact_p(&q,&p,&reg,l,&bad));cases+=1;
 }
 assert!(cases>5000);println!("PASS {cases} exact SWD2/NWP2 metadata vs full decoder (accepted {valid}), deep repaired CRC, exact limit and signed extremes");
}
#[test]fn logical_budget_and_materialization_failure(){
 let reg=reg();let p=pack();let id=generator::identity(&reg,SEED,WORLD).unwrap();let l=generator::limits(delta::MAX_ENTRIES).unwrap();
 let d=delta(id,l,2048);let w=d.encode(&generator::base).unwrap();let pw=pair::encode(&p,&Policy::new(&p,&reg).unwrap(),d.revision(),&d,&inventory(&p)).unwrap().0;
 let bytes=d.entries().len()*size_of::<delta::Entry>();let low=Limits{entries:2048,peak_backing:w.len()+bytes-1};let ok=Limits{entries:2048,peak_backing:w.len()+bytes};
 for ll in [low,ok,Limits{entries:2047,peak_backing:2_000_000}]{
  let t=Temp::new();let s=swd(&reg,&t,ll);assert_eq!(exact_s(&s,&w,id,ll),ll==ok);
 }
 let t=Temp::new();let s=swd(&reg,&t,l);let q=nwp(&reg,&p,&t,l);
 // Only the specific unnecessary requested backing size fails. Full
 // materialization must still report Allocation, preserving actual reopen
 // fail-closed behavior. No disk writes attempted at all by these probes.
 alloc::fail_exact(bytes);let a=s.validation_probe(&w);let b=q.validation_probe(&pw);
 let full=Delta::decode(&w,id,l,&generator::base).err();let pair_full=pair::validate(&p,&reg,SEED,WORLD,l,&pw).err();alloc::fail_exact(0);
 assert_eq!(full,Some(delta::Error::Allocation));assert_eq!(pair_full,Some(pair::Error::Delta(delta::Error::Allocation)));
 if cfg!(wire_validation_candidate){assert!(a.is_ok()&&b.is_ok())}else{assert_eq!(a.err(),Some(delta::Error::Allocation));assert_eq!(b.err(),Some(pair::Error::Delta(delta::Error::Allocation)))}
 println!("PASS exact logical decoded backing limit and simulated {}B reserve failure: metadata {} allocation; full decode still refuses",bytes,if cfg!(wire_validation_candidate){"avoids"}else{"requires"});
}
