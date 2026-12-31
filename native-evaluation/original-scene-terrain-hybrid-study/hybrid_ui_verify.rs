// SPDX-License-Identifier: Apache-2.0
//! Untimed exact UI-default production registry and open snapshot proof.
//! Timed UI-open initial payload tag digest is zero/weak, not the oracle.
#![allow(dead_code)]
include!("hybrid_modules.rs");
fn main(){
 let r=registry(false);let p=[19.2,14.001,28.];
 let a=original_a::OriginalSession::new(&r,41,center!(original_a,[0,0,0]),p,PAYLOAD).unwrap();let aw=owner::take_terrain_wire_capture();
 let b=original_b::OriginalSession::new(&r,41,center!(original_b,[0,0,0]),p,PAYLOAD).unwrap();let bw=owner::take_terrain_wire_capture();
 let c=original_d::OriginalSession::new(&r,41,center!(original_d,[0,0,0]),p,PAYLOAD).unwrap();let cw=owner::take_terrain_wire_capture();
 assert_eq!(aw,bw);assert_eq!(aw,cw);assert_eq!(aw.len(),18);
 let sa=snapshot!(original_a,a);let sb=snapshot!(original_b,b);let sc=snapshot!(original_d,c);
 assert_eq!(sa,sb);assert_eq!(sa,sc);assert_eq!(sa.pose[..3],p.map(f32::to_bits));
 assert_eq!(sa.cells.len(),18);assert!(sa.cells.iter().all(|(_,e,..)|e.payload_tag==0)); // initial tags not a content oracle
 println!("PASS untimed exact UI-default open: production registry, 18 actual canonical wire captures and 73728 full raw cells each; full pose/frame/stamps/budget/counters exact; initial payload tags zero not equality proof");
}
