// SPDX-License-Identifier: Apache-2.0
// This source is copied next to the exact prior state-registry-v2 tree.
// No handwritten canonical data, no external source.
#![allow(dead_code)]
#[path="state-registry-v2/registry.rs"]mod registry;
fn main(){
 let r=registry::Registry::builtin_only();assert_eq!(r.len(),115);
 println!("// Generated mechanically from exact pinned decode_builtin(raw).canonical().");println!("const BUILTIN_CANONICAL:[&str;BUILTIN_COUNT as usize]=[");
 for i in 0..registry::BUILTIN_COUNT{
  let s=registry::decode_builtin(i).unwrap().canonical();
  assert!(s.is_ascii());assert_eq!(r.canonical(r.from_raw(i).unwrap()),Some(s.as_str()));assert_eq!(r.parse_line(&s).unwrap().raw(),i);
  println!("    {:?},",s);
 }println!("];");
}
