mod owner;mod adapter;mod controller;mod world;mod mesh3;mod materials{include!("materials.rs");}mod original;
use owner::{Key,Registry,BudgetLimits,HOT_CELLS,HOT_BYTES,WIRE_BYTES,ExperimentPath,BudgetStats,OwnerMemory};
const PAYLOAD:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
const SMALL:BudgetLimits=BudgetLimits{bytes:18*HOT_BYTES+2*WIRE_BYTES,slots:20,jobs:1};
fn registry(extra:bool)->Registry{let mut lines=adapter::ORIGINAL.to_vec();lines.push(materials::UNSUPPORTED);if extra{lines.push("aa:shifted_ids");}Registry::new(&lines).unwrap()}
#[derive(Clone,Copy,Debug)]struct Case{label:&'static str,seed:u32,center:[i32;3],shift:[i32;3],target:[i32;3],fixed_pose:Option<[f32;3]>,extra:bool}
const CASES:[Case;4]=[
 Case{label:"near",seed:41,center:[0,0,0],shift:[1,-1,1],target:[-2,-1,3],fixed_pose:None,extra:true},
 Case{label:"far",seed:u32::MAX,center:[1_874_999,-64,-1_874_999],shift:[-1,0,0],target:[-1_874_999,62,1_874_999],fixed_pose:None,extra:true},
 Case{label:"odd",seed:0x5ab03,center:[-511,-63,481],shift:[-1,1,-1],target:[1021,61,-1021],fixed_pose:None,extra:true},
 Case{label:"ui_exact",seed:41,center:[0,0,0],shift:[0,0,0],target:[0,0,0],fixed_pose:Some([19.2,14.001,28.]),extra:false},
];
// Signed fixture exactly follows prior generated study, computed pose
// instead of approximating or rounding the selected default spawn.
fn spawn(c:[i32;3])->[f32;3]{let y=(14-(c[1]*16).rem_euclid(32)).rem_euclid(32)as f32+0.125;let z=(12-((c[2]-1)*16).rem_euclid(32)).rem_euclid(32)as f32;[19.25,y,z]}
fn center(c:[i32;3])->original::Center{original::Center{x:c[0],layer:c[1],z:c[2]}}
fn shift(d:[i32;3])->original::Shift{original::Shift{dx:d[0],dy:d[1],dz:d[2]}}
fn pose(c:Case)->[f32;3]{c.fixed_pose.unwrap_or_else(||spawn(c.center))}
