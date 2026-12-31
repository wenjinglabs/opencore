// SPDX-License-Identifier: Apache-2.0
//! Actual immutable NMOD + NRECIPE registry and aggregate Inventory only.
//! Reads the bounded exact observed slot projection from verified fixture.
//! One occupied source cell -> one unit per craft, not the whole stack.
//! Neither registry nor aggregate Inventory claims Crafter slot scheduling.
#![forbid(unsafe_code)]
use native_mod_recipes::{assemble,register,fingerprint_hex,IndexPolicy,MatchPath,Input,Inventory,Pack,Stack,Error};
use std::{env,fs,io::{self,Read},collections::BTreeMap};
const ITEMS:[&str;6]=["paper","stick","flint","string","copper","redstone"];
fn name(code:usize)->&'static str{ITEMS[code]}
fn stack(p:&Pack,code:usize,count:u8)->Stack{assert!(count>0&&count<=64);Stack{item:p.item_by_name(&format!("bridge_demo:{}",name(code))).unwrap(),count}}
fn canonical(v:&[Option<(usize,u8)>])->[u16;6]{let mut t=[0;6];for &(i,c)in v.iter().flatten(){t[i]+=u16::from(c)}t}
fn counts(p:&Pack,inv:&Inventory)->[u16;6]{let mut t=[0;6];for i in 0..inv.len(){if let Some(s)=inv.get_slot(p,i).unwrap(){let k=(0..6).find(|&k|stack(p,k,1).item==s.item).expect("authored item");t[k]+=u16::from(s.count)}}t}
fn parse_slots(s:&str,n:usize)->Vec<Option<(usize,u8)>>{
 let out:Vec<_>=s.split(',').map(|v|if v=="-"{None}else{let(a,b)=v.split_once(':').expect("exact slot");let code:usize=a.parse().unwrap();let c:u8=b.parse().unwrap();assert!(code<6&&c>0&&c<=64&&a==code.to_string()&&b==c.to_string());Some((code,c))}).collect();
 assert_eq!(out.len(),n);out
}
fn read_fixture(path:&str)->String{
 let mut file=fs::File::open(path).expect("fixture file");
 let meta=file.metadata().expect("fixture metadata");assert!(meta.is_file()&&meta.len()>0&&meta.len()<=65536);
 let mut s=String::new();(&mut file).take(65537).read_to_string(&mut s).unwrap();assert_eq!(s.len()as u64,meta.len());s
}
fn main(){
 let a:Vec<_>=env::args().collect();assert_eq!(a.len(),3);
 let ptext=read_fixture(&a[1]);let recipe=read_fixture(&a[2]);
 let p=assemble(&[&ptext]).unwrap();let reg=register(&p,&[&recipe],IndexPolicy::Indexed).unwrap();assert_eq!(reg.len(),11);
 assert_eq!(fingerprint_hex(p.fingerprint()),"9c6e4f69485e08d99cab5dd58e9c3af75e7c8a9688575ff2fc52149f49b01e8c");
 assert_eq!(fingerprint_hex(reg.fingerprint()),"97e0a21495af1fa35e90656266e289d60e99a3cd4c9c5a43b3e11136d9771f6f");
 let mut text=String::new();io::stdin().take(4097).read_to_string(&mut text).unwrap();assert!(text.len()<=4096);
 let expected=BTreeMap::from([
  ("normal",([(0,0),(1,1),(4,0)].as_slice(),Some((2,2u8)))),
  ("mirror_shift",([(4,1),(5,0),(7,0)].as_slice(),Some((2,2u8)))),
  ("missing",([(0,0),(1,1)].as_slice(),None)),
  ("shapeless",([(0,3),(4,4),(8,3)].as_slice(),Some((5,1u8)))),
 ]);
 let mut seen=std::collections::BTreeSet::new();let mut commits=0;let mut rejects=0;
 for line in text.lines(){
  let fields:Vec<_>=line.split('\t').collect();assert_eq!(fields.len(),4);let label=fields[0];let &(layout,result)=expected.get(label).expect("authored case");assert!(seen.insert(label));
  // All three columns are actual before, final input, final output slots
  // from independently verified frozen/closed official server observations.
  let before=parse_slots(fields[1],9);let after=parse_slots(fields[2],9);let output=parse_slots(fields[3],27);
  let mut authored=vec![None;9];for &(i,k)in layout{authored[i]=Some((k,2))}assert_eq!(before,authored);
  let mut expected_after=authored.clone();let mut expected_out=vec![None;27];
  if let Some((code,c))=result{for s in expected_after.iter_mut().flatten(){s.1-=1;}expected_out[0]=Some((code,c));}
  assert_eq!(after,expected_after);assert_eq!(output,expected_out);
  let cells:Vec<_>=before.iter().map(|s|s.map(|(k,_)|stack(&p,k,1))).collect();
  let query=Input::Grid{width:3,cells:&cells};
  let stock=canonical(&before);let mut target=canonical(&after);let out=canonical(&output);for k in 0..6{target[k]+=out[k]}
  for path in [MatchPath::Scan,MatchPath::Indexed]{
   let mut inv=Inventory::new(&p,9).unwrap();for (i,c)in stock.into_iter().enumerate(){if c!=0{inv.insert(&p,stack(&p,i,1).item,c).unwrap();}}
   assert_eq!(counts(&p,&inv),stock);let prior=inv.clone();let revision=inv.revision();
   let matched=reg.match_input(query,path).unwrap();let crafted=reg.craft(&mut inv,query,path);
   if let Some((code,c))=result{
    let hit=matched.unwrap();assert_eq!((hit.output,hit.output_count,hit.consumed),(stack(&p,code,1).item,c,layout.len()as u16));
    let x=crafted.unwrap();assert_eq!((x.output,x.count,x.consumed),(stack(&p,code,1).item,c,layout.len()as u16));
    assert_eq!(counts(&p,&inv),target);assert_eq!(inv.revision(),revision+1);assert_ne!(inv,prior);commits+=1;
   }else{
    assert!(matched.is_none());assert!(matches!(crafted,Err(Error::NoRecipe)));assert_eq!(inv,prior);assert_eq!(inv.revision(),revision);assert_eq!(counts(&p,&inv),target);rejects+=1;
   }
   // Native registry matches the one-craft layout; slot-wise decrement
   // above is an explicit observation oracle, not an Inventory algorithm.
   println!("{label},{path:?},one_craft_units={},output={},consumed={},aggregate_exact=true,slot_observation_exact=true",layout.len(),result.map_or(0,|(_,c)|c),if result.is_some(){layout.len()}else{0});
  }
 }
 assert_eq!(seen.len(),4);assert_eq!(commits,6);assert_eq!(rejects,2);
 println!("PASS actual registry 8 scan/index transaction paths, 6 exact commits and 2 atomic NoRecipe refusals; 4 observed slot projections, no native Crafter scheduler claim");
}
