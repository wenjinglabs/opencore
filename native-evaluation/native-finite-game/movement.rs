#![allow(dead_code)]
#[path="../native-world-slots/slots.rs"]pub mod slots;
pub use slots::manifest;
pub use slots::legacy as world;
#[path="../native-mod-crafting/crafting.rs"]pub mod crafting;
#[path="../native-inventory-world-pair/pair.rs"]pub mod pair;
#[path="../native-inventory-world-pair/pair_store.rs"]pub mod pair_store;
#[path="../voxel-opt/native/game.rs"]pub mod game;
#[path="finite.rs"]pub mod finite;
/// Link-only probe retains actual controller/pair/store implementation;
/// no I/O or game execution, not a shipped ABI.
#[unsafe(no_mangle)]
pub extern "C" fn finite_game_link_probe()->u32{
 use finite::FiniteGame;use std::hint::black_box;
 black_box(FiniteGame::create_demo as fn(_,_,_)->_);
 black_box(FiniteGame::reopen_demo as fn(_, _)->_);
 black_box(FiniteGame::step as fn(_,_,_,_,_,_,_)->_);
 black_box(FiniteGame::craft_amber as fn(_)->_);
 black_box(FiniteGame::save as fn(_)->_);
 1
}
use game::{Game,PlayWorld};
use slots::{TypedSlots,PlayableTypedWorld,BoundMaterial};
use finite::{FiniteWorld,AMBER,demo_pack,demo_catalog};
use crafting::Inventory;
use pair::Session;
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Ts{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(id:i32,t:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.nsec as u64}
impl PlayWorld for PlayableTypedWorld{
 type Material=BoundMaterial;type Error=slots::Error;
 #[inline]fn occupied(&self,x:i32,y:i32,z:i32)->bool{self.solid(x,y,z)}
 fn remove_block(&mut self,x:i32,y:i32,z:i32)->Result<bool,Self::Error>{let a=self.catalog().bind_legacy(0)?;self.edit(x,y,z,a)}
 fn place_block(&mut self,x:i32,y:i32,z:i32,b:BoundMaterial)->Result<bool,Self::Error>{self.edit(x,y,z,b)}
}
#[derive(Clone,Copy)]struct Input{dt:f32,s:f32,f:f32,x:f32,y:f32,a:u32}
fn next(x:&mut u32)->u32{*x^=*x<<13;*x^=*x>>17;*x^=*x<<5;*x}
fn f(x:&mut u32)->f32{(next(x)%2001)as f32/1000.-1.}
fn fixture(name:&str)->(Vec<u8>,Vec<Input>){
 let mut w=world::World::new(42);
 if name!="mixed"{for y in 0..world::HEIGHT{for z in 0..world::DEPTH{for x in 0..world::WIDTH{w.set(x,y,z,if y==0{3}else{0});}}}}
 let p=demo_pack().unwrap();let mut s=TypedSlots::new(demo_catalog(&p).unwrap());s.migrate_vxl1(1,&w.save()).unwrap();
 let mut inputs=Vec::new();let mut seed=0x1234_5678;
 for i in 0..10_000{
  inputs.push(match name{
   "idle"=>Input{dt:1./60.,s:0.,f:0.,x:0.,y:0.,a:0},
   "contact"=>Input{dt:1./60.,s:-1.,f:if i%120<60{0.3}else{-0.3},x:0.,y:0.,a:0},
   _=>Input{dt:0.008+(next(&mut seed)%80)as f32/1000.,s:f(&mut seed),f:f(&mut seed),x:f(&mut seed)*0.2,y:f(&mut seed)*0.13,a:if i%17==0{4}else{0}},
  })
 }(s.export(1).unwrap(),inputs)
}
fn a(bytes:&[u8],name:&str)->Game<PlayableTypedWorld>{let p=demo_pack().unwrap();let c=demo_catalog(&p).unwrap();let b=c.bind_item(&p,p.item_by_name(AMBER).unwrap()).unwrap();let w=PlayableTypedWorld::from_snapshot(1,bytes,c).unwrap();let mut g=Game::from_play_world(w,b);if name=="contact"{g.position=[0.35,1.,16.5];g.yaw=0.;g.pitch=0.;}g}
fn b(bytes:&[u8],name:&str)->Game<FiniteWorld>{let p=demo_pack().unwrap();let c=demo_catalog(&p).unwrap();let w=PlayableTypedWorld::from_snapshot(1,bytes,c).unwrap();let inv=Inventory::new(&p,4).unwrap();let s=Session::new(&p,w,inv).unwrap();let w=FiniteWorld::new(p,s).unwrap();let t=w.selected_item(AMBER).unwrap();let mut g=Game::from_play_world(w,t);if name=="contact"{g.position=[0.35,1.,16.5];g.yaw=0.;g.pitch=0.;}g}
fn step<W:PlayWorld>(g:&mut Game<W>,i:Input){match g.step_shared(i.dt,i.s,i.f,i.x,i.y,i.a){Ok(false)=>{},_=>panic!("movement-only changed world")}}
fn same<A:PlayWorld,B:PlayWorld>(a:&Game<A>,b:&Game<B>){
 assert_eq!(a.position.map(f32::to_bits),b.position.map(f32::to_bits));assert_eq!(a.yaw.to_bits(),b.yaw.to_bits());assert_eq!(a.pitch.to_bits(),b.pitch.to_bits());
}
fn run(name:&str){
 let(bytes,inputs)=fixture(name);
 let mut a0=a(&bytes,name);let mut b0=b(&bytes,name);
 let before=b0.world.session().save().unwrap();
 for &i in &inputs{step(&mut a0,i);step(&mut b0,i);same(&a0,&b0);assert_eq!(a0.view_projection(1.4).map(f32::to_bits),b0.view_projection(1.4).map(f32::to_bits));}
 assert_eq!(a0.world.cells(),b0.world.session().world().cells());assert_eq!(b0.world.session().save().unwrap(),before);
 for p in 0..24{
   let mut a=a(&bytes,name);let mut b=b(&bytes,name);let order=if p%2==0{[0,1]}else{[1,0]};let mut t=[0;2];let mut wall=[0;2];
   for arm in order{let t0=cpu();let w=Instant::now();
    for &i in &inputs{let i=black_box(i);if arm==0{step(&mut a,i);black_box(a.position);}else{step(&mut b,i);black_box(b.position);}}
    t[arm]=cpu()-t0;wall[arm]=w.elapsed().as_nanos();
   }
   same(&a,&b);assert_eq!(a.world.cells(),b.world.session().world().cells());assert_eq!(b.world.session().save().unwrap(),before);
   println!("{name},{p},{}{},10000,{},{},{},{}",order[0],order[1],t[0],t[1],wall[0],wall[1]);
 }
}
fn main(){println!("case,pair,order,steps,creative_cpu_ns,finite_cpu_ns,creative_wall_ns,finite_wall_ns");for name in ["idle","contact","mixed"]{run(name)}}
