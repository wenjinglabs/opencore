#![allow(dead_code)]
#[path="candidate_codec.rs"]mod cand;
#[path="coherent_baseline.rs"]mod base;
use cand::{ColdSection,CELLS,DecodePath};
const O:[i32;3]=[-30_000_000,-1024,30_000_000];
fn r(x:&mut u64)->u64{*x^=*x<<13;*x^=*x>>7;*x^=*x<<17;*x}
fn check(a:&base::registry::Registry,b:&cand::registry::Registry,raw:&[u16;CELLS])->bool{
 let x=base::ColdSection::encode(a,a.fingerprint(),O,raw);let y=ColdSection::encode(b,b.fingerprint(),O,raw);
 assert_eq!(format!("{:?}",x.as_ref().err()),format!("{:?}",y.as_ref().err()));
 if let(Ok(x),Ok(y))=(x,y){
  assert_eq!(x.bytes(),y.bytes());assert_eq!(x.repeated_byte(),y.repeated_byte());let c=cand::CheckedSection::parse(b,y.bytes()).unwrap();let mut out=[0xffff;CELLS];c.decode_into(b,&mut out,DecodePath::Adaptive).unwrap();assert_eq!(out,*raw);true
 }else{false}
}
fn main(){
 let d:Vec<_>=(0..4096).map(|i|format!("test:block_{i:04}")).collect();let ds:Vec<_>=d.iter().map(String::as_str).collect();
 let a=base::registry::Registry::new(&ds).unwrap();let b=cand::registry::Registry::new(&ds).unwrap();assert_eq!(a.fingerprint(),b.fingerprint());let mut seed=0x123ffaceu64;
 let mut cases=0;let mut rejects=0;
 // Every lane in every possible sixteen-cell block is adversarial in an
 // otherwise coherent section. Equal invalid block, one invalid lane at
 // every position, at every block boundary, no unchecked first lane.
 for i in 0..CELLS{let mut raw=[256;CELLS];raw[i]=65535;assert!(!check(&a,&b,&raw));rejects+=1;}
 for i in 0..CELLS/16{for invalid in [115,255,4352,65535]{let mut raw=[0;CELLS];raw[i*16..(i+1)*16].fill(invalid);assert!(!check(&a,&b,&raw));rejects+=1;}}
 for raw_id in 0..=u16::MAX{let c=[raw_id;CELLS];let expected=b.from_raw(raw_id).is_some();assert_eq!(check(&a,&b,&c),expected);if expected{cases+=1}else{rejects+=1;}}
 for n in [1usize,2,3,4,5,16,17,255,256,257,4096]{for shape in [0usize,1,2,3,4,5,6,7]{for _ in 0..8{
   let mut raw=[0u16;CELLS];for (i,c) in raw.iter_mut().enumerate(){let p=match shape{0=>i%n,1=>(i/16)%n,2=>(i/32)%n,3=>(i/15)%n,4=>if i%16==15{r(&mut seed)as usize%n}else{(i/16)%n},5=>if i%256<16{r(&mut seed)as usize%n}else{i/256%n},6=>if i%32<16{0}else{r(&mut seed)as usize%n},_=>r(&mut seed)as usize%n};*c=256+p as u16};assert!(check(&a,&b,&raw));cases+=1;
 }}}
 println!("PASS exact C/D bytes and decoded cells {cases} valid sections/{} cells, {rejects} exact unknown-code refuses including every16-lane position and all raw IDs",cases*CELLS);
}
