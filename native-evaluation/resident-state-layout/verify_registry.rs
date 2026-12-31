// SPDX-License-Identifier: Apache-2.0
//! Actual independent canonical/fingerprint/extension oracle, both source
//! copies (owner and Pack registry) with exact bounded generic semantics.
use crate::{owner::codec::registry as o,manifest::registry as p,digest::Sha256};
fn fp(builtins:&[String],extensions:&[String])->[u8;32]{
 let mut h=Sha256::new();h.update(b"OpenCore-state-registry-v2\0");
 h.update(&((builtins.len()+extensions.len())as u32).to_le_bytes());
 for (id,s)in builtins.iter().enumerate().map(|(i,s)|(i as u16,s)).chain(extensions.iter().enumerate().map(|(i,s)|(256+i as u16,s))){
  h.update(&id.to_le_bytes());h.update(&(s.len()as u16).to_le_bytes());h.update(s.as_bytes());
 }h.finish()
}
fn extension(n:usize)->Vec<String>{(0..n).map(|i|format!("authored:block_{i:04}\ta=x\tz=y")).collect()}
#[test]fn full_builtins_custom_aliases_and_fingerprint(){
 let builtins:Vec<_>=(0..115).map(|i|o::decode_builtin(i).unwrap().canonical()).collect();
 assert_eq!(builtins,(0..115).map(|i|p::decode_builtin(i).unwrap().canonical()).collect::<Vec<_>>());
 assert_eq!(builtins.iter().map(String::len).sum::<usize>(),6133);
 let mut checks=0;
 for n in [0,1,8,64,4096] {
  let ext=extension(n);let aliases:Vec<_>=(0..n).rev().map(|i|format!("authored:block_{i:04}\tz=y\ta=x")).collect();
  let lines:Vec<&str>=aliases.iter().map(String::as_str).collect();
  let ro=o::Registry::new(&lines).unwrap();let rp=p::Registry::new(&lines).unwrap();assert_eq!(ro.fingerprint(),fp(&builtins,&ext));assert_eq!(ro.fingerprint(),rp.fingerprint());assert_eq!(ro.len(),n+115);assert_eq!(rp.len(),n+115);
  for raw in 0..=u16::MAX{
   let expected=if raw<115{Some(builtins[raw as usize].as_str())}else if raw>=256{ext.get(raw as usize-256).map(String::as_str)}else{None};
   let a=ro.from_raw(raw).and_then(|id|ro.canonical(id));let b=rp.from_raw(raw).and_then(|id|rp.canonical(id));
   assert_eq!(a,expected);assert_eq!(b,expected);
   if let Some(s)=expected{assert_eq!(ro.parse_line(s).unwrap().raw(),raw);assert_eq!(rp.parse_line(s).unwrap().raw(),raw)}
   checks+=2;
  }
  if n>0{assert_eq!(ro.parse_line("authored:block_0000\tz=y\ta=x").unwrap().raw(),256);assert_eq!(rp.parse_line("authored:block_0000\tz=y\ta=x").unwrap().raw(),256)}
  assert_eq!(o::Registry::new(&ext.iter().map(String::as_str).collect::<Vec<_>>()).unwrap().fingerprint(),ro.fingerprint());
  assert_eq!(p::Registry::new(&ext.iter().map(String::as_str).collect::<Vec<_>>()).unwrap().fingerprint(),rp.fingerprint());
 }
 println!("PASS {checks} exhaustive all-u16 owner and pack registry lookups, every accepted canonical roundtrip, original 115 exact dynamically generated builtin strings, independent sorted length-delimited fingerprint with 0/1/8/64/4096 extension declarations");
}
#[test]fn invalid_manifest_state_and_alias_refusals(){
 // These are API &strs. Invalid UTF-8 is refused before a Registry can
 // receive it; no impossible invalid Rust str is fabricated.
 assert!(std::str::from_utf8(std::hint::black_box(&[0xff,0xfe])).is_err());
 let bad=["","no_namespace","Bad:x","a:","a:猫","a:x\tkey=猫","a:x\tz=1\tz=2","a:x\t=1","a:x\tkey=\n","a:x\tkey=1\r","minecraft:stone"];
 for &s in &bad{assert!(o::Registry::new(&[s]).is_err());assert!(p::Registry::new(&[s]).is_err())}
 let dup=["a:x\tz=2\ta=1","a:x\ta=1\tz=2"];
 assert!(matches!(o::Registry::new(&dup),Err(o::Error::Duplicate)));assert!(matches!(p::Registry::new(&dup),Err(p::Error::Duplicate)));
 let ext=extension(4097);let lines:Vec<_>=ext.iter().map(String::as_str).collect();
 assert!(matches!(o::Registry::new(&lines),Err(o::Error::ManifestLimit)));assert!(matches!(p::Registry::new(&lines),Err(p::Error::ManifestLimit)));
 let ro=o::Registry::new(&["orig:block\ta=1\tz=2"]).unwrap();let rp=p::Registry::new(&["orig:block\ta=1\tz=2"]).unwrap();
 for s in ["minecraft:water\tlevel=01","minecraft:water\tlevel=8","minecraft:water","minecraft:redstone_lamp\tlit=TRUE","minecraft:redstone_lamp\tlit=true\textra=1","orig:block\ta=1","orig:block\ta=2\tz=1","unknown:block","orig:猫"]{
  assert!(ro.parse_line(s).is_err());assert!(rp.parse_line(s).is_err());
 }
 let a=ro.parse_line("orig:block\tz=2\ta=1").unwrap();let b=rp.parse_line("orig:block\tz=2\ta=1").unwrap();assert_eq!(ro.canonical(a),rp.canonical(b));assert_eq!(ro.canonical(a),Some("orig:block\ta=1\tz=2"));
 let r2=o::Registry::new(&["orig:block\ta=1\tz=3"]).unwrap();assert_ne!(ro.fingerprint(),r2.fingerprint());
 let rp2=p::Registry::new(&["orig:block\ta=1\tz=3"]).unwrap();assert_eq!(r2.fingerprint(),rp2.fingerprint());
 println!("PASS malformed declaration/ASCII/UTF8 boundary/duplicate/order/manifest cap/builtin property/unknown state/foreign identity guards");
}
