mod owner;mod adapter;mod controller;mod world;mod flat_render;
mod materials{include!("materials.rs");}
mod mesh3;mod diagnostic;mod fixtures;mod reference;mod packed_gl;
mod original;mod presenter;mod service;mod delta;mod generator;mod digest;
#[path="native-mod-manifest/manifest.rs"]mod manifest;
#[path="native-mod-crafting/crafting.rs"]mod crafting;
mod pair;mod finite;
use finite::Session;
use owner::{Key,Registry,BudgetLimits,HOT_CELLS,HOT_BYTES,WIRE_BYTES};
use original::{Center,Phase};
use manifest::{Pack,BoundItem};
use crafting::{Inventory,Stack};
const SEED:i32=41;
const CENTER:Center=Center{x:-1,layer:-2,z:-1};
const FEET:[f32;3]=[8.2,16.001,12.2];
const WORLD:[u8;16]=*b"OpenCore-NWP2-3D";
const BUDGET:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
const DEMO:&str=include_str!("native-mod-manifest/samples/native-demo.nmod");
const AMBER:&str="native_demo:amber_tile";const SLATE:&str="native_demo:slate_chunk";const RECIPE:&str="native_demo:make_amber_tile";
fn registry()->Registry{let mut l=adapter::ORIGINAL.to_vec();l.push(materials::UNSUPPORTED);Registry::new(&l).unwrap()}
fn pack()->Pack{manifest::assemble(&[DEMO]).unwrap()}
fn new<'r>(p:&'r Pack,r:&'r Registry)->Session<'r>{
 let mut slots=[None;8];slots[0]=Some(Stack{item:p.item_by_name(SLATE).unwrap(),count:8});
 Session::new(p,r,SEED,WORLD,CENTER,FEET,BUDGET,generator::limits(delta::MAX_ENTRIES).unwrap(),Inventory::from_slots(p,&slots).unwrap()).unwrap()
}
fn aim_left(s:&mut Session){
 let p=s.game().pose();let yaw=3.*std::f32::consts::FRAC_PI_2;let pitch=-0.9;
 let mut d=yaw-p[3];if d>std::f32::consts::PI{d-=std::f32::consts::TAU}if d< -std::f32::consts::PI{d+=std::f32::consts::TAU}
 s.look(s.horizon(),d,p[4]-pitch).unwrap();
}
fn edited(s:&mut Session,p:&Pack){s.craft_named(s.horizon(),RECIPE).unwrap();aim_left(s);let x=s.place_ray(s.horizon(),p.item_by_name(AMBER).unwrap()).unwrap();assert!(x.is_some());}
const ROUTES:[&str;7]=["idle","square","wall_jump","mixed","seam","edited","look_only"];
fn prepared<'r>(p:&'r Pack,r:&'r Registry,route:&str)->Session<'r>{
 let mut s=new(p,r);
 if route=="edited"{edited(&mut s,p);}
 if route=="seam"{
  // Exact existing signed frame, local x/z straddle section seams; search
  // deterministic whole-cell clear pose via actual pose gate only,
  // then actual gravity settles against whatever neighboring column is tallest.
  let mut found=false;
  for y in 1..30{
   if s.teleport_current(s.horizon(),[15.95,y as f32+0.001,16.05]).is_ok(){found=true;break}
  }assert!(found,"actual seam spawn");
 }
 if route!="look_only"{for _ in 0..60{s.step(s.horizon(),0.016,0.,0.).unwrap();}}
 s
}
fn control(s:&mut Session,route:&str,i:usize){
 let h=s.horizon();
 match route{
  "idle"=>s.step(h,0.016,0.,0.).unwrap(),
  "square"=>{let(sx,fw)=[(1.,0.),(0.,1.),(-1.,0.),(0.,-1.)][(i/128)%4];s.step(h,0.016,sx,fw).unwrap()},
  "wall_jump"=>{if i%31==0{s.jump(h,0.016,1.,0.).unwrap()}else{s.step(h,0.016,1.,0.).unwrap()}},
  "mixed"|"edited"=>{let q=i.wrapping_mul(0x9e3779b1)^i.rotate_left(13);let(sx,fw)=[(1.,0.),(0.,1.),(-1.,0.),(0.,-1.),(1.,1.),(-1.,1.),(0.,0.),(1.,-1.)][q%8];if i%11==0{s.look(h,if q&1==0{0.05}else{-0.03},if q&2==0{0.02}else{-0.01}).unwrap()}else if i%23==0{s.jump(h,0.016,sx,fw).unwrap()}else{s.step(h,0.016,sx,fw).unwrap()}},
  "seam"=>{if i%257==0{s.jump(h,0.016,0.,0.).unwrap()}else{s.step(h,0.016,0.,0.).unwrap()}},
  "look_only"=>s.look(h,0.004,-0.003).unwrap(),
  _=>panic!("fixed route"),
 }
}
fn mix(h:u64,x:u64)->u64{h.rotate_left(7).wrapping_mul(0x9e3779b97f4a7c15)^x}
fn state_digest(s:&Session)->u64{
 let g=s.game();let h=s.horizon();let mut d=mix(h.scene_revision,h.owner_epoch);d=mix(d,h.delta_revision);d=mix(d,h.generation);
 for x in g.pose(){d=mix(d,x.to_bits()as u64)}for x in g.global_position(){d=mix(d,x.to_bits())}
 for k in g.frame().keys(){let v=g.view(k).unwrap();d=mix(d,v.stamp.revision);d=mix(d,v.stamp.metadata_revision);d=mix(d,v.stamp.payload_tag as u64);for &x in v.cells{d=mix(d,x as u64)}}
 let pair=s.snapshot(h).unwrap().0;pair.iter().fold(d,|h,&x|mix(h,x as u64))
}
