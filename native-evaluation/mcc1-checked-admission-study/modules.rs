mod owner;mod adapter;mod controller;mod world;mod mesh3;mod materials{include!("materials.rs");}mod original;
use owner::{Key,Registry,BudgetLimits,HOT_CELLS,HOT_BYTES,WIRE_BYTES,codec::{ColdSection,DecodePath}};
const PAYLOAD:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
const SMALL:BudgetLimits=BudgetLimits{bytes:18*HOT_BYTES+2*WIRE_BYTES,slots:20,jobs:1};
fn registry(extra:bool)->Registry{let mut lines=adapter::ORIGINAL.to_vec();lines.push(materials::UNSUPPORTED);if extra{lines.push("aa:shifted_ids");}Registry::new(&lines).unwrap()}
#[derive(Clone,Copy,Debug)]struct Case{name:&'static str,seed:u32,center:[i32;3],shift:[i32;3],target:[i32;3]}
const CASES:[Case;3]=[
 Case{name:"near",seed:41,center:[0,0,0],shift:[1,-1,1],target:[-2,-1,3]},
 Case{name:"far",seed:u32::MAX,center:[1_874_999,-64,-1_874_999],shift:[-1,0,0],target:[-1_874_999,62,1_874_999]},
 Case{name:"odd",seed:0x5ab03,center:[-511,-63,481],shift:[-1,1,-1],target:[1021,61,-1021]},
];
fn spawn(c:[i32;3])->[f32;3]{let y=(14-(c[1]*16).rem_euclid(32)).rem_euclid(32)as f32+0.125;let z=(12-((c[2]-1)*16).rem_euclid(32)).rem_euclid(32)as f32;[19.25,y,z]}
fn center(c:[i32;3])->original::Center{original::Center{x:c[0],layer:c[1],z:c[2]}}
fn shift(d:[i32;3])->original::Shift{original::Shift{dx:d[0],dy:d[1],dz:d[2]}}
fn mix(h:u64,x:u64)->u64{h.rotate_left(7).wrapping_mul(0x9e3779b97f4a7c15)^x}
fn digest_cells(c:&[u16])->u64{c.iter().fold(0u64,|h,&x|mix(h,x as u64))}
fn digest_session(s:&original::OriginalSession)->u64{
 let b=s.budget();let mut d=mix(s.revision(),s.epoch());for p in s.pose(){d=mix(d,p.to_bits()as u64)}for p in s.global_position(){d=mix(d,p.to_bits())}
 d=mix(d,b.current_bytes as u64);d=mix(d,b.peak_bytes as u64);d=mix(d,s.counters().staged);
 for k in s.frame().keys(){let v=s.view(k).unwrap();d=mix(d,v.stamp.payload_tag as u64);d=mix(d,v.stamp.revision);d=mix(d,v.stamp.generation);d=mix(d,digest_cells(v.cells));}d
}
