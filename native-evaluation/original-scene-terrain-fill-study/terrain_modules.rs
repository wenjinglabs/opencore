// SPDX-License-Identifier: Apache-2.0
mod owner;mod adapter;mod controller;mod world;mod mesh3;mod materials{include!("materials.rs");}
mod original_a;mod original_b;mod original_c;
use owner::{Key,Registry,Frame,Entry,BudgetStats,OwnerMemory,BudgetLimits,HOT_CELLS,HOT_BYTES,WIRE_BYTES,codec::ColdSection};
const PAYLOAD:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
const SMALL:BudgetLimits=BudgetLimits{bytes:18*HOT_BYTES+2*WIRE_BYTES,slots:20,jobs:1};
fn registry(extra:bool)->Registry{let mut lines=adapter::ORIGINAL.to_vec();lines.push(materials::UNSUPPORTED);if extra{lines.push("aa:shifted_ids");}Registry::new(&lines).unwrap()}
#[derive(Clone,Copy,Debug)]struct Case{name:&'static str,seed:u32,center:[i32;3],shift:[i32;3],target:[i32;3]}
const CASES:[Case;3]=[
 Case{name:"near",seed:41,center:[0,0,0],shift:[1,-1,1],target:[-2,-1,3]},
 Case{name:"far",seed:u32::MAX,center:[1_874_999,-64,-1_874_999],shift:[-1,0,0],target:[-1_874_999,62,1_874_999]},
 Case{name:"odd",seed:0x5ab03,center:[-511,-63,481],shift:[-1,1,-1],target:[1021,61,-1021]},
];
fn spawn(c:[i32;3])->[f32;3]{
 let y=(14-(c[1]*16).rem_euclid(32)).rem_euclid(32)as f32+0.125;
 let z=(12-((c[2]-1)*16).rem_euclid(32)).rem_euclid(32)as f32;[19.25,y,z]
}
macro_rules! center {($m:ident,$c:expr)=>{{$m::Center{x:$c[0],layer:$c[1],z:$c[2]}}}}
macro_rules! shift {($m:ident,$d:expr)=>{{$m::Shift{dx:$d[0],dy:$d[1],dz:$d[2]}}}}
#[derive(Debug,PartialEq,Eq)]struct Snapshot{
 center:[i32;3],frame:Frame,epoch:u64,revision:u64,phase:Option<(usize,usize)>,
 pose:[u32;6],global:[u64;3],budget:BudgetStats,memory:OwnerMemory,counts:[u64;10],
 cells:Vec<(Key,Entry,[i32;3],[u8;32],Box<[u16;HOT_CELLS]>)>,
}
macro_rules! snapshot {($m:ident,$s:expr)=>{{
 let s=&$s;let c=s.center();let counts=s.counters();
 Snapshot{center:[c.x,c.layer,c.z],frame:s.frame(),epoch:s.epoch(),revision:s.revision(),
 phase:match s.phase(){$m::Phase::Ready=>None,$m::Phase::Pending{staged,total}=>Some((staged,total))},
 pose:s.pose().map(f32::to_bits),global:s.global_position().map(f64::to_bits),budget:s.budget(),memory:s.owner_memory(),
 counts:[counts.steps,counts.look_requests,counts.jump_requests,counts.begin_requests,counts.begun,counts.staged,counts.commits,counts.cancels,counts.local_teleports,counts.refusals],
 cells:s.frame().keys().map(|k|{let v=s.view(k).unwrap();let mut stamp=v.stamp;assert_eq!(stamp.owner_id,s.owner_id());stamp.owner_id=0;(k,stamp,v.origin,v.fingerprint,Box::new(*v.cells))}).collect()}
}}}
