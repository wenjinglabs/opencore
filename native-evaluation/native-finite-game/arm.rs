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
