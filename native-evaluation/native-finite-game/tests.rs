#![allow(dead_code)]
#[path="../native-world-slots/slots.rs"]pub mod slots;
pub use slots::manifest;
pub use slots::legacy as world;
#[path="../native-mod-crafting/crafting.rs"]pub mod crafting;
#[path="../native-inventory-world-pair/pair.rs"]pub mod pair;
#[path="../native-inventory-world-pair/pair_store.rs"]pub mod pair_store;
#[path="../voxel-opt/native/game.rs"]pub mod game;
#[path="finite.rs"]pub mod finite;
use finite::{FiniteGame,FiniteWorld,Step,Error,AMBER,SLATE,demo_pack,demo_catalog};
use slots::TypedSlots;
use pair::Session;
use crafting::{Inventory,Stack};
use pair_store::PairStore;
use game::PlayWorld;
use std::{fs::{self,File},os::unix::fs::DirBuilderExt,path::PathBuf,sync::atomic::{AtomicU64,Ordering}};
static NEXT:AtomicU64=AtomicU64::new(0);
struct Tmp(PathBuf);
impl Tmp{
 fn new()->Self{let p=std::env::temp_dir().join(format!("oc-finite-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));fs::DirBuilder::new().mode(0o700).create(&p).unwrap();Self(p)}
 fn open(&self)->PairStore{PairStore::open_parent(File::open(&self.0).unwrap()).unwrap()}
}
impl Drop for Tmp{fn drop(&mut self){fs::remove_dir_all(&self.0).unwrap()}}
fn fixture()->world::World{
 let mut w=world::World::new(5);
 for y in 0..world::HEIGHT{for z in 0..world::DEPTH{for x in 0..world::WIDTH{w.set(x,y,z,if y==0{3}else{0});}}}
 // x16 reachable normal: support z13, target z14.
 w.set(16,2,13,3);
 // x5 too far, x6 support adjacent intersects player cell.
 w.set(5,2,10,3);w.set(6,2,15,3);
 w
}
fn make_session(pack:&manifest::Pack,slot:u8,amber:u8,slate:u8)->Session{
 let mut typed=TypedSlots::new(demo_catalog(pack).unwrap());typed.migrate_vxl1(slot,&fixture().save()).unwrap();
 let inventory=Inventory::from_slots(pack,&[
   if amber==0{None}else{Some(Stack{item:pack.item_by_name(AMBER).unwrap(),count:amber})},
   if slate==0{None}else{Some(Stack{item:pack.item_by_name(SLATE).unwrap(),count:slate})},
   None,None]).unwrap();
 Session::new(pack,typed.into_playable().unwrap(),inventory).unwrap()
}
fn test_game(t:&Tmp,slot:u8,amber:u8,slate:u8)->FiniteGame{
 let pack=demo_pack().unwrap();let s=make_session(&pack,slot,amber,slate);
 FiniteGame::create_from_session(t.open(),pack,s).unwrap()
}
#[test]fn actual_controller_recipe_finite_place_destroy_reopen(){
 let t=Tmp::new();let mut g=test_game(&t,1,0,4);
 let default=g.session().save().unwrap();assert_eq!(g.session().generation(),1);
 assert_eq!(g.total(AMBER),Ok(0));assert_eq!(g.total(SLATE),Ok(4));
 g.pose([16.5,1.0,16.5],0.,0.);
 assert_eq!(g.step(0.,0.,0.,0.,0.,2),Ok(Step::NoStock));assert_eq!(g.session().save().unwrap(),default);
 let r=g.craft_amber().unwrap();assert_eq!(r.consumed,2);assert_eq!(r.count,1);
 assert_eq!(g.session().generation(),2);assert_eq!(g.total(AMBER),Ok(1));assert_eq!(g.total(SLATE),Ok(2));
 let before=g.session().world().cells().to_vec();
 assert_eq!(g.step(0.,0.,0.,0.,0.,2),Ok(Step::Changed));assert_eq!(g.total(AMBER),Ok(0));
 assert_eq!(g.session().generation(),3);let marker=g.session().world().get_raw(16,2,14).unwrap();
 assert_ne!(marker,g.session().world().air_raw());
 for(i,&v)in g.session().world().cells().iter().enumerate(){let at=((2*world::DEPTH+14)*world::WIDTH+16)as usize;assert_eq!(v,if i==at{marker}else{before[i]})}
 let after=g.session().save().unwrap();assert_eq!(g.step(0.,0.,0.,0.,0.,2),Ok(Step::NoStock));assert_eq!(g.session().save().unwrap(),after);
 // Explicit destruction no drop/refund, still finite inventory.
 assert_eq!(g.step(0.,0.,0.,0.,0.,1),Ok(Step::Changed));assert_eq!(g.total(AMBER),Ok(0));assert_eq!(g.session().generation(),4);assert!(!g.session().world().solid(16,2,14));
 g.craft_amber().unwrap();assert_eq!(g.total(SLATE),Ok(0));
 assert_eq!(g.step(0.,0.,0.,0.,0.,2),Ok(Step::Changed));assert_eq!(g.total(AMBER),Ok(0));assert_eq!(g.session().generation(),6);
 let saved=g.session().save().unwrap();
 assert_eq!(g.craft_amber(),Err(Error::Pair(pair::Error::Inventory(crafting::Error::Insufficient))));assert_eq!(g.session().save().unwrap(),saved);
 assert_eq!(g.save(),Ok(true));assert_eq!(g.save(),Ok(false));drop(g);
 let g=FiniteGame::reopen_demo(t.open(),1).unwrap();
 assert_eq!(g.session().save().unwrap(),saved);assert_eq!(g.session().generation(),6);assert_eq!(g.total(SLATE),Ok(0));assert_eq!(g.total(AMBER),Ok(0));assert!(g.session().world().solid(16,2,14));
}
#[test]fn actual_geometry_invalid_and_defensive_occupied_leave_pair(){
 let t=Tmp::new();let mut g=test_game(&t,1,2,2);let before=g.session().save().unwrap();
 // No hit within reach; actual controller geometry, not synthetic rejection.
 g.pose([5.5,1.,16.5],0.,0.);assert_eq!(g.step(0.,0.,0.,0.,0.,2),Ok(Step::Unchanged));
 // Existing support 1 ahead -> before cell overlaps player; no placement.
 g.pose([6.5,1.,16.5],0.,0.);assert_eq!(g.step(0.,0.,0.,0.,0.,2),Ok(Step::Unchanged));
 // Sky/no reach.
 g.pose([16.5,1.,16.5],0.,1.54);assert_eq!(g.step(0.,0.,0.,0.,0.,2),Ok(Step::Unchanged));
 assert_eq!(g.session().save().unwrap(),before);assert_eq!(g.total(AMBER),Ok(2));assert_eq!(g.session().generation(),1);
 // Adapter's defensive second gate in isolation (not a raycast).
 let p=demo_pack().unwrap();let s=make_session(&p,2,2,2);let mut w=FiniteWorld::new(p,s).unwrap();let b=w.selected_item(AMBER).unwrap();let snapshot=w.session().save().unwrap();
 assert_eq!(w.place_block(16,2,13,b),Err(pair::Error::Occupied));assert_eq!(w.session().save().unwrap(),snapshot);
 assert_eq!(w.place_block(-1,2,13,b),Err(pair::Error::Bounds));assert_eq!(w.session().save().unwrap(),snapshot);
}
#[test]fn alternate_approved_selection_finite_and_no_foreign_free_item(){
 let t=Tmp::new();let mut g=test_game(&t,2,1,2);let before=g.session().save().unwrap();
 assert_eq!(g.select("minecraft:stone"),Err(Error::Selection));assert_eq!(g.session().save().unwrap(),before);
 g.select(SLATE).unwrap();g.pose([16.5,1.,16.5],0.,0.);
 assert_eq!(g.step(0.,0.,0.,0.,0.,2),Ok(Step::Changed));assert_eq!(g.total(SLATE),Ok(1));assert_eq!(g.total(AMBER),Ok(1));
 let b=g.session().world().get(16,2,14).unwrap();
 assert_eq!(g.session().world().catalog().canonical(b).unwrap(),"native_demo:slate_chunk\tgrade=rough");
 assert_eq!(g.step(0.,0.,0.,0.,0.,1),Ok(Step::Changed));
 assert_eq!(g.total(SLATE),Ok(1));assert_eq!(g.total(AMBER),Ok(1));
}
#[test]fn durable_save_uncertain_blocks_mutations_and_explicit_reopen(){
 let t=Tmp::new();let mut g=test_game(&t,1,1,2);g.pose([16.5,1.,16.5],0.,0.);
 assert_eq!(g.step(0.,0.,0.,0.,0.,2),Ok(Step::Changed));let new=g.session().save().unwrap();
 g.inject_save("update-published");assert!(matches!(g.save(),Err(Error::Store(pair_store::Error::Indeterminate(..)))));assert!(g.needs_reopen());
 assert_eq!(g.step(0.,0.,0.,0.,0.,1),Err(Error::NeedsReopen));assert_eq!(g.craft_amber(),Err(Error::NeedsReopen));assert_eq!(g.save(),Err(Error::NeedsReopen));
 assert_eq!(g.session().save().unwrap(),new);drop(g);
 let g=FiniteGame::reopen_demo(t.open(),1).unwrap();assert_eq!(g.session().save().unwrap(),new);assert_eq!(g.total(AMBER),Ok(0));
}
#[test]fn actual_new_demo_original_terrain_legacy_saved_untouched(){
 let t=Tmp::new();let legacy=world::World::new(77);let saved=legacy.save();fs::write(t.0.join("slot0.vxl1"),&saved).unwrap();
 let g=FiniteGame::create_demo(t.open(),3,77).unwrap();
 assert_eq!(g.total(AMBER),Ok(0));assert_eq!(g.total(SLATE),Ok(4));assert_eq!(g.session().world().backing_bytes(),49_152);
 for y in 0..world::HEIGHT{for z in 0..world::DEPTH{for x in 0..world::WIDTH{
  let id=legacy.get(x,y,z);let b=g.session().world().get(x,y,z).unwrap();assert_eq!(b,g.session().world().catalog().bind_legacy(id).unwrap());
 }}}
 let bytes=g.session().save().unwrap();drop(g);
 assert_eq!(fs::read(t.0.join("slot0.vxl1")).unwrap(),saved);
 assert_eq!(fs::read(t.0.join("native-inventory-world-pairs-v1/pair3.nwp1")).unwrap(),bytes);
 assert!(FiniteGame::create_demo(t.open(),3,88).is_err());
 assert_eq!(FiniteGame::reopen_demo(t.open(),3).unwrap().session().save().unwrap(),bytes);
}
#[test]fn selected_token_exact_policy_pack_live_target_and_stock(){
 let p=demo_pack().unwrap();let mut s=make_session(&p,1,1,2);
 let item=p.item_by_name(AMBER).unwrap();let token=s.bind_placement(&p,item).unwrap();
 let wrong=manifest::assemble(&[&include_str!("../native-mod-manifest/samples/native-demo.nmod").replace("1.0.0","1.0.1")]).unwrap();
 let other=make_session(&wrong,1,1,2);let foreign=other.bind_placement(&wrong,wrong.item_by_name(AMBER).unwrap()).unwrap();
 let before=s.save().unwrap();
 assert_eq!(s.place_bound(&wrong,foreign,16,2,14),Err(pair::Error::PackMismatch));
 assert_eq!(s.place_bound(&p,foreign,16,2,14),Err(pair::Error::World(slots::Error::PolicyMismatch)));
 assert_eq!(s.place_bound(&p,token,16,2,13),Err(pair::Error::Occupied));
 assert_eq!(s.place_bound(&p,token,-1,2,13),Err(pair::Error::Bounds));
 assert_eq!(s.save().unwrap(),before);
 // Same pack, valid numeric state ID, different approved color/policy.
 let cat=slots::Catalog::new(&p,&[
    slots::Approval{canonical:"native_demo:amber_tile\tfinish=matte",rgb:[1,2,3]},
    slots::Approval{canonical:"native_demo:slate_chunk\tgrade=rough",rgb:[73,91,109]},
 ]).unwrap();
 let mut t=TypedSlots::new(cat);t.migrate_vxl1(1,&fixture().save()).unwrap();
 let changed=Session::new(&p,t.into_playable().unwrap(),Inventory::from_slots(&p,&[Some(Stack{item,count:1})]).unwrap()).unwrap();
 let mismatched=changed.bind_placement(&p,item).unwrap();
 assert_eq!(s.place_bound(&p,mismatched,16,2,14),Err(pair::Error::World(slots::Error::PolicyMismatch)));assert_eq!(s.save().unwrap(),before);
 assert_eq!(s.place_bound(&p,token,16,2,14),Ok(pair::Placement{generation:2,remaining:0}));
 let after=s.save().unwrap();assert_eq!(s.place_bound(&p,token,16,2,15),Err(pair::Error::Inventory(crafting::Error::Insufficient)));assert_eq!(s.save().unwrap(),after);
 assert_eq!(s.place_bound(&p,token,16,2,14),Err(pair::Error::Occupied));assert_eq!(s.save().unwrap(),after);
}
