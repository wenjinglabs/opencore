#![allow(dead_code)]
#[path="../native-world-slots/slots.rs"]pub mod slots;
pub use slots::manifest;
pub use slots::legacy as world;
#[path="../native-mod-crafting/crafting.rs"]pub mod crafting;
#[path="../native-inventory-world-pair/pair.rs"]pub mod pair;
#[path="../native-inventory-world-pair/pair_store.rs"]pub mod pair_store;
#[path="../voxel-opt/native/game.rs"]pub mod game;
#[path="finite.rs"]pub mod finite;
use game::{Game,PlayWorld};
use slots::{TypedSlots,PlayableTypedWorld,BoundMaterial};
use crafting::Inventory;
use pair::Session;
use finite::{FiniteWorld,AMBER,demo_pack,demo_catalog};
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Ts{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(id:i32,t:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.nsec as u64}
/// Identical typed creative storage trait methods from current production
/// typed_runtime.rs; both arms invoke the SAME included game.rs controller.
impl PlayWorld for PlayableTypedWorld{
 type Material=BoundMaterial;type Error=slots::Error;
 #[inline]fn occupied(&self,x:i32,y:i32,z:i32)->bool{self.solid(x,y,z)}
 #[inline]fn remove_block(&mut self,x:i32,y:i32,z:i32)->Result<bool,Self::Error>{let air=self.catalog().bind_legacy(0)?;self.edit(x,y,z,air)}
 #[inline]fn place_block(&mut self,x:i32,y:i32,z:i32,b:BoundMaterial)->Result<bool,Self::Error>{self.edit(x,y,z,b)}
}
type Pose=([f32;3],f32,f32);
fn fixture(valid:bool,sky:bool)->(Vec<u8>,Vec<Pose>){
 let mut w=world::World::new(5);
 for y in 0..world::HEIGHT{for z in 0..world::DEPTH{for x in 0..world::WIDTH{w.set(x,y,z,if y==0{3}else{0});}}}
 let mut poses=Vec::new();
 if valid{
    for x in 1..31{for z in [4,10,16,22,28]{
      w.set(x,2,z-3,3);poses.push(([x as f32+0.5,1.,z as f32+0.5],0.,0.));
    }}
 }else{
    if !sky{w.set(16,2,15,3);}
    poses=vec![([16.5,1.,16.5],0.,if sky{1.54}else{0.});2048];
 }
 let p=demo_pack().unwrap();let mut t=TypedSlots::new(demo_catalog(&p).unwrap());t.migrate_vxl1(1,&w.save()).unwrap();
 (t.export(1).unwrap(),poses)
}
fn make_a(bytes:&[u8])->Game<PlayableTypedWorld>{
 let p=demo_pack().unwrap();let cat=demo_catalog(&p).unwrap();
 let b=cat.bind_item(&p,p.item_by_name(AMBER).unwrap()).unwrap();
 let w=PlayableTypedWorld::from_snapshot(1,bytes,cat).unwrap();Game::from_play_world(w,b)
}
fn make_finite(bytes:&[u8],stock:u16)->(manifest::Pack,Session){
 let p=demo_pack().unwrap();let cat=demo_catalog(&p).unwrap();let item=p.item_by_name(AMBER).unwrap();
 let w=PlayableTypedWorld::from_snapshot(1,bytes,cat).unwrap();
 let mut inv=Inventory::new(&p,64).unwrap();if stock!=0{inv.insert(&p,item,stock).unwrap();}
 let s=Session::new(&p,w,inv).unwrap();(p,s)
}
fn make_b(bytes:&[u8],stock:u16)->Game<FiniteWorld>{
 let(p,s)=make_finite(bytes,stock);let w=FiniteWorld::new(p,s).unwrap();let token=w.selected_item(AMBER).unwrap();Game::from_play_world(w,token)
}
/// Prior exact canonical binding on every valid action, never a raw bypass.
struct UnboundWorld{p:manifest::Pack,s:Session}
impl PlayWorld for UnboundWorld{
 type Material=manifest::BoundItem;type Error=pair::Error;
 #[inline]fn occupied(&self,x:i32,y:i32,z:i32)->bool{self.s.world().solid(x,y,z)}
 fn remove_block(&mut self,x:i32,y:i32,z:i32)->Result<bool,Self::Error>{self.s.remove_no_drop(&self.p,x,y,z)}
 fn place_block(&mut self,x:i32,y:i32,z:i32,b:manifest::BoundItem)->Result<bool,Self::Error>{self.s.place(&self.p,b,x,y,z).map(|_|true)}
}
fn make_c(bytes:&[u8],stock:u16)->Game<UnboundWorld>{
 let(p,s)=make_finite(bytes,stock);let item=p.item_by_name(AMBER).unwrap();Game::from_play_world(UnboundWorld{p,s},item)
}
fn loops<W:PlayWorld>(g:&mut Game<W>,poses:&[Pose],expected:bool)->usize{
 let mut n=0;
 for &(pos,yaw,pitch) in poses{g.position=pos;g.yaw=yaw;g.pitch=pitch;
  match black_box(g.step_shared(0.,0.,0.,0.,0.,2)){
    Ok(v)=>{assert_eq!(v,expected);n+=usize::from(v)}
    Err(_)=>panic!("unexpected action error"),
  }
 }
 n
}
fn run(name:&str,valid:bool,sky:bool){
 let (bytes,poses)=fixture(valid,sky);let count=if valid{poses.len()}else{0};let stock=160u16;
 let perms=[[0,1,2],[0,2,1],[1,0,2],[1,2,0],[2,0,1],[2,1,0]];
 for pair in 0..24{
  let mut a=make_a(&bytes);let mut b=make_c(&bytes,stock);let mut c=make_b(&bytes,stock);
  let mut t=[0;3];let mut wall=[0u128;3];let order=perms[pair%6];
  for arm in order{
    let start=cpu();let w0=Instant::now();
    let n=match arm{0=>loops(&mut a,&poses,valid),1=>loops(&mut b,&poses,valid),_=>loops(&mut c,&poses,valid)};
    t[arm]=cpu()-start;wall[arm]=w0.elapsed().as_nanos();assert_eq!(n,count);
  }
  assert_eq!(a.world.cells(),b.world.s.world().cells());assert_eq!(a.world.cells(),c.world.session().world().cells());
  assert_eq!(c.world.total(AMBER),Ok(stock-count as u16));
  assert_eq!(b.world.s.inventory().total(&b.world.p,b.world.p.item_by_name(AMBER).unwrap()).unwrap(),stock-count as u16);
  assert_eq!(c.world.session().save().unwrap(),b.world.s.save().unwrap());
  assert_eq!(c.world.session().generation(),1+count as u64);
  println!("{name},{pair},{}{}{}, {},{count},{},{},{},{},{},{}",order[0],order[1],order[2],poses.len(),t[0],t[1],t[2],wall[0],wall[1],wall[2]);
 }
}
fn no_stock<W:PlayWorld<Error=pair::Error>>(g:&mut Game<W>,pose:Pose)->(u64,u128){
 let(pos,yaw,pitch)=pose;let t=cpu();let w=Instant::now();
 for _ in 0..2048{g.position=pos;g.yaw=yaw;g.pitch=pitch;
 assert_eq!(black_box(g.step_shared(0.,0.,0.,0.,0.,2)),Err(pair::Error::Inventory(crafting::Error::Insufficient)));}
 (cpu()-t,w.elapsed().as_nanos())
}
fn main(){
 println!("case,pair,order,operations,successful,creative_cpu_ns,unbound_cpu_ns,bound_cpu_ns,creative_wall_ns,unbound_wall_ns,bound_wall_ns");
 run("valid_place",true,false);run("invalid_overlap",false,false);run("invalid_sky",false,true);
 let (bytes,poses)=fixture(true,false);let mut b=make_c(&bytes,0);let mut c=make_b(&bytes,0);
 let before=b.world.s.save().unwrap();
 eprintln!("case,pair,order,operations,unbound_cpu_ns,bound_cpu_ns,unbound_wall_ns,bound_wall_ns");
 for pair in 0..24{let order=if pair%2==0{[0,1]}else{[1,0]};let mut times=[0;2];let mut wall=[0;2];
  for arm in order{let(t,w)=if arm==0{no_stock(&mut b,poses[0])}else{no_stock(&mut c,poses[0])};times[arm]=t;wall[arm]=w;}
  eprintln!("no_stock,{pair},{}{},2048,{},{},{},{}",order[0],order[1],times[0],times[1],wall[0],wall[1]);
  assert_eq!(b.world.s.save().unwrap(),before);assert_eq!(c.world.session().save().unwrap(),before);
 }
}
